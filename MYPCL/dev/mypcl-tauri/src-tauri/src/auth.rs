use crate::config::ConfigStore;
use crate::http::build_http_client;
use crate::models::{DeviceCodePrompt, LauncherAccount, LauncherConfigPatch, PortablePaths};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

const MS_AUTH_BASE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const MS_SCOPES: &str = "XboxLive.signin offline_access";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAccount {
    pub id: String,
    #[serde(rename = "type")]
    pub account_type: String,
    pub username: String,
    pub uuid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_token_plain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token_plain: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ActiveAuthTokens {
    pub access_token: String,
    pub uuid: String,
    pub username: String,
    pub user_type: String, // "mojang" | "legacy"
}

pub fn offline_uuid(username: &str) -> String {
    let input = format!("OfflinePlayer:{}", username);
    let mut bytes = md5::compute(input.as_bytes()).0;
    bytes[6] = (bytes[6] & 0x0f) | 0x30; // version 3
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // RFC 4122 variant
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn normalize_token(raw: &str) -> String {
    let mut s = raw.trim().trim_matches(|c| c == '\'' || c == '"').trim();
    if s.len() > 7 && s[..7].eq_ignore_ascii_case("bearer ") {
        s = s[7..].trim();
    }
    s.to_string()
}

fn resolve_jwt_expiry(token: &str) -> String {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() == 3 {
        if let Ok(decoded) = URL_SAFE_NO_PAD.decode(parts[1].trim_end_matches('=')) {
            if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&decoded) {
                if let Some(exp) = val.get("exp").and_then(|v| v.as_i64()) {
                    if let Some(dt) = DateTime::from_timestamp(exp, 0) {
                        return dt.to_rfc3339();
                    }
                }
            }
        }
    }
    (Utc::now() + Duration::hours(12)).to_rfc3339()
}

fn to_public(acc: &StoredAccount) -> LauncherAccount {
    LauncherAccount {
        id: acc.id.clone(),
        account_type: acc.account_type.clone(),
        username: acc.username.clone(),
        uuid: acc.uuid.clone(),
        expires_at: acc.expires_at.clone(),
        has_refresh_token: Some(
            acc.refresh_token_plain
                .as_deref()
                .map(|s| !s.is_empty())
                .unwrap_or(false),
        ),
        has_token: Some(
            acc.access_token_plain
                .as_deref()
                .map(|s| !s.is_empty())
                .unwrap_or(false),
        ),
    }
}

pub struct AuthStore {
    paths: PortablePaths,
    config_store: Arc<ConfigStore>,
    accounts: Mutex<Vec<StoredAccount>>,
    cancel_flag: Arc<AtomicBool>,
}

impl AuthStore {
    pub fn new(paths: PortablePaths, config_store: Arc<ConfigStore>) -> Self {
        let loaded = Self::load(&paths);
        Self {
            paths,
            config_store,
            accounts: Mutex::new(loaded),
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    fn load(paths: &PortablePaths) -> Vec<StoredAccount> {
        let content = match fs::read_to_string(&paths.accounts_file) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let clean = content.strip_prefix('\u{feff}').unwrap_or(&content);
        serde_json::from_str::<Vec<StoredAccount>>(clean).unwrap_or_default()
    }

    fn save(&self, list: &[StoredAccount]) {
        let _ = fs::create_dir_all(&self.paths.data_dir);
        if let Ok(json) = serde_json::to_string_pretty(list) {
            let _ = fs::write(&self.paths.accounts_file, json.as_bytes());
        }
    }

    pub fn list(&self) -> Vec<LauncherAccount> {
        self.accounts.lock().unwrap().iter().map(to_public).collect()
    }

    pub fn add_offline(&self, username: &str) -> Result<LauncherAccount, String> {
        let clean = username.trim();
        if clean.is_empty() {
            return Err("请输入玩家名。".to_string());
        }
        let mut rnd = [0u8; 4];
        rand::thread_rng().fill_bytes(&mut rnd);
        let id = format!(
            "offline-{:02x}{:02x}{:02x}{:02x}",
            rnd[0], rnd[1], rnd[2], rnd[3]
        );
        let stored = StoredAccount {
            id: id.clone(),
            account_type: "offline".to_string(),
            username: clean.to_string(),
            uuid: offline_uuid(clean),
            expires_at: None,
            access_token_plain: None,
            refresh_token_plain: None,
        };
        let public = to_public(&stored);
        {
            let mut list = self.accounts.lock().unwrap();
            list.push(stored);
            self.save(&list);
        }
        self.config_store.update(LauncherConfigPatch {
            selected_account_id: Some(id),
            ..Default::default()
        });
        Ok(public)
    }

    pub fn remove(&self, account_id: &str) -> Vec<LauncherAccount> {
        let (public, first_id) = {
            let mut list = self.accounts.lock().unwrap();
            list.retain(|a| a.id != account_id);
            self.save(&list);
            (
                list.iter().map(to_public).collect::<Vec<_>>(),
                list.first().map(|a| a.id.clone()).unwrap_or_default(),
            )
        };
        if self.config_store.get().selected_account_id == account_id {
            self.config_store.update(LauncherConfigPatch {
                selected_account_id: Some(first_id),
                ..Default::default()
            });
        }
        public
    }

    pub fn get_active(&self) -> Option<StoredAccount> {
        let sel = self.config_store.get().selected_account_id;
        let list = self.accounts.lock().unwrap();
        list.iter()
            .find(|a| a.id == sel)
            .or_else(|| list.first())
            .cloned()
    }

    pub fn get_active_microsoft(&self) -> Option<StoredAccount> {
        let sel = self.config_store.get().selected_account_id;
        let list = self.accounts.lock().unwrap();
        if let Some(cur) = list.iter().find(|a| a.id == sel) {
            if cur.account_type == "microsoft" {
                return Some(cur.clone());
            }
        }
        list.iter()
            .find(|a| a.account_type == "microsoft")
            .cloned()
    }

    pub fn get_tokens_for_account(&self, acc: &StoredAccount) -> ActiveAuthTokens {
        if acc.account_type == "offline" {
            let id = offline_uuid(&acc.username);
            return ActiveAuthTokens {
                access_token: id.clone(),
                uuid: id,
                username: acc.username.clone(),
                user_type: "legacy".to_string(),
            };
        }
        ActiveAuthTokens {
            access_token: acc.access_token_plain.clone().unwrap_or_default(),
            uuid: acc.uuid.clone(),
            username: acc.username.clone(),
            user_type: "mojang".to_string(),
        }
    }

    fn upsert_microsoft(
        &self,
        username: String,
        uuid: String,
        access_token: String,
        refresh_token: Option<String>,
        expires_at: String,
    ) -> LauncherAccount {
        let (public, selected_id) = {
            let mut list = self.accounts.lock().unwrap();
            if let Some(existing) = list
                .iter_mut()
                .find(|a| a.account_type == "microsoft" && a.uuid == uuid)
            {
                existing.username = username;
                existing.expires_at = Some(expires_at);
                existing.access_token_plain = Some(access_token);
                if let Some(rt) = refresh_token.filter(|s| !s.is_empty()) {
                    existing.refresh_token_plain = Some(rt);
                }
                let id = existing.id.clone();
                let pub_acc = to_public(existing);
                self.save(&list);
                (pub_acc, id)
            } else {
                let id = format!("ms-{}", &uuid[..uuid.len().min(12)]);
                let stored = StoredAccount {
                    id: id.clone(),
                    account_type: "microsoft".to_string(),
                    username,
                    uuid,
                    expires_at: Some(expires_at),
                    access_token_plain: Some(access_token),
                    refresh_token_plain: refresh_token.filter(|s| !s.is_empty()),
                };
                let pub_acc = to_public(&stored);
                list.push(stored);
                self.save(&list);
                (pub_acc, id)
            }
        };
        self.config_store.update(LauncherConfigPatch {
            selected_account_id: Some(selected_id),
            ..Default::default()
        });
        public
    }

    pub async fn import_access_token(&self, raw_token: &str) -> Result<LauncherAccount, String> {
        let token = normalize_token(raw_token);
        if token.is_empty() {
            return Err("请粘贴有效的正版 Minecraft AccessToken。".to_string());
        }

        let client = build_http_client();
        let res = client
            .get("https://api.minecraftservices.com/minecraft/profile")
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| format!("请求 Mojang 档案接口失败：{}", e))?;

        if res.status().as_u16() == 401 {
            return Err("该 AccessToken 无效或已过期（HTTP 401）。".to_string());
        }
        if !res.status().is_success() {
            return Err(format!("验证正版档案失败（HTTP {}）。", res.status().as_u16()));
        }

        let profile: serde_json::Value = res
            .json()
            .await
            .map_err(|e| format!("解析玩家档案失败：{}", e))?;
        let id = profile
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "未能从 Mojang 接口获取玩家 UUID。".to_string())?;
        let name = profile
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "未能从 Mojang 接口获取玩家角色名。".to_string())?;

        let uuid = id.replace('-', "").to_ascii_lowercase();
        let expires_at = resolve_jwt_expiry(&token);
        if let Ok(dt) = DateTime::parse_from_rfc3339(&expires_at) {
            if dt.with_timezone(&Utc) <= Utc::now() + Duration::seconds(60) {
                return Err("该 AccessToken 已过期，请重新获取最新令牌。".to_string());
            }
        }

        Ok(self.upsert_microsoft(name.to_string(), uuid, token, None, expires_at))
    }

    pub fn cancel_microsoft_login(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    pub fn detect_running_game_access_token() -> Result<String, String> {
        let mut sys = sysinfo::System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

        for proc_info in sys.processes().values() {
            let name = proc_info.name().to_string_lossy().to_ascii_lowercase();
            if name != "javaw.exe" && name != "java.exe" && name != "javaw" && name != "java" {
                continue;
            }
            let args: Vec<String> = proc_info
                .cmd()
                .iter()
                .map(|a| a.to_string_lossy().to_string())
                .collect();
            for i in 0..args.len().saturating_sub(1) {
                if args[i] == "--accessToken" {
                    let candidate = normalize_token(&args[i + 1]);
                    // Ignore offline/placeholder tokens (offline tokens are short or 32-char hex UUIDs)
                    let is_hex_32 =
                        candidate.len() == 32 && candidate.chars().all(|c| c.is_ascii_hexdigit());
                    if candidate.len() >= 40 && !is_hex_32 && candidate != "0" {
                        return Ok(candidate);
                    }
                }
            }
        }
        Err(
            "未检测到正在运行的正版 Minecraft Java 进程。请先用官方启动器启动游戏至标题画面，再点击读取。"
                .to_string(),
        )
    }

    pub async fn import_from_running_game(&self) -> Result<LauncherAccount, String> {
        let token = tokio::task::spawn_blocking(Self::detect_running_game_access_token)
            .await
            .map_err(|e| format!("检测运行进程失败：{}", e))??;
        self.import_access_token(&token).await
    }

    pub async fn start_microsoft_device_login(
        &self,
        app: &AppHandle,
    ) -> Result<LauncherAccount, String> {
        let client_id = self.config_store.get().ms_client_id.trim().to_string();
        if client_id.is_empty() {
            return Err(
                "请先在设置或 Realms 凭据栏填写你在 Azure 注册并获批的微软 OAuth Client ID，或直接导入本人 AccessToken。"
                    .to_string(),
            );
        }

        self.cancel_flag.store(false, Ordering::SeqCst);
        let client = build_http_client();

        let dc_res = client
            .post(format!("{}/devicecode", MS_AUTH_BASE))
            .form(&[("client_id", client_id.as_str()), ("scope", MS_SCOPES)])
            .send()
            .await
            .map_err(|e| format!("请求微软设备码失败：{}", e))?;

        if !dc_res.status().is_success() {
            return Err(format!(
                "请求微软设备码失败（HTTP {}）：请检查 Client ID 是否有效。",
                dc_res.status().as_u16()
            ));
        }

        let dc: serde_json::Value = dc_res
            .json()
            .await
            .map_err(|e| format!("解析设备码响应失败：{}", e))?;
        let device_code = dc["device_code"].as_str().unwrap_or("").to_string();
        let user_code = dc["user_code"].as_str().unwrap_or("").to_string();
        let verification_uri = dc["verification_uri"].as_str().unwrap_or("").to_string();
        let expires_in = dc["expires_in"].as_u64().unwrap_or(900);
        let interval = dc["interval"].as_u64().unwrap_or(5).max(3);
        let message = dc["message"].as_str().unwrap_or("").to_string();

        let _ = app.emit(
            "auth:deviceCode",
            DeviceCodePrompt {
                user_code,
                verification_uri,
                message,
                expires_in,
            },
        );

        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(expires_in);
        let mut ms_access_token = String::new();
        let mut ms_refresh_token = String::new();

        while tokio::time::Instant::now() < deadline {
            tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
            if self.cancel_flag.load(Ordering::SeqCst) {
                return Err("已取消登录。".to_string());
            }

            let tok_res = client
                .post(format!("{}/token", MS_AUTH_BASE))
                .form(&[
                    ("client_id", client_id.as_str()),
                    (
                        "grant_type",
                        "urn:ietf:params:oauth:grant-type:device_code",
                    ),
                    ("device_code", device_code.as_str()),
                ])
                .send()
                .await
                .map_err(|e| format!("轮询微软令牌失败：{}", e))?;

            let tok: serde_json::Value = tok_res
                .json()
                .await
                .map_err(|e| format!("解析微软令牌失败：{}", e))?;
            if let Some(at) = tok.get("access_token").and_then(|v| v.as_str()) {
                ms_access_token = at.to_string();
                ms_refresh_token = tok
                    .get("refresh_token")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                break;
            }
            let err = tok.get("error").and_then(|v| v.as_str()).unwrap_or("");
            if err == "authorization_pending" || err == "slow_down" {
                continue;
            }
            let desc = tok
                .get("error_description")
                .and_then(|v| v.as_str())
                .unwrap_or(err);
            return Err(if desc.is_empty() {
                "微软授权失败。".to_string()
            } else {
                desc.to_string()
            });
        }

        if ms_access_token.is_empty() {
            return Err("设备码已过期，请重试。".to_string());
        }

        self.exchange_ms_token_to_minecraft(&ms_access_token, &ms_refresh_token)
            .await
    }

    pub async fn try_refresh_microsoft(&self, account: &StoredAccount) -> Option<StoredAccount> {
        let client_id = self.config_store.get().ms_client_id.trim().to_string();
        let refresh_token = account.refresh_token_plain.as_deref()?.trim().to_string();
        if client_id.is_empty() || refresh_token.is_empty() {
            return None;
        }
        let client = build_http_client();
        let tok_res = client
            .post(format!("{}/token", MS_AUTH_BASE))
            .form(&[
                ("client_id", client_id.as_str()),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token.as_str()),
                ("scope", MS_SCOPES),
            ])
            .send()
            .await
            .ok()?;
        if !tok_res.status().is_success() {
            return None;
        }
        let tok: serde_json::Value = tok_res.json().await.ok()?;
        let at = tok.get("access_token").and_then(|v| v.as_str())?;
        let rt = tok
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .unwrap_or(&refresh_token);
        self.exchange_ms_token_to_minecraft(at, rt).await.ok()?;
        self.accounts
            .lock()
            .unwrap()
            .iter()
            .find(|a| a.uuid == account.uuid)
            .cloned()
    }

    async fn exchange_ms_token_to_minecraft(
        &self,
        ms_access_token: &str,
        ms_refresh_token: &str,
    ) -> Result<LauncherAccount, String> {
        let client = build_http_client();

        let xbl_res = client
            .post("https://user.auth.xboxlive.com/user/authenticate")
            .header("Accept", "application/json")
            .json(&serde_json::json!({
                "Properties": {
                    "AuthMethod": "RPS",
                    "SiteName": "user.auth.xboxlive.com",
                    "RpsTicket": format!("d={}", ms_access_token),
                },
                "RelyingParty": "http://auth.xboxlive.com",
                "TokenType": "JWT",
            }))
            .send()
            .await
            .map_err(|e| format!("Xbox Live 认证失败：{}", e))?;
        if !xbl_res.status().is_success() {
            return Err(format!(
                "Xbox Live 认证失败（HTTP {}）。",
                xbl_res.status().as_u16()
            ));
        }
        let xbl: serde_json::Value = xbl_res
            .json()
            .await
            .map_err(|e| format!("解析 Xbox Live 响应失败：{}", e))?;
        let xbl_token = xbl["Token"].as_str().unwrap_or("");
        let uhs = xbl["DisplayClaims"]["xui"][0]["uhs"].as_str().unwrap_or("");

        let xsts_res = client
            .post("https://xsts.auth.xboxlive.com/xsts/authorize")
            .header("Accept", "application/json")
            .json(&serde_json::json!({
                "Properties": {
                    "SandboxId": "RETAIL",
                    "UserTokens": [xbl_token],
                },
                "RelyingParty": "rp://api.minecraftservices.com/",
                "TokenType": "JWT",
            }))
            .send()
            .await
            .map_err(|e| format!("XSTS 授权失败：{}", e))?;
        if !xsts_res.status().is_success() {
            return Err(format!(
                "XSTS 授权失败（HTTP {}）。",
                xsts_res.status().as_u16()
            ));
        }
        let xsts: serde_json::Value = xsts_res
            .json()
            .await
            .map_err(|e| format!("解析 XSTS 响应失败：{}", e))?;
        let xsts_token = xsts["Token"].as_str().unwrap_or("");

        let mc_res = client
            .post("https://api.minecraftservices.com/authentication/login_with_xbox")
            .header("Accept", "application/json")
            .json(&serde_json::json!({
                "identityToken": format!("XBL3.0 x={};{}", uhs, xsts_token)
            }))
            .send()
            .await
            .map_err(|e| format!("兑换 Minecraft 令牌失败：{}", e))?;
        if !mc_res.status().is_success() {
            return Err(format!(
                "兑换 Minecraft 令牌失败（HTTP {}），请确认你的 Client ID 已通过 Mojang 白名单审批。",
                mc_res.status().as_u16()
            ));
        }
        let mc: serde_json::Value = mc_res
            .json()
            .await
            .map_err(|e| format!("解析 Minecraft 令牌失败：{}", e))?;
        let mc_access = mc["access_token"].as_str().unwrap_or("").to_string();
        let mc_expires = mc["expires_in"].as_i64().unwrap_or(86400);

        let profile_res = client
            .get("https://api.minecraftservices.com/minecraft/profile")
            .bearer_auth(&mc_access)
            .send()
            .await
            .map_err(|e| format!("获取游戏角色失败：{}", e))?;
        if !profile_res.status().is_success() {
            return Err("该微软账号未创建 Minecraft Java 角色或未拥有游戏许可。".to_string());
        }
        let profile: serde_json::Value = profile_res
            .json()
            .await
            .map_err(|e| format!("解析游戏角色失败：{}", e))?;
        let id = profile["id"]
            .as_str()
            .unwrap_or("")
            .replace('-', "")
            .to_ascii_lowercase();
        let name = profile["name"].as_str().unwrap_or("").to_string();
        let expires_at = (Utc::now() + Duration::seconds(mc_expires)).to_rfc3339();

        Ok(self.upsert_microsoft(
            name,
            id,
            mc_access,
            Some(ms_refresh_token.to_string()),
            expires_at,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_uuid_is_valid_v3_hex() {
        let u1 = offline_uuid("Steve");
        let u2 = offline_uuid("Steve");
        let u3 = offline_uuid("Alex");
        assert_eq!(u1.len(), 32);
        assert_eq!(u1, u2);
        assert_ne!(u1, u3);
        assert_eq!(&u1[12..13], "3"); // UUID version 3 nibble
    }

    #[test]
    fn normalizes_bearer_and_quotes() {
        assert_eq!(normalize_token("  \"Bearer abc.def.ghi\"  "), "abc.def.ghi");
        assert_eq!(normalize_token("'token123'"), "token123");
    }
}
