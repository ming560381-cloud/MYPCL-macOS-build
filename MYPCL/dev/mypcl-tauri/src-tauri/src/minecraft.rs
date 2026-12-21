use crate::auth::AuthStore;
use crate::config::ConfigStore;
use crate::http::{build_asset_client, build_download_client, build_http_client};
use crate::models::{
    GameLogEntry, ImportModpackResult, InstallTaskProgress, InstallVersionRequest, InstanceMeta,
    JavaInstallation, LaunchRequest, LaunchResult, LocalInstanceInfo, RemoteVersionItem,
    SystemMemoryInfo,
};
use chrono::{DateTime, Local};
use regex::Regex;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Emitter};
use tokio::sync::Semaphore;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn now_time_str() -> String {
    Local::now().format("%H:%M:%S").to_string()
}

fn current_mc_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

fn current_mc_arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else if cfg!(target_arch = "x86") {
        "x86"
    } else {
        "x86_64"
    }
}

fn classpath_separator() -> &'static str {
    if cfg!(target_os = "windows") {
        ";"
    } else {
        ":"
    }
}

pub fn build_quick_play_extra_args(
    realm_id: Option<&str>,
    server_address: Option<&str>,
    release_time: Option<&str>,
) -> Vec<String> {
    if let Some(id) = realm_id.map(str::trim).filter(|s| !s.is_empty()) {
        return vec!["--quickPlayRealms".to_string(), id.to_string()];
    }

    let Some(server) = server_address.map(str::trim).filter(|s| !s.is_empty()) else {
        return Vec::new();
    };

    let cutoff = DateTime::parse_from_rfc3339("2023-04-04T00:00:00Z")
        .unwrap()
        .timestamp();
    let supports_quick_play = release_time
        .and_then(|rt| DateTime::parse_from_rfc3339(rt).ok())
        .map(|dt| dt.timestamp() > cutoff)
        .unwrap_or(true);

    if supports_quick_play {
        return vec!["--quickPlayMultiplayer".to_string(), server.to_string()];
    }

    if let Some(idx) = server.rfind(':') {
        let port = &server[idx + 1..];
        if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) {
            return vec![
                "--server".to_string(),
                server[..idx].to_string(),
                "--port".to_string(),
                port.to_string(),
            ];
        }
    }
    vec![
        "--server".to_string(),
        server.to_string(),
        "--port".to_string(),
        "25565".to_string(),
    ]
}

fn detect_loader(json: &Value) -> (String, Option<String>) {
    let libs: Vec<&str> = json["libraries"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|l| l["name"].as_str())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let joined = libs.join("\n");

    static RE_FABRIC: OnceLock<Regex> = OnceLock::new();
    static RE_QUILT: OnceLock<Regex> = OnceLock::new();
    static RE_NEOFORGE: OnceLock<Regex> = OnceLock::new();
    static RE_FORGE: OnceLock<Regex> = OnceLock::new();
    static RE_OPTIFINE: OnceLock<Regex> = OnceLock::new();

    if let Some(c) = RE_FABRIC
        .get_or_init(|| Regex::new(r"(?i)net\.fabricmc:fabric-loader:([^:\s]+)").unwrap())
        .captures(&joined)
    {
        return ("fabric".to_string(), Some(c[1].to_string()));
    }
    if let Some(c) = RE_QUILT
        .get_or_init(|| Regex::new(r"(?i)org\.quiltmc:quilt-loader:([^:\s]+)").unwrap())
        .captures(&joined)
    {
        return ("quilt".to_string(), Some(c[1].to_string()));
    }
    if let Some(c) = RE_NEOFORGE
        .get_or_init(|| Regex::new(r"(?i)net\.neoforged:(?:neoforge|forge):([^:\s]+)").unwrap())
        .captures(&joined)
    {
        return ("neoforge".to_string(), Some(c[1].to_string()));
    }
    if let Some(c) = RE_FORGE
        .get_or_init(|| Regex::new(r"(?i)net\.minecraftforge:forge:([^:\s]+)").unwrap())
        .captures(&joined)
    {
        return ("forge".to_string(), Some(c[1].to_string()));
    }
    // Modern Forge (1.17+) / NeoForge record loader version in arguments.game & fmlloader
    if let Some(arr) = json["arguments"]["game"].as_array() {
        for i in 0..arr.len().saturating_sub(1) {
            match arr[i].as_str() {
                Some("--fml.neoForgeVersion") => {
                    if let Some(v) = arr[i + 1].as_str() {
                        return ("neoforge".to_string(), Some(v.to_string()));
                    }
                }
                Some("--fml.forgeVersion") => {
                    if let Some(v) = arr[i + 1].as_str() {
                        return ("forge".to_string(), Some(v.to_string()));
                    }
                }
                _ => {}
            }
        }
    }
    static RE_FMLLOADER: OnceLock<Regex> = OnceLock::new();
    if let Some(c) = RE_FMLLOADER
        .get_or_init(|| Regex::new(r"(?i)net\.minecraftforge:fmlloader:[^:\s]*-([^:\s]+)").unwrap())
        .captures(&joined)
    {
        return ("forge".to_string(), Some(c[1].to_string()));
    }
    if let Some(c) = RE_OPTIFINE
        .get_or_init(|| Regex::new(r"(?i)optifine:OptiFine:([^:\s]+)").unwrap())
        .captures(&joined)
    {
        return ("optifine".to_string(), Some(c[1].to_string()));
    }
    ("vanilla".to_string(), None)
}

fn infer_mc_version(folder_name: &str, json: &Value) -> String {
    for key in ["clientVersion", "inheritsFrom", "jar"] {
        if let Some(v) = json[key].as_str().filter(|s| !s.is_empty()) {
            return v.to_string();
        }
    }
    if let Some(arr) = json["arguments"]["game"].as_array() {
        for i in 0..arr.len().saturating_sub(1) {
            if arr[i].as_str() == Some("--fml.mcVersion") {
                if let Some(v) = arr[i + 1].as_str() {
                    return v.to_string();
                }
            }
        }
    }
    let libs = json["libraries"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|l| l["name"].as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();

    static RE_FORGE_MC: OnceLock<Regex> = OnceLock::new();
    static RE_OF_MC: OnceLock<Regex> = OnceLock::new();
    static RE_VER: OnceLock<Regex> = OnceLock::new();

    if let Some(c) = RE_FORGE_MC
        .get_or_init(|| Regex::new(r"(?i)net\.minecraftforge:forge:(1\.\d+(?:\.\d+)?)-").unwrap())
        .captures(&libs)
    {
        return c[1].to_string();
    }
    if let Some(c) = RE_OF_MC
        .get_or_init(|| Regex::new(r"(?i)optifine:OptiFine:(1\.\d+(?:\.\d+)?)_").unwrap())
        .captures(&libs)
    {
        return c[1].to_string();
    }
    let id_or_folder = json["id"].as_str().unwrap_or(folder_name);
    if let Some(c) = RE_VER
        .get_or_init(|| Regex::new(r"(1\.\d+(?:\.\d+)?|\d{2}\.\d+(?:\.\d+)?)").unwrap())
        .captures(id_or_folder)
    {
        return c[1].to_string();
    }
    id_or_folder.to_string()
}

fn maven_name_to_path(name: &str) -> Option<String> {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let group_path = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let (ext_split, classifier) = if parts.len() >= 4 {
        let p3 = parts[3];
        if let Some((cls, ext)) = p3.split_once('@') {
            (ext, Some(cls))
        } else {
            ("jar", Some(p3))
        }
    } else if let Some((ver, ext)) = version.split_once('@') {
        return Some(format!(
            "{}/{}/{}/{}-{}.{}",
            group_path, artifact, ver, artifact, ver, ext
        ));
    } else {
        ("jar", None)
    };
    let clean_ver = version.split('@').next().unwrap_or(version);
    let file_name = if let Some(cls) = classifier.filter(|c| !c.is_empty()) {
        format!("{}-{}-{}.{}", artifact, clean_ver, cls, ext_split)
    } else {
        format!("{}-{}.{}", artifact, clean_ver, ext_split)
    };
    Some(format!("{}/{}/{}/{}", group_path, artifact, clean_ver, file_name))
}

fn rules_allow(rules: Option<&Vec<Value>>, features: &HashMap<&str, bool>) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    if rules.is_empty() {
        return true;
    }
    let my_os = current_mc_os();
    let my_arch = current_mc_arch();
    let mut allowed = false;

    for rule in rules {
        let action = rule["action"].as_str().unwrap_or("allow");
        let mut matches = true;

        if let Some(os) = rule.get("os").and_then(|v| v.as_object()) {
            if let Some(name) = os.get("name").and_then(|v| v.as_str()) {
                if name != my_os {
                    matches = false;
                }
            }
            if let Some(arch) = os.get("arch").and_then(|v| v.as_str()) {
                let arch_ok = arch == my_arch
                    || (arch == "x86" && my_arch == "x86")
                    || (arch == "x64" && my_arch == "x86_64")
                    || ((arch == "arm64" || arch == "aarch64") && my_arch == "arm64");
                if !arch_ok {
                    matches = false;
                }
            }
        }

        if let Some(feat_obj) = rule.get("features").and_then(|v| v.as_object()) {
            for (k, v) in feat_obj {
                let expected = v.as_bool().unwrap_or(false);
                let actual = features.get(k.as_str()).copied().unwrap_or(false);
                if expected != actual {
                    matches = false;
                    break;
                }
            }
        }

        if matches {
            allowed = action == "allow";
        }
    }
    allowed
}

fn mirror_url(original: &str, mirror: &str) -> Vec<String> {
    if mirror != "bmclapi" {
        return vec![original.to_string()];
    }
    let rewritten = original
        .replace(
            "https://piston-meta.mojang.com",
            "https://bmclapi2.bangbang93.com",
        )
        .replace(
            "https://piston-data.mojang.com",
            "https://bmclapi2.bangbang93.com",
        )
        .replace(
            "https://launchermeta.mojang.com",
            "https://bmclapi2.bangbang93.com",
        )
        .replace(
            "https://launcher.mojang.com",
            "https://bmclapi2.bangbang93.com",
        )
        .replace(
            "https://libraries.minecraft.net",
            "https://bmclapi2.bangbang93.com/maven",
        )
        .replace(
            "https://resources.download.minecraft.net",
            "https://bmclapi2.bangbang93.com/assets",
        )
        .replace(
            "https://maven.fabricmc.net",
            "https://bmclapi2.bangbang93.com/maven",
        );

    if rewritten != original {
        vec![rewritten, original.to_string()]
    } else {
        vec![original.to_string()]
    }
}

