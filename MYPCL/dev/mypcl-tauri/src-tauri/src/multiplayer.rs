use crate::config::ConfigStore;
use crate::http::{build_download_client, build_http_client};
use crate::models::{
    InstallTaskProgress, MultiplayerPeer, MultiplayerStatus, PortablePaths, RoomTicketPayload,
};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use futures_util::StreamExt;
use rand::{Rng, RngCore};
use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader, Cursor, Read};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

const TICKET_PREFIX: &str = "MYPCL-";
const DEFAULT_HOST_VIRTUAL_IP: &str = "10.144.144.1";
const DEFAULT_HOST_MAPPED_IP: &str = "10.144.200.1";
const DEFAULT_GUEST_VIRTUAL_IP_PREFIX: &str = "10.144.144.";

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn generate_room_credentials(
    lan_port: u16,
    relay_url: Option<&str>,
) -> Result<RoomTicketPayload, String> {
    if lan_port == 0 {
        return Err("端口号必须在 1 ~ 65535 之间。".to_string());
    }
    let mut suffix_bytes = [0u8; 3];
    let mut secret_bytes = [0u8; 6];
    let mut rng = rand::thread_rng();
    rng.fill_bytes(&mut suffix_bytes);
    rng.fill_bytes(&mut secret_bytes);
    let suffix: String = suffix_bytes.iter().map(|b| format!("{:02x}", b)).collect();
    let secret = URL_SAFE_NO_PAD.encode(secret_bytes);
    Ok(RoomTicketPayload {
        v: 1,
        n: format!("mypcl-{}", suffix),
        s: secret,
        p: lan_port,
        r: relay_url
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
    })
}

pub fn encode_room_ticket(payload: &RoomTicketPayload) -> Result<String, String> {
    if payload.p == 0 {
        return Err("房间端口号无效（应为 1 ~ 65535）。".to_string());
    }
    if payload.n.trim().is_empty() || payload.s.trim().is_empty() {
        return Err("房间网络信息不完整。".to_string());
    }
    let json = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    Ok(format!("{}{}", TICKET_PREFIX, URL_SAFE_NO_PAD.encode(json)))
}

pub fn decode_room_ticket(raw_code: &str) -> Result<RoomTicketPayload, String> {
    let cleaned = raw_code.trim();
    let rest = cleaned
        .strip_prefix(TICKET_PREFIX)
        .ok_or_else(|| "无效的房间码格式（应以 MYPCL- 开头）。".to_string())?;
    let bytes = URL_SAFE_NO_PAD
        .decode(rest.trim_end_matches('='))
        .map_err(|_| "房间码无法解析，请确认是否复制完整。".to_string())?;
    let parsed: RoomTicketPayload = serde_json::from_slice(&bytes)
        .map_err(|_| "房间码无法解析，请确认是否复制完整。".to_string())?;
    if parsed.v != 1 || parsed.n.trim().is_empty() || parsed.s.trim().is_empty() || parsed.p == 0 {
        return Err("房间码字段无效或版本不兼容。".to_string());
    }
    Ok(RoomTicketPayload {
        v: 1,
        n: parsed.n.trim().to_string(),
        s: parsed.s.trim().to_string(),
        p: parsed.p,
        r: parsed.r.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
    })
}

pub fn parse_easytier_peers_output(raw: &str) -> Vec<MultiplayerPeer> {
    let mut peers = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') || !trimmed.ends_with('|') {
            continue;
        }
        let inner = &trimmed[1..trimmed.len() - 1];
        let cols: Vec<&str> = inner.split('|').map(str::trim).collect();
        if cols.len() < 8 {
            continue;
        }
        let ipv4_raw = cols[0];
        if ipv4_raw.is_empty()
            || ipv4_raw == "ipv4"
            || ipv4_raw.chars().all(|c| c == '-')
        {
            continue;
        }
        let ipv4 = ipv4_raw
            .split('/')
            .next()
            .unwrap_or(ipv4_raw)
            .to_string();
        let hostname = if cols[1].is_empty() {
            "peer".to_string()
        } else {
            cols[1].to_string()
        };
        let lower_cost = cols[2].to_ascii_lowercase();
        let latency_ms = cols[3].parse::<f64>().ok().filter(|n| n.is_finite());
        let tunnel_proto = if cols[7].is_empty() || cols[7] == "-" {
            "-".to_string()
        } else {
            cols[7].to_string()
        };
        let is_self = lower_cost == "local";
        peers.push(MultiplayerPeer {
            ipv4,
            hostname,
            cost: if lower_cost.is_empty() {
                "unknown".to_string()
            } else {
                lower_cost
            },
            latency_ms,
            tunnel_proto,
            is_self,
        });
    }
    peers
}

