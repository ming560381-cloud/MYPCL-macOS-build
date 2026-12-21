use std::time::Duration;

fn normalize_proxy_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Windows ProxyServer can be "http=127.0.0.1:7897;https=127.0.0.1:7897"
    let candidate = if trimmed.contains('=') {
        let mut https_val = None;
        let mut http_val = None;
        let mut any_val = None;
        for part in trimmed.split(';') {
            if let Some((k, v)) = part.split_once('=') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim();
                if val.is_empty() {
                    continue;
                }
                if key == "https" {
                    https_val = Some(val);
                } else if key == "http" {
                    http_val = Some(val);
                } else if any_val.is_none() {
                    any_val = Some(val);
                }
            }
        }
        https_val.or(http_val).or(any_val)?
    } else {
        trimmed
    };

    if candidate.contains("://") {
        Some(candidate.to_string())
    } else {
        Some(format!("http://{}", candidate))
    }
}

#[cfg(target_os = "windows")]
fn detect_windows_system_proxy() -> Option<String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut enabled = false;
    let mut server: Option<String> = None;

    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 3 {
            match cols[0] {
                "ProxyEnable" => {
                    enabled = cols[2] == "0x1" || cols[2] == "1";
                }
                "ProxyServer" => {
                    server = Some(cols[2..].join(" "));
                }
                _ => {}
            }
        }
    }

    if enabled {
        server.as_deref().and_then(normalize_proxy_url)
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
fn detect_windows_system_proxy() -> Option<String> {
    None
}

#[cfg(target_os = "macos")]
fn detect_macos_system_proxy() -> Option<String> {
    use std::process::Command;

    let output = Command::new("scutil").arg("--proxy").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut https_enable = false;
    let mut https_host: Option<String> = None;
    let mut https_port: Option<String> = None;
    let mut http_enable = false;
    let mut http_host: Option<String> = None;
    let mut http_port: Option<String> = None;
    let mut socks_enable = false;
    let mut socks_host: Option<String> = None;
    let mut socks_port: Option<String> = None;

    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "HTTPSEnable" => https_enable = val == "1",
            "HTTPSProxy" => https_host = Some(val.to_string()),
            "HTTPSPort" => https_port = Some(val.to_string()),
            "HTTPEnable" => http_enable = val == "1",
            "HTTPProxy" => http_host = Some(val.to_string()),
            "HTTPPort" => http_port = Some(val.to_string()),
            "SOCKSEnable" => socks_enable = val == "1",
            "SOCKSProxy" => socks_host = Some(val.to_string()),
            "SOCKSPort" => socks_port = Some(val.to_string()),
            _ => {}
        }
    }

    if https_enable {
        if let (Some(h), Some(p)) = (https_host, https_port) {
            return normalize_proxy_url(&format!("http://{}:{}", h, p));
        }
    }
    if http_enable {
        if let (Some(h), Some(p)) = (http_host, http_port) {
            return normalize_proxy_url(&format!("http://{}:{}", h, p));
        }
    }
    if socks_enable {
        if let (Some(h), Some(p)) = (socks_host, socks_port) {
            return normalize_proxy_url(&format!("socks5://{}:{}", h, p));
        }
    }
    None
}

#[cfg(not(target_os = "macos"))]
fn detect_macos_system_proxy() -> Option<String> {
    None
}

pub fn resolve_proxy_url() -> Option<String> {
    for var in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
        if let Ok(val) = std::env::var(var) {
            if let Some(norm) = normalize_proxy_url(&val) {
                return Some(norm);
            }
        }
    }
    detect_windows_system_proxy().or_else(detect_macos_system_proxy)
}

pub fn build_http_client() -> reqwest::Client {
    let mut builder = reqwest::Client::builder()
        .user_agent("MYPCL-Launcher/1.0")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .pool_max_idle_per_host(16)
        .tcp_nodelay(true);

    if let Some(proxy_url) = resolve_proxy_url() {
        if let Ok(proxy) = reqwest::Proxy::all(&proxy_url) {
            builder = builder.proxy(proxy);
        }
    }

    builder.build().unwrap_or_else(|_| reqwest::Client::new())
}

pub fn build_download_client() -> reqwest::Client {
    let mut builder = reqwest::Client::builder()
        .user_agent("MYPCL-Launcher/1.0")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(180))
        .pool_max_idle_per_host(32)
        .tcp_nodelay(true);

    if let Some(proxy_url) = resolve_proxy_url() {
        if let Ok(proxy) = reqwest::Proxy::all(&proxy_url) {
            builder = builder.proxy(proxy);
        }
    }

    builder.build().unwrap_or_else(|_| reqwest::Client::new())
}

/// Fast-fail client tuned for thousands of small Minecraft asset files.
/// Short connect/read timeouts prevent a single slow mirror request from stalling downloads.
pub fn build_asset_client() -> reqwest::Client {
    let mut builder = reqwest::Client::builder()
        .user_agent("MYPCL-Launcher/1.0")
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(15))
        .pool_max_idle_per_host(64)
        .tcp_nodelay(true);

    if let Some(proxy_url) = resolve_proxy_url() {
        if let Ok(proxy) = reqwest::Proxy::all(&proxy_url) {
            builder = builder.proxy(proxy);
        }
    }

    builder.build().unwrap_or_else(|_| reqwest::Client::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_simple_and_keyed_proxy_strings() {
        assert_eq!(
            normalize_proxy_url("127.0.0.1:7897").as_deref(),
            Some("http://127.0.0.1:7897")
        );
        assert_eq!(
            normalize_proxy_url("http=127.0.0.1:7890;https=127.0.0.1:7897").as_deref(),
            Some("http://127.0.0.1:7897")
        );
        assert_eq!(
            normalize_proxy_url("http://127.0.0.1:8080").as_deref(),
            Some("http://127.0.0.1:8080")
        );
        assert_eq!(normalize_proxy_url("   "), None);
    }
}
