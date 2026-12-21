use crate::http::build_http_client;
use crate::models::{RealmServerInfo, RealmsQueryResult};
use regex::Regex;
use serde::Deserialize;
use std::sync::OnceLock;

const REALMS_BASE: &str = "https://pc.realms.minecraft.net";
pub const REALMS_FALLBACK_VERSION: &str = "1.21.4";

pub struct RealmsSession {
    pub access_token: String,
    pub uuid: String,
    pub username: String,
    pub version: String,
}

pub fn strip_mc_formatting_codes(raw: Option<&str>) -> String {
    let Some(s) = raw else {
        return String::new();
    };
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"§[0-9A-FK-ORa-fk-or]").unwrap());
    re.replace_all(s, "").trim().to_string()
}

pub fn build_realms_cookie_header(session: &RealmsSession) -> String {
    let clean_uuid = session.uuid.replace('-', "").trim().to_ascii_lowercase();
    let ver = {
        let t = session.version.trim();
        if t.is_empty() {
            REALMS_FALLBACK_VERSION
        } else {
            t
        }
    };
    format!(
        "sid=token:{}:{};user={};version={}",
        session.access_token.trim(),
        clean_uuid,
        session.username.trim(),
        ver
    )
}

#[derive(Debug, Deserialize)]
struct RealmsServerDto {
    id: i64,
    name: Option<String>,
    motd: Option<String>,
    owner: Option<String>,
    #[serde(rename = "ownerUUID")]
    owner_uuid: Option<String>,
    state: Option<String>,
    expired: Option<bool>,
    #[serde(rename = "daysLeft")]
    days_left: Option<i64>,
    players: Option<Vec<Option<String>>>,
    #[serde(rename = "maxPlayers")]
    max_players: Option<i64>,
    #[serde(rename = "worldType")]
    world_type: Option<String>,
    #[serde(rename = "minigameName")]
    minigame_name: Option<String>,
    #[serde(rename = "activeVersion")]
    active_version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RealmsWorldsDto {
    servers: Option<Vec<RealmsServerDto>>,
}

#[derive(Debug, Deserialize)]
struct RealmsErrorDto {
    #[serde(rename = "errorCode")]
    error_code: Option<i64>,
    #[serde(rename = "errorMsg")]
    error_msg: Option<String>,
}

pub async fn query_realms_worlds(session: &RealmsSession) -> RealmsQueryResult {
    if session.access_token.trim().is_empty() || session.uuid.trim().is_empty() {
        return RealmsQueryResult {
            status: "token_expired".to_string(),
            servers: Vec::new(),
            error_message: Some(
                "正版登录凭据为空，请先登录微软正版账号或导入 AccessToken。".to_string(),
            ),
            realms_error_code: None,
        };
    }

    let client = build_http_client();
    let res = match client
        .get(format!("{}/worlds", REALMS_BASE))
        .header("Accept", "application/json")
        .header("Cookie", build_realms_cookie_header(session))
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            return RealmsQueryResult {
                status: "network_error".to_string(),
                servers: Vec::new(),
                error_message: Some(format!("连接 Mojang Realms 服务失败：{}", e)),
                realms_error_code: None,
            };
        }
    };

    let code = res.status().as_u16();
    let body = res.text().await.unwrap_or_default();

    if code == 401 {
        return RealmsQueryResult {
            status: "token_expired".to_string(),
            servers: Vec::new(),
            error_message: Some(
                "正版登录凭据已过期或无效（HTTP 401），请重新登录或更新 Token。".to_string(),
            ),
            realms_error_code: None,
        };
    }

    if code == 403 {
        let err = serde_json::from_str::<RealmsErrorDto>(&body).ok();
        let msg = match err.as_ref().and_then(|e| e.error_msg.as_deref()) {
            Some(m) if !m.is_empty() => format!(
                "Realms 访问受限（{}）：{}",
                err.as_ref().and_then(|e| e.error_code).unwrap_or(403),
                m
            ),
            _ => "访问被拒绝（HTTP 403），请确认已在官方游戏内同意 Realms 条款并开启 Xbox 多人权限。"
                .to_string(),
        };
        return RealmsQueryResult {
            status: "forbidden".to_string(),
            servers: Vec::new(),
            error_message: Some(msg),
            realms_error_code: err.and_then(|e| e.error_code),
        };
    }

    if code >= 500 {
        return RealmsQueryResult {
            status: "service_unavailable".to_string(),
            servers: Vec::new(),
            error_message: Some(format!("Mojang Realms 服务暂时不可用（HTTP {}）。", code)),
            realms_error_code: None,
        };
    }

    if !(200..300).contains(&code) {
        let err = serde_json::from_str::<RealmsErrorDto>(&body).ok();
        let msg = err
            .as_ref()
            .and_then(|e| e.error_msg.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Realms 请求失败（HTTP {}）。", code));
        return RealmsQueryResult {
            status: "network_error".to_string(),
            servers: Vec::new(),
            error_message: Some(msg),
            realms_error_code: err.and_then(|e| e.error_code),
        };
    }

    match serde_json::from_str::<RealmsWorldsDto>(&body) {
        Ok(dto) => {
            let servers = dto
                .servers
                .unwrap_or_default()
                .into_iter()
                .map(|s| {
                    let upper_state = s
                        .state
                        .as_deref()
                        .unwrap_or("")
                        .trim()
                        .to_ascii_uppercase();
                    let state = match upper_state.as_str() {
                        "OPEN" | "CLOSED" | "UNINITIALIZED" => upper_state,
                        _ => "UNKNOWN".to_string(),
                    };
                    let expired = s.expired.unwrap_or(false);
                    let raw_name = s
                        .name
                        .as_deref()
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("Realm #{}", s.id));
                    let raw_motd = s.motd.unwrap_or_default();
                    let players = s
                        .players
                        .unwrap_or_default()
                        .into_iter()
                        .flatten()
                        .filter(|p| !p.trim().is_empty())
                        .collect();
                    let max_players = s.max_players.filter(|&m| m > 0).unwrap_or(10);
                    let can_join = state == "OPEN" && !expired;

                    RealmServerInfo {
                        id: s.id,
                        clean_name: strip_mc_formatting_codes(Some(&raw_name)),
                        name: raw_name,
                        clean_motd: strip_mc_formatting_codes(Some(&raw_motd)),
                        motd: raw_motd,
                        owner: s.owner.unwrap_or_default(),
                        owner_uuid: s.owner_uuid.unwrap_or_default(),
                        state,
                        expired,
                        days_left: s.days_left.unwrap_or(0),
                        online_players: players,
                        max_players,
                        world_type: s
                            .world_type
                            .as_deref()
                            .map(str::trim)
                            .filter(|v| !v.is_empty())
                            .unwrap_or("NORMAL")
                            .to_string(),
                        minigame_name: s
                            .minigame_name
                            .map(|v| v.trim().to_string())
                            .filter(|v| !v.is_empty()),
                        active_version: s
                            .active_version
                            .map(|v| v.trim().to_string())
                            .filter(|v| !v.is_empty()),
                        can_join,
                    }
                })
                .collect();

            RealmsQueryResult {
                status: "success".to_string(),
                servers,
                error_message: None,
                realms_error_code: None,
            }
        }
        Err(e) => RealmsQueryResult {
            status: "network_error".to_string(),
            servers: Vec::new(),
            error_message: Some(format!("解析 Realms 列表失败：{}", e)),
            realms_error_code: None,
        },
    }
}