struct PlatformHint {
    asset_token: String,
    core_name: &'static str,
    cli_name: &'static str,
    os_label: &'static str,
}

fn platform_asset_hint() -> PlatformHint {
    let arch = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    };
    if cfg!(target_os = "windows") {
        PlatformHint {
            asset_token: format!("easytier-windows-{}", arch),
            core_name: "easytier-core.exe",
            cli_name: "easytier-cli.exe",
            os_label: "Win",
        }
    } else if cfg!(target_os = "macos") {
        PlatformHint {
            asset_token: format!("easytier-macos-{}", arch),
            core_name: "easytier-core",
            cli_name: "easytier-cli",
            os_label: "macOS",
        }
    } else {
        PlatformHint {
            asset_token: format!("easytier-linux-{}", arch),
            core_name: "easytier-core",
            cli_name: "easytier-cli",
            os_label: "Linux",
        }
    }
}

fn find_available_port(preferred: u16) -> u16 {
    if let Ok(listener) = TcpListener::bind(("127.0.0.1", preferred)) {
        if let Ok(addr) = listener.local_addr() {
            return addr.port();
        }
    }
    if let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) {
        if let Ok(addr) = listener.local_addr() {
            return addr.port();
        }
    }
    preferred
}

fn build_relay_args(primary: &str, all: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut args = Vec::new();
    for item in std::iter::once(primary).chain(all.iter().map(String::as_str)) {
        let trimmed = item.trim();
        if trimmed.is_empty() || !seen.insert(trimmed.to_string()) {
            continue;
        }
        args.push("-p".to_string());
        args.push(trimmed.to_string());
        if seen.len() >= 3 {
            break;
        }
    }
    args
}

struct InnerState {
    status: MultiplayerStatus,
    proc: Option<Child>,
    rpc_port: u16,
    poll_stop: Option<Arc<AtomicBool>>,
}

pub struct MultiplayerService {
    paths: PortablePaths,
    config_store: Arc<ConfigStore>,
    inner: Arc<Mutex<InnerState>>,
}

impl MultiplayerService {
    pub fn new(paths: PortablePaths, config_store: Arc<ConfigStore>) -> Self {
        let installed = Self::check_binaries(&paths);
        Self {
            paths,
            config_store,
            inner: Arc::new(Mutex::new(InnerState {
                status: MultiplayerStatus {
                    running: false,
                    mode: "idle".to_string(),
                    binary_installed: installed,
                    binary_version: None,
                    room_code: None,
                    lan_port: None,
                    local_forward_port: None,
                    local_join_address: None,
                    peers: Vec::new(),
                    last_error: None,
                    logs: Vec::new(),
                },
                proc: None,
                rpc_port: 15888,
                poll_stop: None,
            })),
        }
    }

    fn binary_paths(&self) -> (PathBuf, PathBuf) {
        let hint = platform_asset_hint();
        let dir = Path::new(&self.paths.easytier_dir);
        (dir.join(hint.core_name), dir.join(hint.cli_name))
    }

    fn check_binaries(paths: &PortablePaths) -> bool {
        let hint = platform_asset_hint();
        let dir = Path::new(&paths.easytier_dir);
        dir.join(hint.core_name).exists() && dir.join(hint.cli_name).exists()
    }

    pub fn has_binaries(&self) -> bool {
        Self::check_binaries(&self.paths)
    }

    pub fn get_status(&self) -> MultiplayerStatus {
        let mut guard = self.inner.lock().unwrap();
        guard.status.binary_installed = Self::check_binaries(&self.paths);
        guard.status.clone()
    }

    fn emit_status(&self, app: &AppHandle) {
        let status = self.get_status();
        let _ = app.emit("mp:status", status);
    }

