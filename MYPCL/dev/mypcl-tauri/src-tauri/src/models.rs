use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherAccount {
    pub id: String,
    #[serde(rename = "type")]
    pub account_type: String, // "microsoft" | "offline"
    pub username: String,
    pub uuid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_refresh_token: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_token: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGameDir {
    pub name: String,
    pub path: String,
}

fn default_memory_mode() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherConfig {
    pub game_dir: String,
    #[serde(default)]
    pub saved_game_dirs: Vec<SavedGameDir>,
    pub java_path: String,
    pub min_memory_mb: u64,
    pub max_memory_mb: u64,
    #[serde(default = "default_memory_mode")]
    pub memory_mode: String, // "auto" | "custom"
    #[serde(default)]
    pub memory_optimize: bool,
    pub window_width: u32,
    pub window_height: u32,
    pub fullscreen: bool,
    pub download_mirror: String, // "bmclapi" | "official"
    pub theme_mode: String,      // "light" | "dark" | "system"
    pub accent_preset: String,   // "ice-blue" | "cyan" | "emerald" | "indigo" | "coral" | "amber"
    pub glass_opacity: f64,
    pub selected_instance_id: String,
    pub selected_account_id: String,
    pub ms_client_id: String,
    pub preferred_realms_instance_id: String,
    pub easytier_relays: Vec<String>,
    pub jvm_args: String,
    pub close_behavior: String, // "hide" | "exit"
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherConfigPatch {
    pub game_dir: Option<String>,
    pub saved_game_dirs: Option<Vec<SavedGameDir>>,
    pub java_path: Option<String>,
    pub min_memory_mb: Option<u64>,
    pub max_memory_mb: Option<u64>,
    pub memory_mode: Option<String>,
    pub memory_optimize: Option<bool>,
    pub window_width: Option<u32>,
    pub window_height: Option<u32>,
    pub fullscreen: Option<bool>,
    pub download_mirror: Option<String>,
    pub theme_mode: Option<String>,
    pub accent_preset: Option<String>,
    pub glass_opacity: Option<f64>,
    pub selected_instance_id: Option<String>,
    pub selected_account_id: Option<String>,
    pub ms_client_id: Option<String>,
    pub preferred_realms_instance_id: Option<String>,
    pub easytier_relays: Option<Vec<String>>,
    pub jvm_args: Option<String>,
    pub close_behavior: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortablePaths {
    pub base_dir: String,
    pub minecraft_dir: String,
    pub data_dir: String,
    pub config_file: String,
    pub accounts_file: String,
    pub logs_dir: String,
    pub easytier_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalInstanceInfo {
    pub id: String,
    pub name: String,
    pub minecraft_version: String,
    pub loader_type: String, // "vanilla" | "fabric" | "neoforge" | "forge" | "optifine" | "quilt" | "unknown"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loader_version: Option<String>,
    pub version_dir: String,
    pub game_dir: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_played: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_time: Option<String>,
    pub is_valid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaInstallation {
    pub path: String,
    pub version: String,
    pub major: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteVersionItem {
    pub id: String,
    #[serde(rename = "type")]
    pub version_type: String,
    pub release_time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallTaskProgress {
    pub id: String,
    pub stage: String,
    pub progress: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthProjectHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub categories: Vec<String>,
    pub versions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_modified: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthProjectVersion {
    pub id: String,
    pub name: String,
    pub version_number: String,
    pub version_type: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub date_published: String,
    pub downloads: u64,
    pub file_name: String,
    pub file_url: String,
    pub file_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportModpackResult {
    pub instance_name: String,
    pub format: String, // "mrpack" | "curseforge" | "direct"
    pub downloaded_files: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<LocalInstanceInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceDownloadResult {
    pub saved_path: String,
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineSkinInfo {
    pub exists: bool,
    pub username: String,
    pub model: String, // "default" | "slim"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinSetupResult {
    pub instance_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub csl_file_name: Option<String>,
    pub synced_skin_path: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthSearchResult {
    pub hits: Vec<ModrinthProjectHit>,
    pub total_hits: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInstallResult {
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalModInfo {
    pub file_name: String,
    pub file_path: String,
    pub enabled: bool,
    pub size_bytes: u64,
    pub modified_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RealmServerInfo {
    pub id: i64,
    pub name: String,
    pub clean_name: String,
    pub motd: String,
    pub clean_motd: String,
    pub owner: String,
    pub owner_uuid: String,
    pub state: String, // "OPEN" | "CLOSED" | "UNINITIALIZED" | "UNKNOWN"
    pub expired: bool,
    pub days_left: i64,
    pub online_players: Vec<String>,
    pub max_players: i64,
    pub world_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minigame_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_version: Option<String>,
    pub can_join: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RealmsQueryResult {
    pub status: String, // "success" | "token_expired" | "forbidden" | "service_unavailable" | "network_error"
    pub servers: Vec<RealmServerInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub realms_error_code: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomTicketPayload {
    pub v: u8,
    pub n: String,
    pub s: String,
    pub p: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiplayerPeer {
    pub ipv4: String,
    pub hostname: String,
    pub cost: String,
    pub latency_ms: Option<f64>,
    pub tunnel_proto: String,
    pub is_self: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiplayerStatus {
    pub running: bool,
    pub mode: String, // "idle" | "host" | "guest"
    pub binary_installed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lan_port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_forward_port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_join_address: Option<String>,
    pub peers: Vec<MultiplayerPeer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    pub logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodePrompt {
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
    pub expires_in: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLogEntry {
    pub time: String,
    pub stream: String, // "stdout" | "stderr" | "system"
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBootstrapState {
    pub paths: PortablePaths,
    pub config: LauncherConfig,
    pub accounts: Vec<LauncherAccount>,
    pub platform: String, // "win32" | "darwin" | "linux"
    pub arch: String,
    pub app_version: String,
    pub total_memory_mb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub instance_id: String,
    pub realm_id: Option<String>,
    pub server_address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_java_major: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallVersionRequest {
    pub mc_version: String,
    pub loader_type: String, // "vanilla" | "fabric" | "neoforge" | "forge"
    pub loader_version: Option<String>,
    pub custom_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchModrinthRequest {
    pub query: String,
    pub mc_version: Option<String>,
    pub loader: Option<String>,
    pub project_type: Option<String>,
    pub category: Option<String>,
    pub offset: Option<u32>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListProjectVersionsRequest {
    pub project_id: String,
    pub mc_version: Option<String>,
    pub loader: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadResourceRequest {
    pub project_type: String,
    pub file_url: String,
    pub file_name: String,
    pub instance_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallModrinthRequest {
    pub project_id: String,
    pub instance_id: String,
    pub mc_version: String,
    pub loader: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostRoomRequest {
    pub lan_port: u16,
    pub relay_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceMeta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub favorite: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isolation: Option<String>, // "follow" | "on" | "off"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_info: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub java_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_mode: Option<String>, // "global" | "auto" | "custom"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_memory_mb: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_optimize: Option<String>, // "follow" | "on" | "off"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMemoryInfo {
    pub total_mb: u64,
    pub used_mb: u64,
    pub available_mb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinRoomRequest {
    pub room_code: String,
    pub local_port: Option<u16>,
}