async fn download_to_path(
    client: &reqwest::Client,
    urls: &[String],
    dest: &Path,
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut last_err = String::new();
    for url in urls {
        match client.get(url).send().await {
            Ok(res) if res.status().is_success() => match res.bytes().await {
                Ok(bytes) => {
                    fs::write(dest, &bytes).map_err(|e| e.to_string())?;
                    return Ok(());
                }
                Err(e) => last_err = e.to_string(),
            },
            Ok(res) => {
                let code = res.status().as_u16();
                last_err = format!("HTTP {} ({})", code, url);
                if code == 429 {
                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                }
            }
            Err(e) => last_err = format!("{} ({})", e, url),
        }
    }
    Err(last_err)
}

fn replace_placeholders(raw: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = raw.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("${{{}}}", k), v);
    }
    out
}

pub struct MinecraftService {
    config_store: Arc<ConfigStore>,
    auth_store: Arc<AuthStore>,
    runtime_dir: PathBuf,
    running_proc: Arc<Mutex<Option<Child>>>,
    cached_latest_release: Mutex<String>,
}

impl MinecraftService {
    pub fn new(
        config_store: Arc<ConfigStore>,
        auth_store: Arc<AuthStore>,
        data_dir: &str,
    ) -> Self {
        Self {
            config_store,
            auth_store,
            runtime_dir: Path::new(data_dir).join("runtime"),
            running_proc: Arc::new(Mutex::new(None)),
            cached_latest_release: Mutex::new(String::new()),
        }
    }

    pub fn get_cached_latest_release(&self) -> String {
        self.cached_latest_release.lock().unwrap().clone()
    }

    fn emit_log(app: &AppHandle, stream: &str, text: &str) {
        let _ = app.emit(
            "mc:gameLog",
            GameLogEntry {
                time: now_time_str(),
                stream: stream.to_string(),
                text: text.to_string(),
            },
        );
    }

    pub fn list_instances(&self) -> Vec<LocalInstanceInfo> {
        let game_dir = self.config_store.get().game_dir;
        let versions_dir = Path::new(&game_dir).join("versions");
        let Ok(entries) = fs::read_dir(&versions_dir) else {
            return Vec::new();
        };

        let mut result = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let json_path = path.join(format!("{}.json", name));
            if !json_path.exists() {
                if path.join("mods").exists() || path.join("mypcl-meta.json").exists() {
                    result.push(LocalInstanceInfo {
                        id: name.clone(),
                        name,
                        minecraft_version: "待补装核心".to_string(),
                        loader_type: "unknown".to_string(),
                        loader_version: None,
                        version_dir: path.to_string_lossy().to_string(),
                        game_dir: path.to_string_lossy().to_string(),
                        last_played: None,
                        release_time: None,
                        is_valid: false,
                    });
                }
                continue;
            }

            let parsed = fs::read_to_string(&json_path)
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(s.strip_prefix('\u{feff}').unwrap_or(&s)).ok());