    fn push_log_locked(state: &mut InnerState, line: &str) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }
        state.status.logs.push(trimmed.to_string());
        if state.status.logs.len() > 60 {
            let drain = state.status.logs.len() - 60;
            state.status.logs.drain(0..drain);
        }
    }

    pub async fn download_easytier(&self, app: &AppHandle) -> Result<MultiplayerStatus, String> {
        let hint = platform_asset_hint();
        let emit_prog =
            |stage: &str, progress: u32, detail: Option<String>, done: Option<bool>, err: Option<String>| {
                let _ = app.emit(
                    "mp:downloadProgress",
                    InstallTaskProgress {
                        id: "easytier".to_string(),
                        stage: stage.to_string(),
                        progress,
                        detail,
                        done,
                        error: err,
                    },
                );
            };

        emit_prog("正在查询 EasyTier 最新版本...", 10, None, None, None);

        let client = build_http_client();
        let release_res = client
            .get("https://api.github.com/repos/EasyTier/EasyTier/releases/latest")
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| {
                let msg = format!("查询 EasyTier Release 失败：{}", e);
                self.record_error(&msg, app);
                emit_prog("EasyTier 安装失败", 0, Some(msg.clone()), Some(true), Some(msg.clone()));
                msg
            })?;

        if !release_res.status().is_success() {
            let msg = format!("查询 EasyTier Release 失败（HTTP {}）", release_res.status().as_u16());
            self.record_error(&msg, app);
            emit_prog("EasyTier 安装失败", 0, Some(msg.clone()), Some(true), Some(msg.clone()));
            return Err(msg);
        }

        let release: serde_json::Value = release_res.json().await.map_err(|e| e.to_string())?;
        let tag_name = release["tag_name"].as_str().unwrap_or("latest").to_string();
        let assets = release["assets"].as_array().cloned().unwrap_or_default();
        let token_lower = hint.asset_token.to_ascii_lowercase();
        let asset = assets.iter().find(|a| {
            let name = a["name"].as_str().unwrap_or("").to_ascii_lowercase();
            name.contains(&token_lower) && name.ends_with(".zip")
        });

        let Some(asset) = asset else {
            let msg = format!("未找到适用于 {} 的 EasyTier 安装包。", hint.asset_token);
            self.record_error(&msg, app);
            emit_prog("EasyTier 安装失败", 0, Some(msg.clone()), Some(true), Some(msg.clone()));
            return Err(msg);
        };

        let asset_name = asset["name"].as_str().unwrap_or("easytier.zip").to_string();
        let dl_url = asset["browser_download_url"].as_str().unwrap_or("").to_string();
        let fallback_total = asset["size"].as_u64().unwrap_or(0);

        emit_prog(
            &format!("正在下载 {}...", asset_name),
            25,
            Some(tag_name.clone()),
            None,
            None,
        );

        let dl_client = build_download_client();
        let dl_res = dl_client.get(&dl_url).send().await.map_err(|e| {
            let msg = format!("下载 EasyTier 失败：{}", e);
            self.record_error(&msg, app);
            emit_prog("EasyTier 安装失败", 0, Some(msg.clone()), Some(true), Some(msg.clone()));
            msg
        })?;

        if !dl_res.status().is_success() {
            let msg = format!("下载 EasyTier 失败（HTTP {}）", dl_res.status().as_u16());
            self.record_error(&msg, app);
            emit_prog("EasyTier 安装失败", 0, Some(msg.clone()), Some(true), Some(msg.clone()));
            return Err(msg);
        }

        let total = dl_res.content_length().unwrap_or(fallback_total);
        let mut bytes = Vec::new();
        let mut stream = dl_res.bytes_stream();
        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res.map_err(|e| {
                let msg = format!("下载 EasyTier 中断：{}", e);
                self.record_error(&msg, app);
                emit_prog("EasyTier 安装失败", 0, Some(msg.clone()), Some(true), Some(msg.clone()));
                msg
            })?;
            bytes.extend_from_slice(&chunk);
            if total > 0 {
                let pct = 25 + ((bytes.len() as f64 / total as f64) * 57.0).round() as u32;
                emit_prog(
                    &format!("正在下载 {}...", asset_name),
                    pct.min(82),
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

        emit_prog("正在解压 EasyTier 内核...", 88, None, None, None);
        fs::create_dir_all(&self.paths.easytier_dir).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| format!("解压 EasyTier 失败：{}", e))?;

        let targets = [
            hint.core_name.to_ascii_lowercase(),
            hint.cli_name.to_ascii_lowercase(),
        ];

        for i in 0..archive.len() {
            let mut file = match archive.by_index(i) {
                Ok(f) => f,
                Err(_) => continue,
            };
            if file.is_dir() {
                continue;
            }
            let entry_name = file.name().to_string();
            let base = Path::new(&entry_name)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            if targets.contains(&base.to_ascii_lowercase()) {
                let out_path = Path::new(&self.paths.easytier_dir).join(&base);
                let mut data = Vec::new();
                file.read_to_end(&mut data).map_err(|e| e.to_string())?;
                fs::write(&out_path, &data).map_err(|e| e.to_string())?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(0o755));
                }
            }
        }

        if !self.has_binaries() {
            let msg = "压缩包内未找到 easytier-core 或 easytier-cli 可执行文件。".to_string();
            self.record_error(&msg, app);
            emit_prog("EasyTier 安装失败", 0, Some(msg.clone()), Some(true), Some(msg.clone()));
            return Err(msg);
        }

        {
            let mut guard = self.inner.lock().unwrap();
            guard.status.binary_version = Some(tag_name.clone());
            guard.status.binary_installed = true;
            guard.status.last_error = None;
            Self::push_log_locked(&mut guard, &format!("已安装 EasyTier {}", tag_name));
        }
        emit_prog(
            &format!("EasyTier {} 安装完成！", tag_name),
            100,
            None,
            Some(true),
            None,
        );
        self.emit_status(app);
        Ok(self.get_status())
    }

    fn record_error(&self, msg: &str, app: &AppHandle) {
        {
            let mut guard = self.inner.lock().unwrap();
            guard.status.last_error = Some(msg.to_string());
        }
        self.emit_status(app);
    }

    pub fn host_room(
        &self,
        app: &AppHandle,
        lan_port: u16,
        relay_url: Option<&str>,
    ) -> Result<MultiplayerStatus, String> {
        if !self.has_binaries() {
            return Err("请先点击「下载联机核心（EasyTier）」。".to_string());
        }
        self.stop_sync();

        let relays = self.config_store.get().easytier_relays;
        let primary_relay = relay_url
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| relays.first().map(String::as_str))
            .unwrap_or("");
        let ticket = generate_room_credentials(lan_port, Some(primary_relay))?;
        let room_code = encode_room_ticket(&ticket)?;
        let rpc_port = find_available_port(15888);
        let hint = platform_asset_hint();

        let mut args = vec![
            "--no-tun".to_string(),
            "--network-name".to_string(),
            ticket.n.clone(),
            "--network-secret".to_string(),
            ticket.s.clone(),
            "--ipv4".to_string(),
            DEFAULT_HOST_VIRTUAL_IP.to_string(),
            "--hostname".to_string(),
            format!("Host-{}", hint.os_label),
            "--rpc-portal".to_string(),
            format!("127.0.0.1:{}", rpc_port),
            "-n".to_string(),
            format!("127.0.0.1/32->{}/32", DEFAULT_HOST_MAPPED_IP),
            "--tcp-whitelist".to_string(),
            ticket.p.to_string(),
            "--udp-whitelist".to_string(),
            ticket.p.to_string(),
        ];
        args.extend(build_relay_args(primary_relay, &relays));

        let next = MultiplayerStatus {
            running: true,
            mode: "host".to_string(),
            binary_installed: true,
            binary_version: self.get_status().binary_version,
            room_code: Some(room_code),
            lan_port: Some(ticket.p),
            local_forward_port: Some(ticket.p),
            local_join_address: Some(format!("127.0.0.1:{}", ticket.p)),
            peers: Vec::new(),
            last_error: None,
            logs: vec![format!("正在创建房间（映射本地局域网端口 {}）...", ticket.p)],
        };
        self.launch_core(app, args, rpc_port, next)?;
        Ok(self.get_status())
    }

    pub fn join_room(
        &self,
        app: &AppHandle,
        room_code: &str,
        local_port_opt: Option<u16>,
    ) -> Result<MultiplayerStatus, String> {
        if !self.has_binaries() {
            return Err("请先点击「下载联机核心（EasyTier）」。".to_string());
        }
        let ticket = decode_room_ticket(room_code)?;
        self.stop_sync();

        let relays = self.config_store.get().easytier_relays;
        let preferred_local = local_port_opt.filter(|&p| p > 0).unwrap_or(25570);
        let local_port = find_available_port(preferred_local);
        let rpc_port = find_available_port(15889);
        let random_octet: u8 = rand::thread_rng().gen_range(10..210);
        let guest_ip = format!("{}{}", DEFAULT_GUEST_VIRTUAL_IP_PREFIX, random_octet);
        let hint = platform_asset_hint();
        let primary_relay = ticket
            .r
            .as_deref()
            .or_else(|| relays.first().map(String::as_str))
            .unwrap_or("");

        let mut args = vec![
            "--no-tun".to_string(),
            "--network-name".to_string(),
            ticket.n.clone(),
            "--network-secret".to_string(),
            ticket.s.clone(),
            "--ipv4".to_string(),
            guest_ip,
            "--hostname".to_string(),
            format!("Player-{}", hint.os_label),
            "--rpc-portal".to_string(),
            format!("127.0.0.1:{}", rpc_port),
            "--port-forward".to_string(),
            format!(
                "tcp://127.0.0.1:{}/{}:{}",
                local_port, DEFAULT_HOST_MAPPED_IP, ticket.p
            ),
            "--port-forward".to_string(),
            format!(
                "udp://127.0.0.1:{}/{}:{}",
                local_port, DEFAULT_HOST_MAPPED_IP, ticket.p
            ),
        ];
        args.extend(build_relay_args(primary_relay, &relays));

        let next = MultiplayerStatus {
            running: true,
            mode: "guest".to_string(),
            binary_installed: true,
            binary_version: self.get_status().binary_version,
            room_code: Some(room_code.trim().to_string()),
            lan_port: Some(ticket.p),
            local_forward_port: Some(local_port),
            local_join_address: Some(format!("127.0.0.1:{}", local_port)),
            peers: Vec::new(),
            last_error: None,
            logs: vec![format!("正在加入房间，本地直连地址 127.0.0.1:{}...", local_port)],
        };
        self.launch_core(app, args, rpc_port, next)?;
        Ok(self.get_status())
    }

    fn launch_core(
        &self,
        app: &AppHandle,
        args: Vec<String>,
        rpc_port: u16,
        next_status: MultiplayerStatus,
    ) -> Result<(), String> {
        let (core, cli) = self.binary_paths();
        let mut cmd = Command::new(&core);
        cmd.args(&args)
            .current_dir(&self.paths.easytier_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("启动 EasyTier 失败：{}", e))?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let stop_flag = Arc::new(AtomicBool::new(false));

        {
            let mut guard = self.inner.lock().unwrap();
            guard.status = next_status;
            guard.rpc_port = rpc_port;
            guard.proc = Some(child);
            guard.poll_stop = Some(stop_flag.clone());
        }
        self.emit_status(app);

        // Stream stdout
        if let Some(out) = stdout {
            let inner = self.inner.clone();
            let app_c = app.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(out).lines().flatten() {
                    let s = {
                        let mut g = inner.lock().unwrap();
                        Self::push_log_locked(&mut g, &line);
                        g.status.clone()
                    };
                    let _ = app_c.emit("mp:status", s);
                }
            });
        }

        // Stream stderr
        if let Some(err) = stderr {
            let inner = self.inner.clone();
            let app_c = app.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(err).lines().flatten() {
                    let s = {
                        let mut g = inner.lock().unwrap();
                        Self::push_log_locked(&mut g, &format!("[stderr] {}", line));
                        g.status.clone()
                    };
                    let _ = app_c.emit("mp:status", s);
                }
            });
        }

        // Poll peers via easytier-cli
        let inner = self.inner.clone();
        let app_c = app.clone();
        std::thread::spawn(move || {
            while !stop_flag.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(2500));
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                // Check if child exited
                let exited = {
                    let mut g = inner.lock().unwrap();
                    if let Some(ref mut c) = g.proc {
                        match c.try_wait() {
                            Ok(Some(status)) => {
                                g.proc = None;
                                g.status.running = false;
                                g.status.mode = "idle".to_string();
                                Self::push_log_locked(
                                    &mut g,
                                    &format!(
                                        "EasyTier 已退出（code={}）",
                                        status
                                            .code()
                                            .map(|n| n.to_string())
                                            .unwrap_or_else(|| "null".to_string())
                                    ),
                                );
                                Some(g.status.clone())
                            }
                            _ => None,
                        }
                    } else {
                        break;
                    }
                };
                if let Some(s) = exited {
                    let _ = app_c.emit("mp:status", s);
                    break;
                }

                let mut cli_cmd = Command::new(&cli);
                cli_cmd
                    .args(["--rpc-portal", &format!("127.0.0.1:{}", rpc_port), "peer"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null());
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cli_cmd.creation_flags(CREATE_NO_WINDOW);
                }
                if let Ok(output) = cli_cmd.output() {
                    if output.status.success() {
                        let text = String::from_utf8_lossy(&output.stdout);
                        let peers = parse_easytier_peers_output(&text);
                        let s = {
                            let mut g = inner.lock().unwrap();
                            g.status.peers = peers;
                            g.status.clone()
                        };
                        let _ = app_c.emit("mp:status", s);
                    }
                }
            }
        });

        Ok(())
    }

    pub fn stop_sync(&self) {
        let mut guard = self.inner.lock().unwrap();
        if let Some(flag) = guard.poll_stop.take() {
            flag.store(true, Ordering::SeqCst);
        }
        if let Some(mut child) = guard.proc.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        guard.status.running = false;
        guard.status.mode = "idle".to_string();
        guard.status.room_code = None;
        guard.status.lan_port = None;
        guard.status.local_forward_port = None;
        guard.status.local_join_address = None;
        guard.status.peers.clear();
    }

    pub fn stop(&self, app: &AppHandle) -> MultiplayerStatus {
        self.stop_sync();
        self.emit_status(app);
        self.get_status()
    }
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedLanPort {
    pub port: u16,
    pub motd: Option<String>,
    pub source: String,
}

