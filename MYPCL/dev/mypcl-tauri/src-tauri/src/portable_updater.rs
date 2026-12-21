use crate::http::{build_download_client, build_http_client};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use futures_util::StreamExt;
use minisign_verify::{PublicKey, Signature};
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::Path;
use tauri::{AppHandle, Emitter};

const WINDOWS_MANIFEST_URL: &str =
    "https://github.com/ming560381-cloud/MYPCL-macOS-build/releases/latest/download/latest-windows.json";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableUpdateCheckResult {
    pub is_portable: bool,
    pub available: bool,
    pub version: String,
    pub date: String,
    pub body: String,
    pub url: String,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableUpdateProgress {
    pub progress: u32,
    pub stage: String,
}

pub fn is_windows_portable_mode() -> bool {
    if !cfg!(target_os = "windows") {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(dir) = exe.parent() else {
        return false;
    };
    // NSIS installs place uninstall.exe beside the executable; portable single-file builds do not.
    !dir.join("uninstall.exe").exists()
}

fn parse_version_tuple(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches('v')
        .split(['-', '+'])
        .next()
        .unwrap_or("")
        .split('.')
        .map(|s| s.parse::<u64>().unwrap_or(0))
        .collect()
}

fn is_newer_version(remote: &str, current: &str) -> bool {
    let r = parse_version_tuple(remote);
    let c = parse_version_tuple(current);
    let len = r.len().max(c.len());
    for i in 0..len {
        let rv = *r.get(i).unwrap_or(&0);
        let cv = *c.get(i).unwrap_or(&0);
        if rv != cv {
            return rv > cv;
        }
    }
    false
}

fn load_embedded_pubkey() -> Result<PublicKey, String> {
    let conf: Value = serde_json::from_str(include_str!("../tauri.conf.json"))
        .map_err(|e| format!("读取内置配置失败：{}", e))?;
    let pubkey_b64 = conf["plugins"]["updater"]["pubkey"]
        .as_str()
        .ok_or_else(|| "内置更新公钥缺失".to_string())?;
    let decoded = BASE64
        .decode(pubkey_b64.trim())
        .map_err(|e| format!("解码公钥失败：{}", e))?;
    let text = String::from_utf8(decoded).map_err(|e| format!("公钥编码无效：{}", e))?;
    PublicKey::decode(&text).map_err(|e| format!("解析公钥失败：{}", e))
}

fn verify_minisign(bytes: &[u8], sig_b64: &str) -> Result<(), String> {
    let pk = load_embedded_pubkey()?;
    let raw = BASE64
        .decode(sig_b64.trim())
        .map_err(|e| format!("更新签名 Base64 无效：{}", e))?;
    let text = String::from_utf8(raw).map_err(|e| format!("更新签名编码无效：{}", e))?;
    let sig = Signature::decode(&text).map_err(|e| format!("解析更新签名失败：{}", e))?;
    pk.verify(bytes, &sig, false)
        .map_err(|_| "更新包签名校验失败，已取消替换以保障安全".to_string())
}

#[cfg(target_os = "windows")]
fn spawn_replace_and_relaunch(tmp_exe: &Path, target_exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    // Never combine CREATE_NO_WINDOW with DETACHED_PROCESS on Windows (Microsoft docs forbid it).
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let bat_dir = tmp_exe
        .parent()
        .ok_or_else(|| "无法获取临时更新目录".to_string())?;
    let bat_path = bat_dir.join(".apply-update.cmd");
    let log_path = bat_dir.join("logs").join("update.log");
    let _ = fs::create_dir_all(bat_dir.join("logs"));

    let tmp_s = tmp_exe.to_string_lossy().replace('/', "\\");
    let dst_s = target_exe.to_string_lossy().replace('/', "\\");
    let log_s = log_path.to_string_lossy().replace('/', "\\");
    let bat_s = bat_path.to_string_lossy().replace('/', "\\");

    // Use ping for delay (works cleanly with redirected/no-console stdin; timeout fails there).
    let bat_content = format!(
        "@echo off\r\n\
         chcp 65001 >nul\r\n\
         echo [%date% %time%] Start portable update >> \"{log}\"\r\n\
         ping -n 2 127.0.0.1 >nul\r\n\
         set \"OK=0\"\r\n\
         for /l %%i in (1,1,40) do (\r\n\
           move /y \"{tmp}\" \"{dst}\" >nul 2>&1\r\n\
           if not errorlevel 1 (\r\n\
             set \"OK=1\"\r\n\
             goto done\r\n\
           )\r\n\
           ping -n 2 127.0.0.1 >nul\r\n\
         )\r\n\
         :done\r\n\
         echo [%date% %time%] Replace result OK=%OK% >> \"{log}\"\r\n\
         if exist \"{dst}\" (\r\n\
           start \"\" \"{dst}\"\r\n\
         )\r\n\
         del /q \"%~f0\" >nul 2>&1\r\n",
        log = log_s,
        tmp = tmp_s,
        dst = dst_s
    );
    fs::write(&bat_path, bat_content.as_bytes())
        .map_err(|e| format!("写入更新脚本失败：{}", e))?;

    Command::new("cmd.exe")
        .args(["/C", &bat_s])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("启动原地更新替换进程失败：{}", e))?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn spawn_replace_and_relaunch(_tmp_exe: &Path, _target_exe: &Path) -> Result<(), String> {
    Err("仅支持 Windows 便携版原地更新".to_string())
}

pub async fn check_portable_update(app: &AppHandle) -> Result<PortableUpdateCheckResult, String> {
    if !is_windows_portable_mode() {
        return Ok(PortableUpdateCheckResult {
            is_portable: false,
            available: false,
            version: String::new(),
            date: String::new(),
            body: String::new(),
            url: String::new(),
            signature: String::new(),
        });
    }

    let current_ver = app.package_info().version.to_string();
    let client = build_http_client();
    let res = client
        .get(WINDOWS_MANIFEST_URL)
        .send()
        .await
        .map_err(|e| format!("请求更新清单失败：{}", e))?;
    if !res.status().is_success() {
        return Err(format!("更新清单返回 HTTP {}", res.status().as_u16()));
    }
    let json: Value = res
        .json()
        .await
        .map_err(|e| format!("解析更新清单失败：{}", e))?;

    let remote_ver = json["version"].as_str().unwrap_or("").trim().to_string();
    let date = json["pub_date"].as_str().unwrap_or("").to_string();
    let body = json["notes"].as_str().unwrap_or("").to_string();

    if remote_ver.is_empty() || !is_newer_version(&remote_ver, &current_ver) {
        return Ok(PortableUpdateCheckResult {
            is_portable: true,
            available: false,
            version: remote_ver,
            date,
            body,
            url: String::new(),
            signature: String::new(),
        });
    }

    let url = json["portable"]["url"].as_str().unwrap_or("").trim().to_string();
    let signature = json["portable"]["signature"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();

    if url.is_empty() || signature.is_empty() {
        return Err(format!(
            "检测到新版本 v{}，但尚未包含便携版签名包（请等待最新 Release 构建完成）",
            remote_ver
        ));
    }

    Ok(PortableUpdateCheckResult {
        is_portable: true,
        available: true,
        version: remote_ver,
        date,
        body,
        url,
        signature,
    })
}

pub async fn install_portable_update(
    app: &AppHandle,
    data_dir: &str,
    url: &str,
    signature: &str,
) -> Result<(), String> {
    if !is_windows_portable_mode() {
        return Err("当前不是 Windows 便携版模式".to_string());
    }
    let target_exe =
        std::env::current_exe().map_err(|e| format!("获取当前程序路径失败：{}", e))?;
    let tmp_exe = Path::new(data_dir).join(".update-new.exe");

    let emit_prog = |progress: u32, stage: &str| {
        let _ = app.emit(
            "app:updateProgress",
            PortableUpdateProgress {
                progress,
                stage: stage.to_string(),
            },
        );
    };

    emit_prog(0, "正在下载便携版更新...");
    let client = build_download_client();
    let res = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("下载更新包失败：{}", e))?;
    if !res.status().is_success() {
        return Err(format!("下载更新包失败：HTTP {}", res.status().as_u16()));
    }

    let total = res.content_length().unwrap_or(0);
    let mut downloaded: u64 = 0;
    let mut buf: Vec<u8> = Vec::with_capacity(if total > 0 { total as usize } else { 0 });
    let mut stream = res.bytes_stream();
    let mut last_pct: u32 = 0;

    while let Some(chunk) = stream.next().await {
        let data = chunk.map_err(|e| format!("接收更新包中断：{}", e))?;
        downloaded += data.len() as u64;
        buf.extend_from_slice(&data);
        if total > 0 {
            let pct = ((downloaded as f64 / total as f64) * 95.0).round() as u32;
            if pct != last_pct {
                last_pct = pct;
                emit_prog(pct.min(95), "正在下载便携版更新...");
            }
        }
    }

    emit_prog(97, "正在校验数字签名...");
    verify_minisign(&buf, signature)?;

    if let Some(parent) = tmp_exe.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&tmp_exe, &buf).map_err(|e| format!("写入临时更新文件失败：{}", e))?;

    emit_prog(100, "校验通过，正在原地替换并重启...");
    spawn_replace_and_relaunch(&tmp_exe, &target_exe)?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_correctly() {
        assert!(is_newer_version("1.0.4", "1.0.3"));
        assert!(is_newer_version("v1.1.0", "1.0.9"));
        assert!(!is_newer_version("1.0.3", "1.0.3"));
        assert!(!is_newer_version("1.0.2", "1.0.3"));
    }

    #[test]
    fn loads_embedded_updater_pubkey() {
        assert!(load_embedded_pubkey().is_ok());
    }
}