fn version_tuple(raw: &str) -> (u32, u32, u32) {
    let parts: Vec<u32> = raw
        .split('.')
        .map(|p| p.parse::<u32>().unwrap_or(0))
        .collect();
    let s0 = parts.first().copied().unwrap_or(0);
    let s1 = parts.get(1).copied().unwrap_or(0);
    let s2 = parts.get(2).copied().unwrap_or(0);
    if s0 == 1 {
        (s1, 0, s2)
    } else {
        (s0, s1, s2)
    }
}

pub fn resolve_realms_target_version(
    realm_active_version: Option<&str>,
    manifest_latest_release: Option<&str>,
    installed_release_versions: &[String],
) -> String {
    if let Some(v) = realm_active_version.map(str::trim).filter(|s| !s.is_empty()) {
        return v.to_string();
    }
    if let Some(v) = manifest_latest_release.map(str::trim).filter(|s| !s.is_empty()) {
        return v.to_string();
    }
    let mut releases: Vec<String> = installed_release_versions
        .iter()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && !v.contains('-'))
        .collect();
    releases.sort_by(|a, b| version_tuple(b).cmp(&version_tuple(a)));
    releases
        .into_iter()
        .next()
        .unwrap_or_else(|| REALMS_FALLBACK_VERSION.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_mc_formatting_codes() {
        assert_eq!(
            strip_mc_formatting_codes(Some("§6§lMy Realm§r §aOpen")),
            "My Realm Open"
        );
    }

    #[test]
    fn builds_cookie_header_cleanly() {
        let s = RealmsSession {
            access_token: "abc".into(),
            uuid: "1234-5678-ABCD".into(),
            username: "Steve".into(),
            version: "1.21.4".into(),
        };
        assert_eq!(
            build_realms_cookie_header(&s),
            "sid=token:abc:12345678abcd;user=Steve;version=1.21.4"
        );
    }

    #[test]
    fn resolves_target_version_priority() {
        assert_eq!(
            resolve_realms_target_version(
                Some("1.21.1"),
                Some("1.21.4"),
                &["1.20.4".into()]
            ),
            "1.21.1"
        );
        assert_eq!(
            resolve_realms_target_version(None, None, &["1.20.4".into(), "1.21.3".into()]),
            "1.21.3"
        );
    }
}