fn parse_lan_broadcast_packet(text: &str) -> Option<(u16, Option<String>)> {
    let ad_start = text.find("[AD]")?;
    let ad_rest = &text[ad_start + 4..];
    let ad_end = ad_rest.find("[/AD]")?;
    let port: u16 = ad_rest[..ad_end].trim().parse().ok()?;
    if port == 0 {
        return None;
    }
    let motd = text.find("[MOTD]").and_then(|ms| {
        let mrest = &text[ms + 6..];
        let me = mrest.find("[/MOTD]")?;
        let val = mrest[..me].trim();
        if val.is_empty() {
            None
        } else {
            Some(val.to_string())
        }
    });
    Some((port, motd))
}

fn parse_lan_port_from_log(text: &str) -> Option<u16> {
    let re = regex::Regex::new(
        r"(?i)(?:Started serving on\s+(\d{2,5})|本地游戏已在端口\s*(\d{2,5})\s*上开启|已在連接埠\s*(\d{2,5})\s*開啟區域網路)",
    )
    .ok()?;
    let mut last_port: Option<u16> = None;
    for caps in re.captures_iter(text) {
        let m = caps.get(1).or_else(|| caps.get(2)).or_else(|| caps.get(3));
        if let Some(val) = m {
            if let Ok(p) = val.as_str().parse::<u16>() {
                if p > 0 {
                    last_port = Some(p);
                }
            }
        }
    }
    last_port
}

