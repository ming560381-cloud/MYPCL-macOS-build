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

pub fn resolve_proxy_url() -> Option<String> {
    for var in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
        if let Ok(val) = std::env::var(var) {
            if let Some(norm) = normalize_proxy_url(&val) {
                return Some(norm);
            }
        }
    }
    detect_windows_system_proxy()
}

pub fn build_http_client() -> reqwest::Client {
    let mut builder = reqwest::Client::builder()
        .user_agent("MYPCL-Launcher/1.0")
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(30));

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
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(180));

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