            if let Some(json) = parsed {
                let (loader_type, loader_version) = detect_loader(&json);
                let mc_version = infer_mc_version(&name, &json);
                let meta = fs::read_to_string(path.join("mypcl-meta.json"))
                    .ok()
                    .and_then(|s| {
                        serde_json::from_str::<InstanceMeta>(
                            s.strip_prefix('\u{feff}').unwrap_or(&s),
                        )
                        .ok()
                    })
                    .unwrap_or_default();
                let use_indie = match meta.isolation.as_deref() {
                    Some("on") => true,
                    Some("off") => false,
                    _ => {
                        path.join("mods").exists()
                            || path.join("saves").exists()
                            || loader_type != "vanilla"
                    }
                };
                let instance_game_dir = if use_indie {
                    path.to_string_lossy().to_string()
                } else {
                    game_dir.clone()
                };
                result.push(LocalInstanceInfo {
                    id: name.clone(),
                    name,
                    minecraft_version: mc_version,
                    loader_type,
                    loader_version,
                    version_dir: path.to_string_lossy().to_string(),
                    game_dir: instance_game_dir,
                    last_played: None,
                    release_time: json["releaseTime"].as_str().map(str::to_string),
                    is_valid: true,
                });
            } else {
                result.push(LocalInstanceInfo {
                    id: name.clone(),
                    name,
                    minecraft_version: "Unknown".to_string(),
                    loader_type: "unknown".to_string(),
                    loader_version: None,
                    version_dir: path.to_string_lossy().to_string(),
                    game_dir: game_dir.clone(),
                    last_played: None,
                    release_time: None,
                    is_valid: false,
                });
            }
        }

        result.sort_by(|a, b| a.name.cmp(&b.name));
        result
    }

    fn probe_java(exe_path: &Path) -> Option<JavaInstallation> {
        if !exe_path.exists() {
            return None;
        }
        let mut cmd = Command::new(exe_path);
        cmd.arg("-version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let out = cmd.output().ok()?;
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        static RE_VER: OnceLock<Regex> = OnceLock::new();
        let cap = RE_VER
            .get_or_init(|| Regex::new(r#"(?i)version\s+"([^"]+)""#).unwrap())
            .captures(&combined)?;
        let version = cap[1].to_string();
        let parts: Vec<u32> = version
            .split('.')
            .map(|p| p.parse::<u32>().unwrap_or(0))
            .collect();
        let major = if parts.first().copied() == Some(1) {
            parts.get(1).copied().unwrap_or(0)
        } else {
            parts.first().copied().unwrap_or(0)
        };
        let arch = if combined.to_ascii_lowercase().contains("64-bit") {
            "x64"
        } else {
            "x86"
        };
        Some(JavaInstallation {
            path: exe_path.to_string_lossy().to_string(),
            version,
            major,
            arch: Some(arch.to_string()),
        })
    }

    fn collect_java_in_runtime_tree(root: &Path, exe_name: &str, depth: u8, out: &mut Vec<PathBuf>) {
        if depth == 0 || !root.exists() {
            return;
        }
        let direct = root.join("bin").join(exe_name);
        if direct.exists() {
            out.push(direct);
            return;
        }
        let mac_home = root.join("Contents").join("Home").join("bin").join(exe_name);
        if mac_home.exists() {
            out.push(mac_home);
            return;
        }
        if let Ok(entries) = fs::read_dir(root) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    Self::collect_java_in_runtime_tree(&p, exe_name, depth - 1, out);
                }
            }
        }
    }

    pub fn detect_java(&self) -> Vec<JavaInstallation> {
        let exe_name = if cfg!(target_os = "windows") {
            "java.exe"
        } else {
            "java"
        };
        let mut candidates: Vec<PathBuf> = Vec::new();

        if let Ok(java_home) = std::env::var("JAVA_HOME") {
            if !java_home.trim().is_empty() {
                candidates.push(Path::new(&java_home).join("bin").join(exe_name));
            }
        }
        if let Ok(path_env) = std::env::var("PATH") {
            let sep = if cfg!(target_os = "windows") { ';' } else { ':' };
            for seg in path_env.split(sep) {
                let s = seg.trim();
                if !s.is_empty() {
                    candidates.push(Path::new(s).join(exe_name));
                }
            }
        }

        let mut runtime_roots: Vec<PathBuf> = vec![self.runtime_dir.clone()];
        if cfg!(target_os = "windows") {
            for r in [
                r"C:\Program Files\Java",
                r"C:\Program Files\Eclipse Adoptium",
                r"C:\Program Files\Microsoft",
                r"C:\Program Files\Zulu",
                r"C:\Program Files\BellSoft",
                r"C:\Program Files (x86)\Java",
                r"C:\Program Files (x86)\Minecraft Launcher\runtime",
            ] {
                runtime_roots.push(PathBuf::from(r));
            }
            if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
                runtime_roots.push(
                    Path::new(&local_app)
                        .join("Packages")
                        .join("Microsoft.4297127D64EC6_8wekyb3d8bbwe")
                        .join("LocalCache")
                        .join("Local")
                        .join("runtime"),
                );
            }
            if let Some(cfg_dir) = dirs::config_dir() {
                runtime_roots.push(cfg_dir.join(".minecraft").join("runtime"));
            }
            if let Some(home) = dirs::home_dir() {
                runtime_roots.push(home.join(".jdks"));
            }
        } else {
            for r in [
                "/Library/Java/JavaVirtualMachines",
                "/usr/lib/jvm",
                "/opt/homebrew/opt",
            ] {
                runtime_roots.push(PathBuf::from(r));
            }
            if let Some(data_dir) = dirs::data_dir() {
                runtime_roots.push(data_dir.join("minecraft").join("runtime"));
            }
        }

        for root in runtime_roots {
            Self::collect_java_in_runtime_tree(&root, exe_name, 5, &mut candidates);
        }

        let configured = self.config_store.get().java_path;
        if !configured.trim().is_empty() {
            candidates.push(PathBuf::from(configured));
        }

        let mut seen = HashSet::new();
        let mut list = Vec::new();
        for c in candidates {
            let key = c
                .canonicalize()
                .unwrap_or_else(|_| c.clone())
                .to_string_lossy()
                .to_ascii_lowercase();
            if !seen.insert(key) {
                continue;
            }
            if let Some(info) = Self::probe_java(&c) {
                list.push(info);
            }
        }

        list.sort_by(|a, b| b.major.cmp(&a.major).then_with(|| b.version.cmp(&a.version)));
        list
    }

    async fn fetch_manifest(&self) -> Result<Value, String> {
        let mirror = self.config_store.get().download_mirror;
        let urls = if mirror == "bmclapi" {
            vec![
                "https://bmclapi2.bangbang93.com/mc/game/version_manifest_v2.json",
                "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json",
            ]
        } else {
            vec![
                "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json",
                "https://bmclapi2.bangbang93.com/mc/game/version_manifest_v2.json",
            ]
        };
        let client = build_http_client();
        let mut last_err = String::new();
        for url in urls {
            match client.get(url).send().await {
                Ok(res) if res.status().is_success() => match res.json::<Value>().await {
                    Ok(json) => {
                        if let Some(rel) = json["latest"]["release"].as_str() {
                            *self.cached_latest_release.lock().unwrap() = rel.to_string();
                        }
                        return Ok(json);
                    }
                    Err(e) => last_err = e.to_string(),
                },
                Ok(res) => last_err = format!("HTTP {}", res.status().as_u16()),
                Err(e) => last_err = e.to_string(),
            }
        }
        Err(format!("获取版本清单失败，请检查网络或代理设置（{}）", last_err))
    }

    pub async fn list_remote_versions(
        &self,
        include_snapshots: bool,
    ) -> Result<Vec<RemoteVersionItem>, String> {
        let manifest = self.fetch_manifest().await?;
        let versions = manifest["versions"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        Ok(versions
            .into_iter()
            .filter_map(|v| {
                let vtype = v["type"].as_str()?.to_string();
                if !include_snapshots && vtype != "release" {
                    return None;
                }
                Some(RemoteVersionItem {
                    id: v["id"].as_str()?.to_string(),
                    version_type: vtype,
                    release_time: v["releaseTime"].as_str().unwrap_or("").to_string(),
                })
            })
            .collect())
    }

    pub async fn list_fabric_loaders(&self, mc_version: &str) -> Vec<String> {
        let client = build_http_client();
        let url = format!(
            "https://meta.fabricmc.net/v2/versions/loader/{}",
            urlencoding::encode(mc_version)
        );
        let Ok(res) = client.get(&url).send().await else {
            return Vec::new();
        };
        if !res.status().is_success() {
            return Vec::new();
        }
        let Ok(data) = res.json::<Vec<Value>>().await else {
            return Vec::new();
        };
        data.into_iter()
            .filter_map(|d| d["loader"]["version"].as_str().map(str::to_string))
            .take(25)
            .collect()
    }

    pub async fn list_neoforge_loaders(&self, mc_version: &str) -> Vec<String> {
        let client = build_http_client();
        let Ok(res) = client
            .get("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge")
            .send()
            .await
        else {
            return Vec::new();
        };
        if !res.status().is_success() {
            return Vec::new();
        }
        let Ok(data) = res.json::<Value>().await else {
            return Vec::new();
        };
        let parts: Vec<&str> = mc_version.split('.').collect();
        let prefix = if parts.first() == Some(&"1") && parts.len() >= 2 {
            format!("{}.{}.", parts[1], parts.get(2).copied().unwrap_or("0"))
        } else {
            format!("{}.", mc_version)
        };
        data["versions"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str())
                    .filter(|v| v.starts_with(&prefix))
                    .rev()
                    .take(25)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub async fn list_forge_loaders(&self, mc_version: &str) -> Vec<String> {
        let client = build_http_client();
        let url = format!(
            "https://bmclapi2.bangbang93.com/forge/minecraft/{}",
            urlencoding::encode(mc_version)
        );
        let Ok(res) = client.get(&url).send().await else {
            return Vec::new();
        };
        if !res.status().is_success() {
            return Vec::new();
        }
        let Ok(data) = res.json::<Vec<Value>>().await else {
            return Vec::new();
        };
        let mut versions: Vec<String> = data
            .into_iter()
            .filter_map(|d| d["version"].as_str().map(str::to_string))
            .collect();
        versions.reverse();
        versions.truncate(25);
        versions
    }

    pub async fn install_version(
        &self,
        app: &AppHandle,
        req: InstallVersionRequest,
    ) -> Result<LocalInstanceInfo, String> {
        let cfg = self.config_store.get();
        let game_dir = PathBuf::from(&cfg.game_dir);
        let task_id = format!("install-{}-{}", req.mc_version, Local::now().timestamp_millis());
        let mirror = cfg.download_mirror.clone();
        let emit_prog = |stage: &str, progress: u32, detail: Option<String>, done: Option<bool>, err: Option<String>| {
            let _ = app.emit(
                "mc:installProgress",
                InstallTaskProgress {
                    id: task_id.clone(),
                    stage: stage.to_string(),
                    progress,
                    detail,
                    done,
                    error: err,
                },
            );
        };

        let result: Result<LocalInstanceInfo, String> = async {
            emit_prog(&format!("正在获取 {} 版本元数据...", req.mc_version), 5, None, None, None);
            let manifest = self.fetch_manifest().await?;
            let ver_meta = manifest["versions"]
                .as_array()
                .and_then(|arr| arr.iter().find(|v| v["id"].as_str() == Some(&req.mc_version)))
                .ok_or_else(|| format!("未找到 Minecraft 版本：{}", req.mc_version))?;
            let ver_json_url = ver_meta["url"].as_str().unwrap_or("").to_string();

            let client = build_download_client();
            let ver_dir = game_dir.join("versions").join(&req.mc_version);
            let ver_json_path = ver_dir.join(format!("{}.json", req.mc_version));
            download_to_path(&client, &mirror_url(&ver_json_url, &mirror), &ver_json_path)
                .await
                .map_err(|e| format!("下载版本 JSON 失败：{}", e))?;

            let ver_json: Value = serde_json::from_str(&fs::read_to_string(&ver_json_path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;

            // Download client jar
            emit_prog(&format!("正在下载 {} 客户端核心...", req.mc_version), 15, None, None, None);
            if let Some(client_url) = ver_json["downloads"]["client"]["url"].as_str() {
                let jar_path = ver_dir.join(format!("{}.jar", req.mc_version));
                if !jar_path.exists() {
                    download_to_path(&client, &mirror_url(client_url, &mirror), &jar_path)
                        .await
                        .map_err(|e| format!("下载客户端核心失败：{}", e))?;
                }
            }

            // Optional loader installation
            let mut final_id = req.mc_version.clone();
            if req.loader_type == "fabric" {
                if let Some(lv) = req.loader_version.as_deref().filter(|s| !s.is_empty()) {
                    emit_prog(&format!("正在配置 Fabric {}...", lv), 25, None, None, None);
                    let prof_url = format!(
                        "https://meta.fabricmc.net/v2/versions/loader/{}/{}/profile/json",
                        urlencoding::encode(&req.mc_version),
                        urlencoding::encode(lv)
                    );
                    let prof_res = client
                        .get(&prof_url)
                        .send()
                        .await
                        .map_err(|e| format!("获取 Fabric 配置失败：{}", e))?;
                    if !prof_res.status().is_success() {
                        return Err(format!("获取 Fabric 配置失败（HTTP {}）", prof_res.status().as_u16()));
                    }
                    let mut prof: Value = prof_res.json().await.map_err(|e| e.to_string())?;
                    final_id = req
                        .custom_name
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or_else(|| prof["id"].as_str().map(str::to_string))
                        .unwrap_or_else(|| format!("fabric-loader-{}-{}", lv, req.mc_version));
                    prof["id"] = Value::String(final_id.clone());
                    let fab_dir = game_dir.join("versions").join(&final_id);
                    fs::create_dir_all(&fab_dir).map_err(|e| e.to_string())?;
                    fs::write(
                        fab_dir.join(format!("{}.json", final_id)),
                        serde_json::to_string_pretty(&prof).map_err(|e| e.to_string())?,
                    )
                    .map_err(|e| e.to_string())?;
                }
            } else if req.loader_type == "forge" || req.loader_type == "neoforge" {
                let lv = req
                    .loader_version
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| format!("缺少 {} 版本号。", req.loader_type))?;
                emit_prog(
                    &format!("正在下载 {} {} 安装器...", req.loader_type, lv),
                    22,
                    None,
                    None,
                    None,
                );

                let (installer_urls, expected_prefix) = if req.loader_type == "forge" {
                    let coord = format!("{}-{}", req.mc_version, lv);
                    let urls = vec![
                        format!(
                            "https://bmclapi2.bangbang93.com/maven/net/minecraftforge/forge/{}/forge-{}-installer.jar",
                            coord, coord
                        ),
                        format!(
                            "https://maven.minecraftforge.net/net/minecraftforge/forge/{}/forge-{}-installer.jar",
                            coord, coord
                        ),
                    ];
                    (urls, format!("{}-forge-{}", req.mc_version, lv))
                } else {
                    let urls = vec![
                        format!(
                            "https://bmclapi2.bangbang93.com/maven/net/neoforged/neoforge/{}/neoforge-{}-installer.jar",
                            lv, lv
                        ),
                        format!(
                            "https://maven.neoforged.net/releases/net/neoforged/neoforge/{}/neoforge-{}-installer.jar",
                            lv, lv
                        ),
                    ];
                    (urls, format!("neoforge-{}", lv))
                };

                let tmp_dir = self
                    .runtime_dir
                    .parent()
                    .unwrap_or(&self.runtime_dir)
                    .join("cache");
                let _ = fs::create_dir_all(&tmp_dir);
                let installer_path =
                    tmp_dir.join(format!("{}-{}-installer.jar", req.loader_type, lv));
                download_to_path(&client, &installer_urls, &installer_path)
                    .await
                    .map_err(|e| format!("下载 {} 安装器失败：{}", req.loader_type, e))?;

                // Forge/NeoForge installer requires launcher_profiles.json in game_dir
                let profiles_path = game_dir.join("launcher_profiles.json");
                if !profiles_path.exists() {
                    let _ = fs::write(&profiles_path, r#"{"profiles":{},"version":3}"#);
                }

                // Pick matching Java (auto-download if missing)
                let required_major = ver_json["javaVersion"]["majorVersion"]
                    .as_u64()
                    .unwrap_or(17) as u32;
                let javas = self.detect_java();
                let java_bin = if let Some(j) = javas
                    .iter()
                    .find(|j| j.major == required_major)
                    .or_else(|| javas.iter().find(|j| j.major >= 17))
                    .or_else(|| javas.first())
                {
                    j.path.clone()
                } else {
                    emit_prog(
                        &format!("正在自动准备 Java {} 以运行安装器...", required_major),
                        24,
                        None,
                        None,
                        None,
                    );
                    let dl_major = if required_major >= 17 {
                        required_major
                    } else {
                        17
                    };
                    self.download_java(app, dl_major).await?.path
                };

                emit_prog(
                    &format!("正在安装 {} {}（约需 20～60 秒）...", req.loader_type, lv),
                    26,
                    None,
                    None,
                    None,
                );
                let mut cmd = Command::new(&java_bin);
                if let Some(proxy_url) = crate::http::resolve_proxy_url() {
                    if let Ok(parsed) = reqwest::Url::parse(&proxy_url) {
                        if let Some(host) = parsed.host_str() {
                            if let Some(port) = parsed.port() {
                                cmd.arg(format!("-Dhttp.proxyHost={}", host));
                                cmd.arg(format!("-Dhttp.proxyPort={}", port));
                                cmd.arg(format!("-Dhttps.proxyHost={}", host));
                                cmd.arg(format!("-Dhttps.proxyPort={}", port));
                            }
                        }
                    }
                }
                cmd.args([
                    "-jar",
                    &installer_path.to_string_lossy(),
                    "--installClient",
                    &game_dir.to_string_lossy(),
                ]);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let loader_label = req.loader_type.clone();
                let output = tokio::task::spawn_blocking(move || cmd.output())
                    .await
                    .map_err(|e| format!("启动 {} 安装器失败：{}", loader_label, e))?
                    .map_err(|e| format!("运行 {} 安装器失败：{}", loader_label, e))?;
                let _ = fs::remove_file(&installer_path);
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    let combined = format!("{}\n{}", stdout, stderr);
                    let tail: String = combined
                        .lines()
                        .rev()
                        .take(6)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect::<Vec<_>>()
                        .join(" | ");
                    return Err(format!("{} 安装器执行失败：{}", req.loader_type, tail));
                }

                let installed_id = {
                    let exact = game_dir
                        .join("versions")
                        .join(&expected_prefix)
                        .join(format!("{}.json", expected_prefix));
                    if exact.exists() {
                        expected_prefix.clone()
                    } else {
                        fs::read_dir(game_dir.join("versions"))
                            .ok()
                            .into_iter()
                            .flatten()
                            .flatten()
                            .map(|e| e.file_name().to_string_lossy().to_string())
                            .find(|n| {
                                let nl = n.to_lowercase();
                                nl.contains(&req.loader_type)
                                    && nl.contains(&req.mc_version.to_lowercase())
                                    && nl.contains(&lv.to_lowercase())
                            })
                            .unwrap_or(expected_prefix.clone())
                    }
                };

                let installed_json_path = game_dir
                    .join("versions")
                    .join(&installed_id)
                    .join(format!("{}.json", installed_id));
                if !installed_json_path.exists() {
                    return Err(format!(
                        "{} 安装器已运行，但未找到生成的版本配置：{}",
                        req.loader_type, installed_id
                    ));
                }

                final_id = req
                    .custom_name
                    .as_deref()
                    .map(Self::sanitize_instance_name)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| installed_id.clone());

                if final_id != installed_id {
                    let mut loader_json: Value = serde_json::from_str(
                        &fs::read_to_string(&installed_json_path).map_err(|e| e.to_string())?,
                    )
                    .map_err(|e| e.to_string())?;
                    loader_json["id"] = Value::String(final_id.clone());
                    let target_dir = game_dir.join("versions").join(&final_id);
                    fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;
                    fs::write(
                        target_dir.join(format!("{}.json", final_id)),
                        serde_json::to_string_pretty(&loader_json).map_err(|e| e.to_string())?,
                    )
                    .map_err(|e| e.to_string())?;
                    let _ = fs::remove_dir_all(game_dir.join("versions").join(&installed_id));
                }
            }

            // Collect merged libraries
            let merged_json = self.resolve_version_chain(&game_dir, &final_id)?;
            let libs_dir = game_dir.join("libraries");
            let empty_feat = HashMap::new();
            let mut lib_tasks: Vec<(Vec<String>, PathBuf, String)> = Vec::new();

            if let Some(libs) = merged_json["libraries"].as_array() {
                for lib in libs {
                    let rules_vec = lib["rules"].as_array();
                    if !rules_allow(rules_vec, &empty_feat) {
                        continue;
                    }
                    if let Some(art) = lib["downloads"]["artifact"].as_object() {
                        if let (Some(url), Some(rel)) = (
                            art.get("url").and_then(|v| v.as_str()),
                            art.get("path").and_then(|v| v.as_str()),
                        ) {
                            let dest = libs_dir.join(rel);
                            if !dest.exists() {
                                lib_tasks.push((mirror_url(url, &mirror), dest, rel.to_string()));
                            }
                        }
                    } else if let Some(name) = lib["name"].as_str() {
                        if let Some(rel) = maven_name_to_path(name) {
                            let dest = libs_dir.join(&rel);
                            if !dest.exists() {
                                let base = lib["url"]
                                    .as_str()
                                    .unwrap_or("https://libraries.minecraft.net/");
                                let sep = if base.ends_with('/') { "" } else { "/" };
                                let url = format!("{}{}{}", base, sep, rel);
                                lib_tasks.push((mirror_url(&url, &mirror), dest, rel));
                            }
                        }
                    }
                    // Legacy natives classifier downloads
                    if let Some(natives_map) = lib["natives"].as_object() {
                        if let Some(cls) = natives_map.get(current_mc_os()).and_then(|v| v.as_str()) {
                            let arch_num = if cfg!(target_arch = "x86") { "32" } else { "64" };
                            let resolved_cls = cls.replace("${arch}", arch_num);
                            if let Some(nat_art) = lib["downloads"]["classifiers"][&resolved_cls].as_object() {
                                if let (Some(url), Some(rel)) = (
                                    nat_art.get("url").and_then(|v| v.as_str()),
                                    nat_art.get("path").and_then(|v| v.as_str()),
                                ) {
                                    let dest = libs_dir.join(rel);
                                    if !dest.exists() {
                                        lib_tasks.push((mirror_url(url, &mirror), dest, rel.to_string()));
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let total_libs = lib_tasks.len();
            if total_libs > 0 {
                emit_prog(&format!("正在下载依赖库（0/{}）...", total_libs), 30, None, None, None);
                let sem = Arc::new(Semaphore::new(16));
                let done_cnt = Arc::new(Mutex::new(0usize));
                let mut handles = Vec::new();
                for (urls, dest, label) in lib_tasks {
                    let c = client.clone();
                    let sem_c = sem.clone();
                    let dc = done_cnt.clone();
                    let app_c = app.clone();
                    let tid = task_id.clone();
                    handles.push(tokio::spawn(async move {
                        let _permit = sem_c.acquire().await.ok()?;
                        let res = download_to_path(&c, &urls, &dest).await;
                        let n = {
                            let mut g = dc.lock().unwrap();
                            *g += 1;
                            *g
                        };
                        if n % 5 == 0 || n == total_libs {
                            let pct = 30 + ((n as f64 / total_libs as f64) * 35.0).round() as u32;
                            let _ = app_c.emit(
                                "mc:installProgress",
                                InstallTaskProgress {
                                    id: tid,
                                    stage: format!("正在下载依赖库（{}/{}）...", n, total_libs),
                                    progress: pct,
                                    detail: Some(label),
                                    done: None,
                                    error: None,
                                },
                            );
                        }
                        res.err()
                    }));
                }
                for h in handles {
                    if let Ok(Some(err)) = h.await {
                        return Err(format!("下载依赖库失败：{}", err));
                    }
                }
            }

            // Asset index & objects
            if let Some(asset_idx) = ver_json["assetIndex"].as_object() {
                if let (Some(idx_id), Some(idx_url)) = (
                    asset_idx.get("id").and_then(|v| v.as_str()),
                    asset_idx.get("url").and_then(|v| v.as_str()),
                ) {
                    emit_prog("正在获取资源索引...", 66, Some(idx_id.to_string()), None, None);
                    let idx_path = game_dir.join("assets").join("indexes").join(format!("{}.json", idx_id));
                    if !idx_path.exists() {
                        download_to_path(&client, &mirror_url(idx_url, &mirror), &idx_path)
                            .await
                            .map_err(|e| format!("下载资源索引失败：{}", e))?;
                    }
                    let idx_json: Value = serde_json::from_str(&fs::read_to_string(&idx_path).map_err(|e| e.to_string())?)
                        .unwrap_or(Value::Null);
                    let mut asset_tasks: Vec<(Vec<String>, PathBuf)> = Vec::new();
                    if let Some(objs) = idx_json["objects"].as_object() {
                        for obj in objs.values() {
                            if let Some(hash) = obj["hash"].as_str().filter(|h| h.len() >= 2) {
                                let prefix = &hash[..2];
                                let dest = game_dir.join("assets").join("objects").join(prefix).join(hash);
                                if !dest.metadata().map(|m| m.len() > 0).unwrap_or(false) {
                                    let url = format!("https://resources.download.minecraft.net/{}/{}", prefix, hash);
                                    asset_tasks.push((mirror_url(&url, &mirror), dest));
                                }
                            }
                        }
                    }

                    let total_assets = asset_tasks.len();
                    if total_assets > 0 {
                        let asset_client = build_asset_client();
                        let sem = Arc::new(Semaphore::new(48));
                        let done_cnt = Arc::new(Mutex::new(0usize));
                        let failed = Arc::new(Mutex::new(Vec::<(Vec<String>, PathBuf)>::new()));
                        let mut handles = Vec::new();
                        for (urls, dest) in asset_tasks {
                            let c = asset_client.clone();
                            let sem_c = sem.clone();
                            let dc = done_cnt.clone();
                            let fl = failed.clone();
                            let app_c = app.clone();
                            let tid = task_id.clone();
                            handles.push(tokio::spawn(async move {
                                let _permit = sem_c.acquire().await.ok();
                                if download_to_path(&c, &urls, &dest).await.is_err() {
                                    fl.lock().unwrap().push((urls, dest));
                                }
                                let n = {
                                    let mut g = dc.lock().unwrap();
                                    *g += 1;
                                    *g
                                };
                                if n % 10 == 0 || n == total_assets {
                                    let pct = 68 + ((n as f64 / total_assets as f64) * 30.0).round() as u32;
                                    let _ = app_c.emit(
                                        "mc:installProgress",
                                        InstallTaskProgress {
                                            id: tid,
                                            stage: format!("正在下载游戏资源（{}/{}）...", n, total_assets),
                                            progress: pct.min(98),
                                            detail: None,
                                            done: None,
                                            error: None,
                                        },
                                    );
                                }
                            }));
                        }
                        for h in handles {
                            let _ = h.await;
                        }

                        // One fast retry pass for any transient timeouts/429s
                        let retry_list = {
                            let mut g = failed.lock().unwrap();
                            std::mem::take(&mut *g)
                        };
                        if !retry_list.is_empty() {
                            let retry_total = retry_list.len();
                            emit_prog(
                                &format!("正在重试失败资源（0/{}）...", retry_total),
                                98,
                                None,
                                None,
                                None,
                            );
                            let rsem = Arc::new(Semaphore::new(16));
                            let mut rhandles = Vec::new();
                            for (urls, dest) in retry_list {
                                let c = asset_client.clone();
                                let sem_c = rsem.clone();
                                rhandles.push(tokio::spawn(async move {
                                    let _permit = sem_c.acquire().await.ok();
                                    let _ = download_to_path(&c, &urls, &dest).await;
                                }));
                            }
                            for h in rhandles {
                                let _ = h.await;
                            }
                        }
                    }
                }
            }

            self.config_store.update(crate::models::LauncherConfigPatch {
                selected_instance_id: Some(final_id.clone()),
                ..Default::default()
            });
            emit_prog(&format!("安装完成：{}", final_id), 100, None, Some(true), None);

            if let Some(created) = self.list_instances().into_iter().find(|i| i.id == final_id) {
                Ok(created)
            } else {
                let vdir = game_dir.join("versions").join(&final_id);
                Ok(LocalInstanceInfo {
                    id: final_id.clone(),
                    name: final_id,
                    minecraft_version: req.mc_version,
                    loader_type: req.loader_type,
                    loader_version: req.loader_version,
                    version_dir: vdir.to_string_lossy().to_string(),
                    game_dir: vdir.to_string_lossy().to_string(),
                    last_played: None,
                    release_time: None,
                    is_valid: true,
                })
            }
        }
        .await;

        if let Err(ref msg) = result {
            emit_prog(&format!("安装失败：{}", msg), 0, Some(msg.clone()), Some(true), Some(msg.clone()));
        }
        result
    }

    fn resolve_version_chain(&self, game_dir: &Path, instance_id: &str) -> Result<Value, String> {
        let mut chain = Vec::new();
        let mut current = Some(instance_id.to_string());
        let mut visited = HashSet::new();

        while let Some(id) = current {
            if !visited.insert(id.clone()) {
                break;
            }
            let path = game_dir.join("versions").join(&id).join(format!("{}.json", id));
            let content = fs::read_to_string(&path)
                .map_err(|e| format!("读取版本配置 {} 失败：{}", id, e))?;
            let json: Value = serde_json::from_str(content.strip_prefix('\u{feff}').unwrap_or(&content))
                .map_err(|e| format!("解析版本配置 {} 失败：{}", id, e))?;
            let parent = json["inheritsFrom"].as_str().map(str::to_string);
            chain.push(json);
            current = parent;
        }

        // Merge from base parent down to child
        chain.reverse();
        let mut merged = serde_json::json!({
            "libraries": [],
            "arguments": { "game": [], "jvm": [] }
        });

        for layer in chain {
            if let Some(obj) = layer.as_object() {
                for (k, v) in obj {
                    if k == "libraries" {
                        if let (Some(dst), Some(src)) = (
                            merged["libraries"].as_array_mut(),
                            v.as_array(),
                        ) {
                            dst.extend(src.iter().cloned());
                        }
                    } else if k == "arguments" {
                        if let Some(src_game) = v["game"].as_array() {
                            merged["arguments"]["game"]
                                .as_array_mut()
                                .unwrap()
                                .extend(src_game.iter().cloned());
                        }
                        if let Some(src_jvm) = v["jvm"].as_array() {
                            merged["arguments"]["jvm"]
                                .as_array_mut()
                                .unwrap()
                                .extend(src_jvm.iter().cloned());
                        }
                    } else if k != "inheritsFrom" {
                        merged[k] = v.clone();
                    }
                }
            }
        }
        Ok(merged)
    }

    fn safe_join_zip_path(base: &Path, rel: &str) -> Option<PathBuf> {
        let normalized = rel.replace('\\', "/");
        if normalized.starts_with('/') || normalized.contains(':') {
            return None;
        }
        let mut out = base.to_path_buf();
        for comp in normalized.split('/') {
            if comp.is_empty() || comp == "." {
                continue;
            }
            if comp == ".." {
                return None;
            }
            out.push(comp);
        }
        Some(out)
    }

    fn sanitize_instance_name(raw: &str) -> String {
        let cleaned: String = raw
            .chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                _ => c,
            })
            .collect();
        let trimmed = cleaned.trim().trim_matches('.');
        if trimmed.is_empty() {
            "ImportedPack".to_string()
        } else {
            trimmed.to_string()
        }
    }

    pub async fn import_modpack(
        &self,
        app: &AppHandle,
        archive_path: &str,
        custom_name: Option<String>,
    ) -> Result<ImportModpackResult, String> {
        let path = Path::new(archive_path);
        if !path.exists() {
            return Err("所选整合包文件不存在。".to_string());
        }
        let task_id = format!("modpack-{}", Local::now().timestamp_millis());
        let emit_prog =
            |stage: &str, progress: u32, detail: Option<String>, done: Option<bool>, err: Option<String>| {
                let _ = app.emit(
                    "mc:installProgress",
                    InstallTaskProgress {
                        id: task_id.clone(),
                        stage: stage.to_string(),
                        progress,
                        detail,
                        done,
                        error: err,
                    },
                );
            };

        emit_prog("正在解析整合包压缩文件...", 5, None, None, None);

        let file_stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("ImportedPack")
            .to_string();
        let game_dir = PathBuf::from(self.config_store.get().game_dir);

        let (has_mrpack, has_cf_manifest, direct_prefix) = {
            let f = File::open(path).map_err(|e| format!("无法打开压缩包：{}", e))?;
            let mut archive =
                zip::ZipArchive::new(f).map_err(|e| format!("无效的压缩包格式：{}", e))?;
            let mut mr = false;
            let mut cf = false;
            let mut direct_pref: Option<String> = None;
            for i in 0..archive.len() {
                if let Ok(entry) = archive.by_index(i) {
                    let n = entry.name().replace('\\', "/");
                    if n == "modrinth.index.json" {
                        mr = true;
                    } else if n == "manifest.json" {
                        cf = true;
                    } else if direct_pref.is_none() && n.contains("versions/") && n.ends_with(".json")
                    {
                        if let Some(pos) = n.find("versions/") {
                            let prefix = n[..pos].to_string();
                            let after = &n[pos + "versions/".len()..];
                            let parts: Vec<&str> = after.split('/').collect();
                            if parts.len() == 2 && parts[1] == format!("{}.json", parts[0]) {
                                direct_pref = Some(prefix);
                            }
                        }
                    }
                }
            }
            (mr, cf, direct_pref)
        };

        if has_mrpack {
            let index_json: Value = {
                let f = File::open(path).map_err(|e| e.to_string())?;
                let mut archive = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
                let mut idx_file = archive
                    .by_name("modrinth.index.json")
                    .map_err(|e| format!("读取 modrinth.index.json 失败：{}", e))?;
                let mut text = String::new();
                std::io::Read::read_to_string(&mut idx_file, &mut text).map_err(|e| e.to_string())?;
                serde_json::from_str(&text).map_err(|e| format!("解析整合包索引失败：{}", e))?
            };

            let pack_name = custom_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| index_json["name"].as_str())
                .unwrap_or(&file_stem);
            let instance_id = Self::sanitize_instance_name(pack_name);
            let mc_ver = index_json["dependencies"]["minecraft"]
                .as_str()
                .unwrap_or("")
                .to_string();
            let fabric_ver = index_json["dependencies"]["fabric-loader"]
                .as_str()
                .map(str::to_string);
            let forge_ver = index_json["dependencies"]["forge"]
                .as_str()
                .map(str::to_string);
            let neoforge_ver = index_json["dependencies"]["neoforge"]
                .as_str()
                .map(str::to_string);
            let needs_quilt = index_json["dependencies"]
                .get("quilt-loader")
                .is_some();

            let inst_dir = game_dir.join("versions").join(&instance_id);
            fs::create_dir_all(&inst_dir).map_err(|e| e.to_string())?;

            emit_prog("正在解压整合包配置与覆盖文件...", 18, Some(instance_id.clone()), None, None);
            {
                let f = File::open(path).map_err(|e| e.to_string())?;
                let mut archive = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
                for i in 0..archive.len() {
                    let Ok(mut entry) = archive.by_index(i) else {
                        continue;
                    };
                    if entry.is_dir() {
                        continue;
                    }
                    let name = entry.name().replace('\\', "/");
                    let rel = if let Some(r) = name.strip_prefix("overrides/") {
                        r
                    } else if let Some(r) = name.strip_prefix("client-overrides/") {
                        r
                    } else {
                        continue;
                    };
                    if let Some(dest) = Self::safe_join_zip_path(&inst_dir, rel) {
                        if let Some(parent) = dest.parent() {
                            let _ = fs::create_dir_all(parent);
                        }
                        if let Ok(mut out) = File::create(&dest) {
                            let _ = std::io::copy(&mut entry, &mut out);
                        }
                    }
                }
            }

            let files_arr = index_json["files"].as_array().cloned().unwrap_or_default();
            let mut tasks: Vec<(Vec<String>, PathBuf, String)> = Vec::new();
            for item in &files_arr {
                let Some(rel_path) = item["path"].as_str() else {
                    continue;
                };
                if item["env"]["client"].as_str() == Some("unsupported") {
                    continue;
                }
                let urls: Vec<String> = item["downloads"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|u| u.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                if urls.is_empty() {
                    continue;
                }
                if let Some(dest) = Self::safe_join_zip_path(&inst_dir, rel_path) {
                    if !dest.exists() {
                        tasks.push((urls, dest, rel_path.to_string()));
                    }
                }
            }

            let total_files = tasks.len();
            let mut downloaded = 0usize;
            if total_files > 0 {
                let client = build_download_client();
                let sem = Arc::new(Semaphore::new(16));
                let done_cnt = Arc::new(Mutex::new(0usize));
                let mut handles = Vec::new();
                for (urls, dest, label) in tasks {
                    let c = client.clone();
                    let sem_c = sem.clone();
                    let dc = done_cnt.clone();
                    let app_c = app.clone();
                    let tid = task_id.clone();
                    handles.push(tokio::spawn(async move {
                        let _permit = sem_c.acquire().await.ok();
                        let ok = download_to_path(&c, &urls, &dest).await.is_ok();
                        let n = {
                            let mut g = dc.lock().unwrap();
                            *g += 1;
                            *g
                        };
                        if n % 3 == 0 || n == total_files {
                            let pct = 22 + ((n as f64 / total_files as f64) * 53.0).round() as u32;
                            let _ = app_c.emit(
                                "mc:installProgress",
                                InstallTaskProgress {
                                    id: tid,
                                    stage: format!("正在下载整合包资源（{}/{}）...", n, total_files),
                                    progress: pct.min(75),
                                    detail: Some(label),
                                    done: None,
                                    error: None,
                                },
                            );
                        }
                        ok
                    }));
                }
                for h in handles {
                    if let Ok(true) = h.await {
                        downloaded += 1;
                    }
                }
            }

            let mut note = None;
            let mut created_inst = None;
            if !mc_ver.is_empty() && !needs_quilt {
                let (loader_type, loader_version) = if let Some(fv) = fabric_ver {
                    ("fabric".to_string(), Some(fv))
                } else if let Some(fv) = forge_ver {
                    ("forge".to_string(), Some(fv))
                } else if let Some(nv) = neoforge_ver {
                    ("neoforge".to_string(), Some(nv))
                } else {
                    ("vanilla".to_string(), None)
                };
                let req = InstallVersionRequest {
                    mc_version: mc_ver.clone(),
                    loader_type,
                    loader_version,
                    custom_name: Some(instance_id.clone()),
                };
                match self.install_version(app, req).await {
                    Ok(inst) => created_inst = Some(inst),
                    Err(e) => {
                        note = Some(format!("已下载 {} 个模组文件，但安装核心失败：{}", downloaded, e));
                    }
                }
            } else if needs_quilt {
                note = Some(format!(
                    "已解压配置并下载 {} 个模组文件；该整合包需要 Quilt 加载器（MC {}），请补装对应核心。",
                    downloaded, mc_ver
                ));
            }

            emit_prog(
                &format!("整合包导入完成：{}", instance_id),
                100,
                None,
                Some(true),
                None,
            );
            return Ok(ImportModpackResult {
                instance_name: instance_id,
                format: "mrpack".to_string(),
                downloaded_files: downloaded,
                note,
                instance: created_inst,
            });
        }

        if let Some(prefix) = direct_prefix {
            emit_prog("正在解压整合包目录...", 20, Some(file_stem.clone()), None, None);
            let f = File::open(path).map_err(|e| e.to_string())?;
            let mut archive = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
            let total = archive.len().max(1);
            let mut extracted = 0usize;
            let mut first_version_id: Option<String> = None;

            for i in 0..archive.len() {
                let Ok(mut entry) = archive.by_index(i) else {
                    continue;
                };
                if entry.is_dir() {
                    continue;
                }
                let raw_name = entry.name().replace('\\', "/");
                let rel = if prefix.is_empty() {
                    raw_name.as_str()
                } else if let Some(stripped) = raw_name.strip_prefix(&prefix) {
                    stripped
                } else {
                    continue;
                };
                if first_version_id.is_none() && rel.starts_with("versions/") && rel.ends_with(".json") {
                    let parts: Vec<&str> = rel["versions/".len()..].split('/').collect();
                    if parts.len() == 2 && parts[1] == format!("{}.json", parts[0]) {
                        first_version_id = Some(parts[0].to_string());
                    }
                }
                if let Some(dest) = Self::safe_join_zip_path(&game_dir, rel) {
                    if let Some(parent) = dest.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if let Ok(mut out) = File::create(&dest) {
                        let _ = std::io::copy(&mut entry, &mut out);
                        extracted += 1;
                    }
                }
                if i % 80 == 0 {
                    let pct = 20 + ((i as f64 / total as f64) * 75.0).round() as u32;
                    emit_prog("正在解压整合包文件...", pct.min(95), None, None, None);
                }
            }

            let inst = first_version_id
                .as_deref()
                .and_then(|id| self.list_instances().into_iter().find(|v| v.id == id));
            if let Some(ref i) = inst {
                self.config_store.update(crate::models::LauncherConfigPatch {
                    selected_instance_id: Some(i.id.clone()),
                    ..Default::default()
                });
            }
            let display = inst
                .as_ref()
                .map(|i| i.name.clone())
                .unwrap_or_else(|| file_stem.clone());
            emit_prog(&format!("整合包导入完成：{}", display), 100, None, Some(true), None);
            return Ok(ImportModpackResult {
                instance_name: display,
                format: "direct".to_string(),
                downloaded_files: extracted,
                note: None,
                instance: inst,
            });
        }

        if has_cf_manifest {
            let manifest: Value = {
                let f = File::open(path).map_err(|e| e.to_string())?;
                let mut archive = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
                let mut mf = archive
                    .by_name("manifest.json")
                    .map_err(|e| format!("读取 manifest.json 失败：{}", e))?;
                let mut text = String::new();
                std::io::Read::read_to_string(&mut mf, &mut text).map_err(|e| e.to_string())?;
                serde_json::from_str(&text).map_err(|e| format!("解析 manifest.json 失败：{}", e))?
            };
            let pack_name = custom_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| manifest["name"].as_str())
                .unwrap_or(&file_stem);
            let instance_id = Self::sanitize_instance_name(pack_name);
            let overrides_prefix = manifest["overrides"]
                .as_str()
                .unwrap_or("overrides")
                .trim_matches('/')
                .to_string();
            let inst_dir = game_dir.join("versions").join(&instance_id);
            fs::create_dir_all(&inst_dir).map_err(|e| e.to_string())?;

            emit_prog("正在解压 CurseForge 覆盖文件...", 40, Some(instance_id.clone()), None, None);
            let mut extracted = 0usize;
            {
                let f = File::open(path).map_err(|e| e.to_string())?;
                let mut archive = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
                let pref = format!("{}/", overrides_prefix);
                for i in 0..archive.len() {
                    let Ok(mut entry) = archive.by_index(i) else {
                        continue;
                    };
                    if entry.is_dir() {
                        continue;
                    }
                    let name = entry.name().replace('\\', "/");
                    if let Some(rel) = name.strip_prefix(&pref) {
                        if let Some(dest) = Self::safe_join_zip_path(&inst_dir, rel) {
                            if let Some(parent) = dest.parent() {
                                let _ = fs::create_dir_all(parent);
                            }
                            if let Ok(mut out) = File::create(&dest) {
                                let _ = std::io::copy(&mut entry, &mut out);
                                extracted += 1;
                            }
                        }
                    }
                }
            }
            let mc_ver = manifest["minecraft"]["version"].as_str().unwrap_or("");
            let mod_count = manifest["files"].as_array().map(|a| a.len()).unwrap_or(0);
            let note = Some(format!(
                "已解压 {} 个覆盖文件到 versions/{}；该 CurseForge 整合包引用了 {} 个在线模组（MC {}），请在「下载」页补装对应版本或 Mod。",
                extracted, instance_id, mod_count, mc_ver
            ));
            emit_prog(&format!("已解压整合包配置：{}", instance_id), 100, None, Some(true), None);
            return Ok(ImportModpackResult {
                instance_name: instance_id,
                format: "curseforge".to_string(),
                downloaded_files: extracted,
                note,
                instance: None,
            });
        }

        emit_prog("无法识别整合包格式", 0, None, Some(true), Some("无法识别该压缩包".to_string()));
        Err(
            "无法识别该压缩包格式：请选择包含 modrinth.index.json (.mrpack)、manifest.json (CurseForge) 或 versions/<版本>/<版本>.json 的完整整合包压缩文件。"
                .to_string(),
        )
    }

    pub async fn download_java(
        &self,
        app: &AppHandle,
        major: u32,
    ) -> Result<JavaInstallation, String> {
        if !matches!(major, 8 | 11 | 17 | 21 | 25) {
            return Err(format!("不支持自动下载 Java {}。", major));
        }

        let task_id = format!("java-{}-{}", major, Local::now().timestamp_millis());
        let emit_prog =
            |stage: &str, progress: u32, detail: Option<String>, done: Option<bool>, err: Option<String>| {
                let _ = app.emit(
                    "mc:installProgress",
                    InstallTaskProgress {
                        id: task_id.clone(),
                        stage: stage.to_string(),
                        progress,
                        detail,
                        done,
                        error: err,
                    },
                );
            };

        let os = if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "mac"
        } else {
            "linux"
        };
        let arch = if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else {
            "x64"
        };

        let urls = [
            format!(
                "https://api.adoptium.net/v3/binary/latest/{}/ga/{}/{}/jre/hotspot/normal/eclipse",
                major, os, arch
            ),
            format!(
                "https://api.adoptium.net/v3/binary/latest/{}/ga/{}/{}/jdk/hotspot/normal/eclipse",
                major, os, arch
            ),
        ];

        emit_prog(&format!("正在连接 Adoptium 下载 Java {}...", major), 8, None, None, None);

        let client = build_download_client();
        let mut chosen_res = None;
        let mut last_err = String::new();
        for url in &urls {
            match client.get(url).send().await {
                Ok(res) if res.status().is_success() => {
                    chosen_res = Some(res);
                    break;
                }
                Ok(res) => last_err = format!("HTTP {}", res.status().as_u16()),
                Err(e) => last_err = e.to_string(),
            }
        }
        let Some(res) = chosen_res else {
            let msg = format!("下载 Java {} 失败（{}）", major, last_err);
            emit_prog("Java 下载失败", 0, Some(msg.clone()), Some(true), Some(msg.clone()));
            return Err(msg);
        };

        use futures_util::StreamExt;
        let total = res.content_length().unwrap_or(0);
        let mut bytes: Vec<u8> = Vec::new();
        let mut stream = res.bytes_stream();
        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res.map_err(|e| {
                let msg = format!("下载 Java {} 中断：{}", major, e);
                emit_prog("Java 下载失败", 0, Some(msg.clone()), Some(true), Some(msg.clone()));
                msg
            })?;
            bytes.extend_from_slice(&chunk);
            if total > 0 {
                let pct = 10 + ((bytes.len() as f64 / total as f64) * 70.0).round() as u32;
                emit_prog(
                    &format!("正在下载 Java {}...", major),
                    pct.min(80),
                    Some(format!(
                        "{:.1} / {:.1} MB",
                        bytes.len() as f64 / 1024.0 / 1024.0,
                        total as f64 / 1024.0 / 1024.0
                    )),
                    None,
                    None,
                );
            }
        }

        emit_prog(&format!("正在解压 Java {}...", major), 86, None, None, None);
        let target_root = self.runtime_dir.join(format!("java-{}", major));
        let _ = fs::remove_dir_all(&target_root);
        fs::create_dir_all(&target_root).map_err(|e| e.to_string())?;

        #[cfg(target_os = "windows")]
        {
            let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
                .map_err(|e| format!("解压 Java {} 失败：{}", major, e))?;
            for i in 0..archive.len() {
                let Ok(mut entry) = archive.by_index(i) else {
                    continue;
                };
                if entry.is_dir() {
                    continue;
                }
                let raw_name = entry.name().replace('\\', "/");
                if let Some(dest) = Self::safe_join_zip_path(&target_root, &raw_name) {
                    if let Some(parent) = dest.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if let Ok(mut out) = File::create(&dest) {
                        let _ = std::io::copy(&mut entry, &mut out);
                    }
                }
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            let tmp_tar = self.runtime_dir.join(format!("java-{}.tar.gz", major));
            fs::write(&tmp_tar, &bytes).map_err(|e| e.to_string())?;
            let status = Command::new("tar")
                .args(["-xzf", &tmp_tar.to_string_lossy(), "-C", &target_root.to_string_lossy()])
                .status()
                .map_err(|e| format!("解压 Java {} 失败：{}", major, e))?;
            let _ = fs::remove_file(&tmp_tar);
            if !status.success() {
                return Err(format!("解压 Java {} 失败。", major));
            }
        }

        let exe_name = if cfg!(target_os = "windows") {
            "java.exe"
        } else {
            "java"
        };
        let mut found = Vec::new();
        Self::collect_java_in_runtime_tree(&target_root, exe_name, 5, &mut found);
        let Some(exe) = found.into_iter().next() else {
            let msg = format!("解压后未在 Java {} 目录中找到可执行文件。", major);
            emit_prog("Java 安装失败", 0, Some(msg.clone()), Some(true), Some(msg.clone()));
            return Err(msg);
        };
        let Some(info) = Self::probe_java(&exe) else {
            let msg = format!("无法验证已下载的 Java {} 运行时。", major);
            emit_prog("Java 安装失败", 0, Some(msg.clone()), Some(true), Some(msg.clone()));
            return Err(msg);
        };

        emit_prog(
            &format!("Java {} 安装完成！", major),
            100,
            Some(info.version.clone()),
            Some(true),
            None,
        );
        Ok(info)
    }

    pub fn is_running(&self) -> bool {
        let mut guard = self.running_proc.lock().unwrap();
        if let Some(ref mut child) = *guard {
            match child.try_wait() {
                Ok(None) => return true,
                _ => {
                    *guard = None;
                    return false;
                }
            }
        }
        false
    }

    fn validate_instance_id(id: &str) -> Result<(), String> {
        let trimmed = id.trim();
        if trimmed.is_empty()
            || trimmed.contains('/')
            || trimmed.contains('\\')
            || trimmed.contains("..")
            || trimmed.contains(':')
        {
            return Err("版本名称无效（不能包含路径分隔符或 ..）。".to_string());
        }
        Ok(())
    }

    pub fn get_instance_meta(&self, instance_id: &str) -> InstanceMeta {
        if Self::validate_instance_id(instance_id).is_err() {
            return InstanceMeta::default();
        }
        let meta_path = Path::new(&self.config_store.get().game_dir)
            .join("versions")
            .join(instance_id)
            .join("mypcl-meta.json");
        fs::read_to_string(&meta_path)
            .ok()
            .and_then(|s| {
                serde_json::from_str::<InstanceMeta>(s.strip_prefix('\u{feff}').unwrap_or(&s)).ok()
            })
            .unwrap_or_default()
    }

    pub fn save_instance_meta(
        &self,
        instance_id: &str,
        meta: InstanceMeta,
    ) -> Result<InstanceMeta, String> {
        Self::validate_instance_id(instance_id)?;
        let dir = Path::new(&self.config_store.get().game_dir)
            .join("versions")
            .join(instance_id);
        if !dir.exists() {
            return Err("版本目录不存在。".to_string());
        }
        let json = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
        fs::write(dir.join("mypcl-meta.json"), json.as_bytes()).map_err(|e| e.to_string())?;
        Ok(meta)
    }

    pub fn rename_instance(
        &self,
        instance_id: &str,
        new_name: &str,
    ) -> Result<LocalInstanceInfo, String> {
        let clean = new_name.trim();
        Self::validate_instance_id(instance_id)?;
        Self::validate_instance_id(clean)?;
        let versions_dir = Path::new(&self.config_store.get().game_dir).join("versions");
        let old_dir = versions_dir.join(instance_id);
        let new_dir = versions_dir.join(clean);
        if !old_dir.exists() {
            return Err("原版本目录不存在。".to_string());
        }
        if instance_id != clean && new_dir.exists() {
            return Err(format!("已存在名为「{}」的版本。", clean));
        }
        if instance_id != clean {
            fs::rename(&old_dir, &new_dir).map_err(|e| format!("重命名目录失败：{}", e))?;
            let old_json = new_dir.join(format!("{}.json", instance_id));
            let new_json = new_dir.join(format!("{}.json", clean));
            if old_json.exists() {
                if let Ok(content) = fs::read_to_string(&old_json) {
                    if let Ok(mut val) =
                        serde_json::from_str::<Value>(content.strip_prefix('\u{feff}').unwrap_or(&content))
                    {
                        val["id"] = Value::String(clean.to_string());
                        if let Ok(updated) = serde_json::to_string_pretty(&val) {
                            let _ = fs::write(&new_json, updated.as_bytes());
                            let _ = fs::remove_file(&old_json);
                        }
                    } else {
                        let _ = fs::rename(&old_json, &new_json);
                    }
                }
            }
            let old_jar = new_dir.join(format!("{}.jar", instance_id));
            let new_jar = new_dir.join(format!("{}.jar", clean));
            if old_jar.exists() && !new_jar.exists() {
                let _ = fs::rename(&old_jar, &new_jar);
            }
            if self.config_store.get().selected_instance_id == instance_id {
                self.config_store.update(crate::models::LauncherConfigPatch {
                    selected_instance_id: Some(clean.to_string()),
                    ..Default::default()
                });
            }
        }
        self.list_instances()
            .into_iter()
            .find(|i| i.id == clean)
            .ok_or_else(|| "重命名后未能重新读取该版本信息。".to_string())
    }

    pub fn delete_instance(&self, instance_id: &str) -> Result<(), String> {
        Self::validate_instance_id(instance_id)?;
        let dir = Path::new(&self.config_store.get().game_dir)
            .join("versions")
            .join(instance_id);
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(|e| format!("删除版本失败：{}", e))?;
        }
        if self.config_store.get().selected_instance_id == instance_id {
            let next = self
                .list_instances()
                .into_iter()
                .find(|i| i.is_valid)
                .map(|i| i.id)
                .unwrap_or_default();
            self.config_store.update(crate::models::LauncherConfigPatch {
                selected_instance_id: Some(next),
                ..Default::default()
            });
        }
        Ok(())
    }

    pub fn recommended_memory_mb() -> u64 {
        let mem = Self::get_memory_info();
        let rec = ((mem.available_mb as f64 * 0.65) / 256.0).floor() as u64 * 256;
        rec.clamp(1024, 8192)
    }

    pub fn get_memory_info() -> SystemMemoryInfo {
        let mut sys = sysinfo::System::new();
        sys.refresh_memory();
        let total_mb = sys.total_memory() / 1024 / 1024;
        let available_mb = sys.available_memory() / 1024 / 1024;
        let used_mb = total_mb.saturating_sub(available_mb);
        SystemMemoryInfo {
            total_mb,
            used_mb,
            available_mb,
        }
    }

    pub fn detect_official_game_dir() -> Option<String> {
        let base = if cfg!(target_os = "windows") {
            dirs::config_dir().map(|d| d.join(".minecraft"))
        } else if cfg!(target_os = "macos") {
            dirs::data_dir().map(|d| d.join("minecraft"))
        } else {
            dirs::home_dir().map(|d| d.join(".minecraft"))
        }?;
        if base.exists() {
            Some(base.to_string_lossy().to_string())
        } else {
            None
        }
    }

    pub fn ensure_instance_subdir(&self, instance_id: &str, subdir: &str) -> Result<String, String> {
        Self::validate_instance_id(instance_id)?;
        let inst = self
            .list_instances()
            .into_iter()
            .find(|i| i.id == instance_id)
            .ok_or_else(|| "未找到该版本实例。".to_string())?;
        let base = if subdir == "root" {
            PathBuf::from(&inst.version_dir)
        } else {
            let safe_sub = match subdir {
                "saves" | "mods" | "resourcepacks" | "shaderpacks" | "screenshots" | "logs" => subdir,
                _ => return Err("不支持的子目录类型。".to_string()),
            };
            let root = if safe_sub == "mods" || inst.game_dir != self.config_store.get().game_dir {
                PathBuf::from(&inst.version_dir)
            } else {
                PathBuf::from(&inst.game_dir)
            };
            root.join(safe_sub)
        };
        fs::create_dir_all(&base).map_err(|e| e.to_string())?;
        Ok(base.to_string_lossy().to_string())
    }

    pub fn launch(&self, app: &AppHandle, req: LaunchRequest) -> LaunchResult {
        if self.is_running() {
            return LaunchResult {
                ok: false,
                pid: None,
                error: Some("已有游戏正在运行中，请勿重复启动。".to_string()),
                missing_java_major: None,
            };
        }

        let cfg = self.config_store.get();
        let instances = self.list_instances();
        let Some(target) = instances.into_iter().find(|i| i.id == req.instance_id && i.is_valid) else {
            return LaunchResult {
                ok: false,
                pid: None,
                error: Some(format!("未找到有效的游戏实例：{}", req.instance_id)),
                missing_java_major: None,
            };
        };

        let active_acc = if req.realm_id.as_deref().map(str::trim).filter(|s| !s.is_empty()).is_some() {
            self.auth_store.get_active_microsoft()
        } else {
            self.auth_store.get_active()
        };
        let Some(active_acc) = active_acc else {
            return LaunchResult {
                ok: false,
                pid: None,
                error: Some(if req.realm_id.is_some() {
                    "进入 Realms 需要先登录或导入微软正版账号。".to_string()
                } else {
                    "请先创建或选择一个游戏账号。".to_string()
                }),
                missing_java_major: None,
            };
        };
        let auth = self.auth_store.get_tokens_for_account(&active_acc);
        let meta = self.get_instance_meta(&target.id);

        let resource_dir = PathBuf::from(&cfg.game_dir);
        let merged = match self.resolve_version_chain(&resource_dir, &target.id) {
            Ok(m) => m,
            Err(e) => {
                return LaunchResult {
                    ok: false,
                    pid: None,
                    error: Some(e),
                    missing_java_major: None,
                };
            }
        };

        let required_java = merged["javaVersion"]["majorVersion"]
            .as_u64()
            .unwrap_or(21) as u32;

        let override_java = meta
            .java_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let java_path = if let Some(oj) = override_java.filter(|p| Path::new(p).exists()) {
            oj.to_string()
        } else if !cfg.java_path.trim().is_empty() && Path::new(&cfg.java_path).exists() {
            cfg.java_path.clone()
        } else {
            let detected = self.detect_java();
            if detected.is_empty() {
                return LaunchResult {
                    ok: false,
                    pid: None,
                    error: Some(format!("未检测到 Java {} 环境，即将自动下载...", required_java)),
                    missing_java_major: Some(required_java),
                };
            }
            // Prefer exact required major, else smallest major >= required, else highest installed
            let chosen = detected
                .iter()
                .find(|j| j.major == required_java)
                .or_else(|| {
                    detected
                        .iter()
                        .filter(|j| j.major > required_java)
                        .min_by_key(|j| j.major)
                })
                .or_else(|| detected.first())
                .unwrap();

            if chosen.major < required_java {
                return LaunchResult {
                    ok: false,
                    pid: None,
                    error: Some(format!(
                        "版本 {} 需要 Java {}（当前最高 Java {}），即将自动下载...",
                        target.name, required_java, chosen.major
                    )),
                    missing_java_major: Some(required_java),
                };
            }
            chosen.path.clone()
        };

        let effective_max_mem = match meta.memory_mode.as_deref() {
            Some("custom") => meta.custom_memory_mb.unwrap_or(cfg.max_memory_mb).max(512),
            Some("auto") => Self::recommended_memory_mb(),
            _ => {
                if cfg.memory_mode == "custom" {
                    cfg.max_memory_mb.max(512)
                } else {
                    Self::recommended_memory_mb()
                }
            }
        };
        let effective_min_mem = cfg.min_memory_mb.min(effective_max_mem);
        let version_type_label = meta
            .custom_info
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("MYPCL")
            .to_string();

        let libs_dir = resource_dir.join("libraries");
        let natives_dir = resource_dir.join("versions").join(&target.id).join("natives");
        let _ = fs::create_dir_all(&natives_dir);
        let _ = fs::create_dir_all(&target.game_dir);

        let empty_feat = HashMap::new();
        let mut classpath_entries: Vec<String> = Vec::new();
        let mut cp_seen = HashSet::new();

        if let Some(libs) = merged["libraries"].as_array() {
            for lib in libs {
                if !rules_allow(lib["rules"].as_array(), &empty_feat) {
                    continue;
                }
                if let Some(art_path) = lib["downloads"]["artifact"]["path"].as_str() {
                    let full = libs_dir.join(art_path);
                    if full.exists() {
                        let s = full.to_string_lossy().to_string();
                        if cp_seen.insert(s.clone()) {
                            classpath_entries.push(s);
                        }
                    }
                } else if let Some(name) = lib["name"].as_str() {
                    if let Some(rel) = maven_name_to_path(name) {
                        let full = libs_dir.join(&rel);
                        if full.exists() {
                            let s = full.to_string_lossy().to_string();
                            if cp_seen.insert(s.clone()) {
                                classpath_entries.push(s);
                            }
                        }
                    }
                }
                // Extract legacy natives classifiers if present
                if let Some(cls) = lib["natives"][current_mc_os()].as_str() {
                    let arch_num = if cfg!(target_arch = "x86") { "32" } else { "64" };
                    let resolved_cls = cls.replace("${arch}", arch_num);
                    if let Some(rel) = lib["downloads"]["classifiers"][&resolved_cls]["path"].as_str() {
                        let nat_jar = libs_dir.join(rel);
                        if nat_jar.exists() {
                            extract_natives_jar(&nat_jar, &natives_dir);
                        }
                    }
                }
            }
        }

        let main_class = merged["mainClass"]
            .as_str()
            .unwrap_or("net.minecraft.client.main.Main")
            .to_string();

        // Modern Forge (1.17+) / NeoForge use BootstrapLauncher and load the patched client
        // module from libraries/; putting the raw vanilla jar (e.g. 1.20.1.jar) on -cp
        // bypasses -DignoreList and crashes JPMS with duplicate module `_1._20._1` vs `minecraft`.
        let is_modlauncher_bootstrap = main_class.contains("BootstrapLauncher");
        if !is_modlauncher_bootstrap {
            let jar_id = merged["jar"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(&target.minecraft_version);
            let candidate_jars = [
                resource_dir.join("versions").join(&target.id).join(format!("{}.jar", target.id)),
                resource_dir.join("versions").join(jar_id).join(format!("{}.jar", jar_id)),
            ];
            if let Some(client_jar) = candidate_jars.into_iter().find(|p| p.exists()) {
                classpath_entries.push(client_jar.to_string_lossy().to_string());
            }
        }
        let asset_index_id = merged["assetIndex"]["id"]
            .as_str()
            .or_else(|| merged["assets"].as_str())
            .unwrap_or(&target.minecraft_version)
            .to_string();
        let cp_joined = classpath_entries.join(classpath_separator());

        let mut vars: HashMap<&str, String> = HashMap::new();
        vars.insert("auth_player_name", auth.username.clone());
        vars.insert("version_name", target.id.clone());
        vars.insert("game_directory", target.game_dir.clone());
        vars.insert("assets_root", resource_dir.join("assets").to_string_lossy().to_string());
        vars.insert("assets_index_name", asset_index_id);
        vars.insert("auth_uuid", auth.uuid.clone());
        vars.insert("auth_access_token", auth.access_token.clone());
        vars.insert("user_type", auth.user_type.clone());
        vars.insert("version_type", version_type_label);
        vars.insert("natives_directory", natives_dir.to_string_lossy().to_string());
        vars.insert("launcher_name", "MYPCL".to_string());
        vars.insert("launcher_version", env!("CARGO_PKG_VERSION").to_string());
        vars.insert("classpath", cp_joined);
        vars.insert("classpath_separator", classpath_separator().to_string());
        vars.insert("library_directory", libs_dir.to_string_lossy().to_string());
        vars.insert("clientid", "mypcl".to_string());
        vars.insert("auth_xuid", "0".to_string());
        vars.insert("resolution_width", cfg.window_width.to_string());
        vars.insert("resolution_height", cfg.window_height.to_string());

        let mut jvm_args: Vec<String> = vec![
            format!("-Xms{}m", effective_min_mem),
            format!("-Xmx{}m", effective_max_mem),
        ];
        for flag in cfg.jvm_args.split_whitespace() {
            if !flag.is_empty() {
                jvm_args.push(flag.to_string());
            }
        }

        let mut feat = HashMap::new();
        feat.insert("has_custom_resolution", !cfg.fullscreen);
        feat.insert("is_demo_user", false);

        if let Some(arr) = merged["arguments"]["jvm"].as_array() {
            for item in arr {
                append_arg_item(item, &mut jvm_args, &vars, &feat);
            }
        } else {
            jvm_args.push(format!("-Djava.library.path={}", natives_dir.to_string_lossy()));
            jvm_args.push("-cp".to_string());
            jvm_args.push(vars["classpath"].clone());
        }

        let mut game_args: Vec<String> = Vec::new();
        if let Some(arr) = merged["arguments"]["game"].as_array() {
            for item in arr {
                append_arg_item(item, &mut game_args, &vars, &feat);
            }
        } else if let Some(legacy) = merged["minecraftArguments"].as_str() {
            for token in legacy.split_whitespace() {
                game_args.push(replace_placeholders(token, &vars));
            }
        }

        if cfg.fullscreen {
            game_args.push("--fullscreen".to_string());
        }

        let extra_game_args = build_quick_play_extra_args(
            req.realm_id.as_deref(),
            req.server_address.as_deref(),
            target.release_time.as_deref(),
        );
        game_args.extend(extra_game_args.clone());

        Self::emit_log(
            app,
            "system",
            &format!(
                "正在启动 {}（账号：{}，Java：{}）",
                target.name, auth.username, java_path
            ),
        );
        if !extra_game_args.is_empty() {
            Self::emit_log(app, "system", &format!("直连参数：{}", extra_game_args.join(" ")));
        }

        let mut cmd = Command::new(&java_path);
        cmd.args(&jvm_args)
            .arg(&main_class)
            .args(&game_args)
            .current_dir(&target.game_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        match cmd.spawn() {
            Ok(mut child) => {
                let pid = child.id();
                let stdout = child.stdout.take();
                let stderr = child.stderr.take();
                *self.running_proc.lock().unwrap() = Some(child);

                if let Some(out) = stdout {
                    let app_c = app.clone();
                    std::thread::spawn(move || {
                        for line in BufReader::new(out).lines().flatten() {
                            Self::emit_log(&app_c, "stdout", &line);
                        }
                    });
                }
                if let Some(err) = stderr {
                    let app_c = app.clone();
                    std::thread::spawn(move || {
                        for line in BufReader::new(err).lines().flatten() {
                            Self::emit_log(&app_c, "stderr", &line);
                        }
                    });
                }

                let proc_arc = self.running_proc.clone();
                let app_c = app.clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    let exit_code = {
                        let mut g = proc_arc.lock().unwrap();
                        match g.as_mut() {
                            Some(c) => match c.try_wait() {
                                Ok(Some(st)) => {
                                    *g = None;
                                    Some(st.code())
                                }
                                Ok(None) => None,
                                Err(_) => {
                                    *g = None;
                                    Some(Some(-1))
                                }
                            },
                            None => return,
                        }
                    };
                    if let Some(code) = exit_code {
                        Self::emit_log(
                            &app_c,
                            "system",
                            &format!(
                                "游戏进程已退出（退出码：{}）",
                                code.map(|c| c.to_string()).unwrap_or_else(|| "null".to_string())
                            ),
                        );
                        let _ = app_c.emit("mc:gameExit", code);
                        return;
                    }
                });

                LaunchResult {
                    ok: true,
                    pid: Some(pid),
                    error: None,
                    missing_java_major: None,
                }
            }
            Err(e) => {
                let msg = format!("启动失败：{}", e);
                Self::emit_log(app, "stderr", &msg);
                LaunchResult {
                    ok: false,
                    pid: None,
                    error: Some(msg),
                    missing_java_major: None,
                }
            }
        }
    }
}

fn append_arg_item(
    item: &Value,
    target: &mut Vec<String>,
    vars: &HashMap<&str, String>,
    features: &HashMap<&str, bool>,
) {
    if let Some(s) = item.as_str() {
        target.push(replace_placeholders(s, vars));
        return;
    }
    if let Some(obj) = item.as_object() {
        if !rules_allow(obj.get("rules").and_then(|v| v.as_array()), features) {
            return;
        }
        match obj.get("value") {
            Some(Value::String(s)) => target.push(replace_placeholders(s, vars)),
            Some(Value::Array(arr)) => {
                for v in arr {
                    if let Some(s) = v.as_str() {
                        target.push(replace_placeholders(s, vars));
                    }
                }
            }
            _ => {}
        }
    }
}

fn extract_natives_jar(jar_path: &Path, dest_dir: &Path) {
    let Ok(file) = File::open(jar_path) else {
        return;
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return;
    };
    for i in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(i) else {
            continue;
        };
        let name = entry.name().to_string();
        if entry.is_dir() || name.starts_with("META-INF/") {
            continue;
        }
        let out_path = dest_dir.join(&name);
        if let Some(parent) = out_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut out_file) = File::create(&out_path) {
            let _ = std::io::copy(&mut entry, &mut out_file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_play_args_handle_realms_modern_and_legacy() {
        assert_eq!(
            build_quick_play_extra_args(Some("12345"), Some("a:25565"), Some("2025-01-01T00:00:00Z")),
            vec!["--quickPlayRealms", "12345"]
        );
        assert_eq!(
            build_quick_play_extra_args(None, Some("127.0.0.1:25570"), Some("2024-06-01T00:00:00Z")),
            vec!["--quickPlayMultiplayer", "127.0.0.1:25570"]
        );
        assert_eq!(
            build_quick_play_extra_args(None, Some("127.0.0.1:25570"), Some("2022-06-01T00:00:00Z")),
            vec!["--server", "127.0.0.1", "--port", "25570"]
        );
    }

    #[test]
    fn maven_coordinate_converts_to_path() {
        assert_eq!(
            maven_name_to_path("net.fabricmc:fabric-loader:0.16.9").as_deref(),
            Some("net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar")
        );
        assert_eq!(
            maven_name_to_path("org.lwjgl:lwjgl:3.3.3:natives-windows").as_deref(),
            Some("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar")
        );
    }

    #[test]
    fn zip_path_sanitizer_blocks_traversal() {
        let base = Path::new(r"D:\Games\.minecraft");
        assert!(MinecraftService::safe_join_zip_path(base, "../evil.jar").is_none());
        assert!(MinecraftService::safe_join_zip_path(base, "/etc/passwd").is_none());
        assert!(MinecraftService::safe_join_zip_path(base, "C:/Windows/a.dll").is_none());
        assert!(MinecraftService::safe_join_zip_path(base, "mods/sodium.jar").is_some());
    }
}