fn is_local_tcp_port_open(port: u16) -> bool {
    let addr: std::net::SocketAddr = match format!("127.0.0.1:{}", port).parse() {
        Ok(a) => a,
        Err(_) => return false,
    };
    std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(120)).is_ok()
}

fn detect_lan_port_from_broadcast() -> Option<DetectedLanPort> {
    let sock = std::net::UdpSocket::bind(("0.0.0.0", 4445)).ok()?;
    let mcast = std::net::Ipv4Addr::new(224, 0, 2, 60);
    let _ = sock.join_multicast_v4(&mcast, &std::net::Ipv4Addr::UNSPECIFIED);
    let _ = sock.set_read_timeout(Some(std::time::Duration::from_millis(1100)));
    let mut buf = [0u8; 1024];
    for _ in 0..2 {
        match sock.recv_from(&mut buf) {
            Ok((len, _src)) => {
                let text = String::from_utf8_lossy(&buf[..len]);
                if let Some((port, motd)) = parse_lan_broadcast_packet(&text) {
                    if is_local_tcp_port_open(port) {
                        return Some(DetectedLanPort {
                            port,
                            motd,
                            source: "broadcast".to_string(),
                        });
                    }
                }
            }
            Err(_) => break,
        }
    }
    None
}

fn read_log_tail(path: &Path, max_bytes: usize) -> Option<String> {
    use std::io::{Seek, SeekFrom};
    let mut f = fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len() as usize;
    let start = len.saturating_sub(max_bytes);
    f.seek(SeekFrom::Start(start as u64)).ok()?;
    let mut buf = Vec::with_capacity(len.saturating_sub(start));
    f.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn detect_lan_port_from_logs(config_store: &ConfigStore) -> Option<DetectedLanPort> {
    let cfg = config_store.get();
    let mut candidates: Vec<PathBuf> = Vec::new();
    let game_dir = PathBuf::from(&cfg.game_dir);
    if !cfg.selected_instance_id.trim().is_empty() {
        candidates.push(
            game_dir
                .join("versions")
                .join(&cfg.selected_instance_id)
                .join("logs")
                .join("latest.log"),
        );
    }
    candidates.push(game_dir.join("logs").join("latest.log"));
    if let Some(official) = crate::minecraft::MinecraftService::detect_official_game_dir() {
        candidates.push(PathBuf::from(official).join("logs").join("latest.log"));
    }

    // Sort candidates by most recently modified first
    let mut existing: Vec<(std::time::SystemTime, PathBuf)> = candidates
        .into_iter()
        .filter_map(|p| {
            let meta = fs::metadata(&p).ok()?;
            let mtime = meta.modified().ok().unwrap_or(std::time::UNIX_EPOCH);
            Some((mtime, p))
        })
        .collect();
    existing.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, path) in existing {
        if let Some(tail) = read_log_tail(&path, 32_768) {
            if let Some(port) = parse_lan_port_from_log(&tail) {
                if is_local_tcp_port_open(port) {
                    return Some(DetectedLanPort {
                        port,
                        motd: None,
                        source: "log".to_string(),
                    });
                }
            }
        }
    }
    None
}

impl MultiplayerService {
    pub fn detect_lan_port(&self) -> Option<DetectedLanPort> {
        // Prefer instant log check (zero latency if open), then fall back to Minecraft UDP multicast.
        if let Some(hit) = detect_lan_port_from_logs(&self.config_store) {
            return Some(hit);
        }
        detect_lan_port_from_broadcast()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lan_broadcast_packet_and_logs() {
        let pkt = "[MOTD]mingf - 新的世界[/MOTD][AD]63262[/AD]";
        let (port, motd) = parse_lan_broadcast_packet(pkt).unwrap();
        assert_eq!(port, 63262);
        assert_eq!(motd.as_deref(), Some("mingf - 新的世界"));

        assert_eq!(
            parse_lan_port_from_log("[16:00:01] [Render thread/INFO]: [System] [CHAT] Started serving on 63262"),
            Some(63262)
        );
        assert_eq!(
            parse_lan_port_from_log("[16:00:01] [Render thread/INFO]: [CHAT] 本地游戏已在端口 54321 上开启"),
            Some(54321)
        );
        assert_eq!(
            parse_lan_port_from_log("first Started serving on 11111\nsecond Started serving on 63262"),
            Some(63262)
        );
    }

    #[test]
    fn room_ticket_roundtrip() {
        let ticket = generate_room_credentials(25565, Some("tcp://public.easytier.top:11010")).unwrap();
        let code = encode_room_ticket(&ticket).unwrap();
        assert!(code.starts_with("MYPCL-"));
        let decoded = decode_room_ticket(&code).unwrap();
        assert_eq!(decoded.n, ticket.n);
        assert_eq!(decoded.s, ticket.s);
        assert_eq!(decoded.p, 25565);
        assert_eq!(decoded.r.as_deref(), Some("tcp://public.easytier.top:11010"));
    }

    #[test]
    fn parses_easytier_peer_table() {
        let sample = r#"
+------------------+--------------+-------+------------+-----------+----------+------------+--------------+
| ipv4             | hostname     | cost  | lat_ms     | loss_rate | rx_bytes | tx_bytes   | tunnel_proto |
+------------------+--------------+-------+------------+-----------+----------+------------+--------------+
| 10.144.144.1/24  | Host-Win     | Local | 0          | 0.00      | 0 B      | 0 B        | -            |
| 10.144.144.42/24 | Player-macOS | p2p   | 23.4       | 0.00      | 1.2 MB   | 850 KB     | udp          |
+------------------+--------------+-------+------------+-----------+----------+------------+--------------+
"#;
        let peers = parse_easytier_peers_output(sample);
        assert_eq!(peers.len(), 2);
        assert!(peers[0].is_self);
        assert_eq!(peers[0].ipv4, "10.144.144.1");
        assert!(!peers[1].is_self);
        assert_eq!(peers[1].hostname, "Player-macOS");
        assert_eq!(peers[1].latency_ms, Some(23.4));
        assert_eq!(peers[1].tunnel_proto, "udp");
    }
}
