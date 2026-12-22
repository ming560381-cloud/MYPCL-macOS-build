pub mod auth;
pub mod config;
pub mod http;
pub mod minecraft;
pub mod models;
pub mod mods;
pub mod multiplayer;
pub mod paths;
pub mod portable_updater;
pub mod realms;

use auth::AuthStore;
use config::{total_system_memory_mb, ConfigStore};
use minecraft::MinecraftService;
use models::{
    AppBootstrapState, DownloadResourceRequest, HostRoomRequest, ImportModpackResult,
    InstallModrinthRequest, InstallVersionRequest, InstanceMeta, JavaInstallation, JoinRoomRequest,
    LaunchRequest, LaunchResult, LauncherAccount, LauncherConfig, LauncherConfigPatch,
    ListProjectVersionsRequest, LocalInstanceInfo, LocalModInfo, ModInstallResult,
    ModrinthProjectVersion, ModrinthSearchResult, MultiplayerStatus, OfflineSkinInfo,
    PortablePaths, RealmsQueryResult, RemoteVersionItem, ResourceDownloadResult,
    SearchModrinthRequest, SkinSetupResult, SystemMemoryInfo,
};
use mods::ModsService;
use multiplayer::MultiplayerService;
use realms::{query_realms_worlds, resolve_realms_target_version, RealmsSession};
use std::sync::Arc;
use tauri::{AppHandle, Manager, RunEvent, State};

pub struct AppState {
    pub paths: PortablePaths,
    pub config_store: Arc<ConfigStore>,
    pub auth_store: Arc<AuthStore>,
    pub mc_service: Arc<MinecraftService>,
    pub mods_service: Arc<ModsService>,
    pub mp_service: Arc<MultiplayerService>,
}

fn node_platform() -> String {
    if cfg!(target_os = "windows") {
        "win32".to_string()
    } else if cfg!(target_os = "macos") {
        "darwin".to_string()
    } else {
        "linux".to_string()
    }
}

fn node_arch() -> String {
    if cfg!(target_arch = "aarch64") {
        "arm64".to_string()
    } else if cfg!(target_arch = "x86") {
        "ia32".to_string()
    } else {
        "x64".to_string()
    }
}

#[tauri::command]
fn ach_get_state(state: State<'_, AppState>) -> serde_json::Value {
    let ach_path = std::path::Path::new(&state.paths.data_dir).join("achievements.json");
    let mut data: serde_json::Value = std::fs::read_to_string(&ach_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));

    // Live disk stats for mod/instance & skin library achievements
    let instances = state.mc_service.list_instances();
    let instance_count = instances.iter().filter(|i| i.is_valid).count();
    let mod_instance_count = instances
        .iter()
        .filter(|i| i.is_valid && i.loader_type != "vanilla" && i.loader_type != "unknown")
        .count();
    let mut total_mods = 0usize;
    for inst in &instances {
        let mods_dir = std::path::Path::new(&inst.version_dir).join("mods");
        if let Ok(entries) = std::fs::read_dir(mods_dir) {
            for e in entries.flatten() {
                let p = e.path();
                let name = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if p.is_file() && (name.ends_with(".jar") || name.ends_with(".jar.disabled")) {
                    total_mods += 1;
                }
            }
        }
    }
    let skin_count = state.mods_service.list_skin_library("").len();

    if let Some(obj) = data.as_object_mut() {
        obj.insert(
            "_live".to_string(),
            serde_json::json!({
                "instanceCount": instance_count,
                "modInstanceCount": mod_instance_count,
                "modCount": total_mods,
                "skinCount": skin_count,
            }),
        );
    }
    data
}

#[tauri::command]
fn ach_save_state(state: State<'_, AppState>, mut payload: serde_json::Value) -> Result<(), String> {
    if let Some(obj) = payload.as_object_mut() {
        obj.remove("_live");
    }
    let ach_path = std::path::Path::new(&state.paths.data_dir).join("achievements.json");
    if let Some(parent) = ach_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    std::fs::write(&ach_path, text).map_err(|e| e.to_string())
}

#[tauri::command]
fn app_get_bootstrap(state: State<'_, AppState>) -> AppBootstrapState {
    AppBootstrapState {
        paths: state.paths.clone(),
        config: state.config_store.get(),
        accounts: state.auth_store.list(),
        platform: node_platform(),
        arch: node_arch(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        total_memory_mb: total_system_memory_mb(),
    }
}

#[tauri::command]
fn app_update_config(state: State<'_, AppState>, patch: LauncherConfigPatch) -> LauncherConfig {
    state.config_store.update(patch)
}

#[tauri::command]
async fn app_check_portable_update(
    app: AppHandle,
) -> Result<portable_updater::PortableUpdateCheckResult, String> {
    portable_updater::check_portable_update(&app).await
}

#[tauri::command]
async fn app_install_portable_update(
    state: State<'_, AppState>,
    app: AppHandle,
    url: String,
    signature: String,
) -> Result<(), String> {
    portable_updater::install_portable_update(&app, &state.paths.data_dir, &url, &signature).await
}

#[tauri::command]
fn app_open_path(target_path: String) -> Result<(), String> {
    let trimmed = target_path.trim();
    if trimmed.is_empty() {
        return Err("路径为空。".to_string());
    }
    let path = std::path::Path::new(trimmed);
    if !path.exists() {
        return Err(format!("目录或文件不存在：{}", trimmed));
    }
    #[cfg(target_os = "windows")]
    {
        let win_path = trimmed.replace('/', "\\");
        std::process::Command::new("explorer")
            .arg(&win_path)
            .spawn()
            .map_err(|e| format!("打开文件夹失败：{}", e))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("打开文件夹失败：{}", e))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("打开文件夹失败：{}", e))?;
    }
    Ok(())
}

#[tauri::command]
fn auth_list_accounts(state: State<'_, AppState>) -> Vec<LauncherAccount> {
    state.auth_store.list()
}

#[tauri::command]
fn auth_add_offline(state: State<'_, AppState>, username: String) -> Result<LauncherAccount, String> {
    state.auth_store.add_offline(&username)
}

#[tauri::command]
fn auth_remove_account(state: State<'_, AppState>, account_id: String) -> Vec<LauncherAccount> {
    state.auth_store.remove(&account_id)
}

#[tauri::command]
fn auth_select_account(state: State<'_, AppState>, account_id: String) -> LauncherConfig {
    state.config_store.update(LauncherConfigPatch {
        selected_account_id: Some(account_id),
        ..Default::default()
    })
}

#[tauri::command]
async fn auth_import_access_token(
    state: State<'_, AppState>,
    raw_token: String,
) -> Result<LauncherAccount, String> {
    state.auth_store.import_access_token(&raw_token).await
}

#[tauri::command]
async fn auth_import_from_running_game(
    state: State<'_, AppState>,
) -> Result<LauncherAccount, String> {
    state.auth_store.import_from_running_game().await
}

#[tauri::command]
async fn auth_start_microsoft_device_login(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LauncherAccount, String> {
    state.auth_store.start_microsoft_device_login(&app).await
}

#[tauri::command]
fn auth_cancel_microsoft_login(state: State<'_, AppState>) {
    state.auth_store.cancel_microsoft_login();
}

#[tauri::command]
fn mc_list_instances(state: State<'_, AppState>) -> Vec<LocalInstanceInfo> {
    state.mc_service.list_instances()
}

#[tauri::command]
async fn mc_detect_java(state: State<'_, AppState>) -> Result<Vec<JavaInstallation>, String> {
    let svc = state.mc_service.clone();
    Ok(tokio::task::spawn_blocking(move || svc.detect_java())
        .await
        .unwrap_or_default())
}

#[tauri::command]
async fn mc_download_java(
    app: AppHandle,
    state: State<'_, AppState>,
    major: u32,
) -> Result<JavaInstallation, String> {
    state.mc_service.download_java(&app, major).await
}

#[tauri::command]
async fn mc_list_remote_versions(
    state: State<'_, AppState>,
    include_snapshots: Option<bool>,
) -> Result<Vec<RemoteVersionItem>, String> {
    state
        .mc_service
        .list_remote_versions(include_snapshots.unwrap_or(false))
        .await
}

#[tauri::command]
async fn mc_list_fabric_loaders(
    state: State<'_, AppState>,
    mc_version: String,
) -> Result<Vec<String>, String> {
    Ok(state.mc_service.list_fabric_loaders(&mc_version).await)
}

#[tauri::command]
async fn mc_list_neoforge_loaders(
    state: State<'_, AppState>,
    mc_version: String,
) -> Result<Vec<String>, String> {
    Ok(state.mc_service.list_neoforge_loaders(&mc_version).await)
}

#[tauri::command]
async fn mc_list_forge_loaders(
    state: State<'_, AppState>,
    mc_version: String,
) -> Result<Vec<String>, String> {
    Ok(state.mc_service.list_forge_loaders(&mc_version).await)
}

#[tauri::command]
async fn mc_install_version(
    app: AppHandle,
    state: State<'_, AppState>,
    opts: InstallVersionRequest,
) -> Result<LocalInstanceInfo, String> {
    state.mc_service.install_version(&app, opts).await
}

#[tauri::command]
async fn mc_import_modpack(
    app: AppHandle,
    state: State<'_, AppState>,
    archive_path: String,
    custom_name: Option<String>,
) -> Result<ImportModpackResult, String> {
    state
        .mc_service
        .import_modpack(&app, &archive_path, custom_name)
        .await
}

#[tauri::command]
fn mc_launch(app: AppHandle, state: State<'_, AppState>, req: LaunchRequest) -> LaunchResult {
    state.mc_service.launch(&app, req)
}

#[tauri::command]
fn mc_is_running(state: State<'_, AppState>) -> bool {
    state.mc_service.is_running()
}

#[tauri::command]
fn mc_get_instance_meta(state: State<'_, AppState>, instance_id: String) -> InstanceMeta {
    state.mc_service.get_instance_meta(&instance_id)
}

#[tauri::command]
fn mc_save_instance_meta(
    state: State<'_, AppState>,
    instance_id: String,
    meta: InstanceMeta,
) -> Result<InstanceMeta, String> {
    state.mc_service.save_instance_meta(&instance_id, meta)
}

#[tauri::command]
fn mc_rename_instance(
    state: State<'_, AppState>,
    instance_id: String,
    new_name: String,
) -> Result<LocalInstanceInfo, String> {
    state.mc_service.rename_instance(&instance_id, &new_name)
}

#[tauri::command]
fn mc_delete_instance(state: State<'_, AppState>, instance_id: String) -> Result<(), String> {
    state.mc_service.delete_instance(&instance_id)
}

#[tauri::command]
fn mc_get_official_game_dir() -> Option<String> {
    MinecraftService::detect_official_game_dir()
}

#[tauri::command]
fn mc_get_memory_info() -> SystemMemoryInfo {
    MinecraftService::get_memory_info()
}

#[tauri::command]
fn mc_ensure_instance_subdir(
    state: State<'_, AppState>,
    instance_id: String,
    subdir: String,
) -> Result<String, String> {
    state.mc_service.ensure_instance_subdir(&instance_id, &subdir)
}

#[tauri::command]
async fn mods_search_modrinth(
    state: State<'_, AppState>,
    opts: SearchModrinthRequest,
) -> Result<ModrinthSearchResult, String> {
    state.mods_service.search_modrinth(opts).await
}

#[tauri::command]
async fn mods_list_project_versions(
    state: State<'_, AppState>,
    opts: ListProjectVersionsRequest,
) -> Result<Vec<ModrinthProjectVersion>, String> {
    state.mods_service.list_project_versions(opts).await
}

#[tauri::command]
async fn mods_download_resource_file(
    state: State<'_, AppState>,
    opts: DownloadResourceRequest,
) -> Result<ResourceDownloadResult, String> {
    state.mods_service.download_resource_file(opts).await
}

#[tauri::command]
async fn mods_install_modrinth_mod(
    state: State<'_, AppState>,
    opts: InstallModrinthRequest,
) -> Result<ModInstallResult, String> {
    state.mods_service.install_modrinth_mod(opts).await
}

#[tauri::command]
fn mods_list_local(state: State<'_, AppState>, instance_id: String) -> Vec<LocalModInfo> {
    state.mods_service.list_local_mods(&instance_id)
}

#[tauri::command]
fn mods_toggle_local(
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
) -> Vec<LocalModInfo> {
    state.mods_service.toggle_local_mod(&instance_id, &file_name)
}

#[tauri::command]
fn mods_delete_local(
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
) -> Vec<LocalModInfo> {
    state.mods_service.delete_local_mod(&instance_id, &file_name)
}

#[tauri::command]
fn skin_get_offline(state: State<'_, AppState>, username: String) -> OfflineSkinInfo {
    state.mods_service.get_offline_skin(&username)
}

#[tauri::command]
fn skin_set_offline(
    state: State<'_, AppState>,
    username: String,
    source_path: String,
    model: String,
) -> Result<OfflineSkinInfo, String> {
    state
        .mods_service
        .set_offline_skin(&username, &source_path, &model)
}

#[tauri::command]
fn skin_set_model(
    state: State<'_, AppState>,
    username: String,
    model: String,
) -> Result<OfflineSkinInfo, String> {
    state.mods_service.set_offline_skin_model(&username, &model)
}

#[tauri::command]
fn skin_clear_offline(state: State<'_, AppState>, username: String) -> OfflineSkinInfo {
    state.mods_service.clear_offline_skin(&username)
}

#[tauri::command]
fn skin_get_library_dir(state: State<'_, AppState>) -> String {
    state.mods_service.get_skin_library_dir()
}

#[tauri::command]
fn skin_list_library(
    state: State<'_, AppState>,
    username: String,
) -> Vec<mods::SkinLibraryItem> {
    state.mods_service.list_skin_library(&username)
}

#[tauri::command]
fn skin_import_to_library(
    state: State<'_, AppState>,
    username: String,
    source_paths: Vec<String>,
) -> Result<Vec<mods::SkinLibraryItem>, String> {
    state
        .mods_service
        .import_skins_to_library(&username, source_paths)
}

#[tauri::command]
fn skin_delete_from_library(
    state: State<'_, AppState>,
    username: String,
    file_path: String,
) -> Result<Vec<mods::SkinLibraryItem>, String> {
    state
        .mods_service
        .delete_skin_from_library(&username, &file_path)
}

#[tauri::command]
async fn skin_setup_csl(
    state: State<'_, AppState>,
    instance_id: String,
    mc_version: String,
    loader: String,
    username: String,
) -> Result<SkinSetupResult, String> {
    state
        .mods_service
        .setup_custom_skin_loader(&instance_id, &mc_version, &loader, &username)
        .await
}

#[tauri::command]
async fn realms_list_worlds(state: State<'_, AppState>) -> Result<RealmsQueryResult, String> {
    let Some(ms_acc) = state.auth_store.get_active_microsoft() else {
        return Ok(RealmsQueryResult {
            status: "token_expired".to_string(),
            servers: Vec::new(),
            error_message: Some(
                "尚未登录微软正版账号。请先登录微软账号或导入本人 AccessToken。".to_string(),
            ),
            realms_error_code: None,
        });
    };

    let tokens = state.auth_store.get_tokens_for_account(&ms_acc);
    let installed_releases: Vec<String> = state
        .mc_service
        .list_instances()
        .into_iter()
        .filter(|i| i.is_valid)
        .map(|i| i.minecraft_version)
        .collect();
    let cached_latest = state.mc_service.get_cached_latest_release();
    let version = resolve_realms_target_version(
        None,
        if cached_latest.is_empty() {
            None
        } else {
            Some(&cached_latest)
        },
        &installed_releases,
    );

    let session = RealmsSession {
        access_token: tokens.access_token,
        uuid: tokens.uuid,
        username: tokens.username,
        version: version.clone(),
    };
    let res = query_realms_worlds(&session).await;

    if res.status == "token_expired" {
        if let Some(refreshed) = state.auth_store.try_refresh_microsoft(&ms_acc).await {
            let new_tokens = state.auth_store.get_tokens_for_account(&refreshed);
            let retry_session = RealmsSession {
                access_token: new_tokens.access_token,
                uuid: new_tokens.uuid,
                username: new_tokens.username,
                version,
            };
            return Ok(query_realms_worlds(&retry_session).await);
        }
    }
    Ok(res)
}

#[tauri::command]
fn realms_resolve_target_version(
    state: State<'_, AppState>,
    realm_active_version: Option<String>,
) -> String {
    let installed_releases: Vec<String> = state
        .mc_service
        .list_instances()
        .into_iter()
        .filter(|i| i.is_valid)
        .map(|i| i.minecraft_version)
        .collect();
    let cached_latest = state.mc_service.get_cached_latest_release();
    resolve_realms_target_version(
        realm_active_version.as_deref(),
        if cached_latest.is_empty() {
            None
        } else {
            Some(&cached_latest)
        },
        &installed_releases,
    )
}

#[tauri::command]
fn mp_get_status(state: State<'_, AppState>) -> MultiplayerStatus {
    state.mp_service.get_status()
}

#[tauri::command]
async fn mp_detect_lan_port(
    state: State<'_, AppState>,
) -> Result<Option<multiplayer::DetectedLanPort>, String> {
    let mp = state.mp_service.clone();
    tokio::task::spawn_blocking(move || mp.detect_lan_port())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn mp_download_easytier(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<MultiplayerStatus, String> {
    state.mp_service.download_easytier(&app).await
}

#[tauri::command]
fn mp_host_room(
    app: AppHandle,
    state: State<'_, AppState>,
    opts: HostRoomRequest,
) -> Result<MultiplayerStatus, String> {
    state
        .mp_service
        .host_room(&app, opts.lan_port, opts.relay_url.as_deref())
}

#[tauri::command]
fn mp_join_room(
    app: AppHandle,
    state: State<'_, AppState>,
    opts: JoinRoomRequest,
) -> Result<MultiplayerStatus, String> {
    state
        .mp_service
        .join_room(&app, &opts.room_code, opts.local_port)
}

#[tauri::command]
fn mp_stop(app: AppHandle, state: State<'_, AppState>) -> MultiplayerStatus {
    state.mp_service.stop(&app)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paths = paths::resolve_runtime_paths();
    let config_store = Arc::new(ConfigStore::new(paths.clone()));
    let auth_store = Arc::new(AuthStore::new(paths.clone(), config_store.clone()));
    let mc_service = Arc::new(MinecraftService::new(
        config_store.clone(),
        auth_store.clone(),
        &paths.data_dir,
    ));
    let mods_service = Arc::new(ModsService::new(paths.clone(), config_store.clone()));
    let mp_service = Arc::new(MultiplayerService::new(paths.clone(), config_store.clone()));

    let state = AppState {
        paths,
        config_store,
        auth_store,
        mc_service,
        mods_service,
        mp_service,
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            app_get_bootstrap,
            app_update_config,
            ach_get_state,
            ach_save_state,
            app_open_path,
            app_check_portable_update,
            app_install_portable_update,
            auth_list_accounts,
            auth_add_offline,
            auth_remove_account,
            auth_select_account,
            auth_import_access_token,
            auth_import_from_running_game,
            auth_start_microsoft_device_login,
            auth_cancel_microsoft_login,
            mc_list_instances,
            mc_detect_java,
            mc_download_java,
            mc_list_remote_versions,
            mc_list_fabric_loaders,
            mc_list_neoforge_loaders,
            mc_list_forge_loaders,
            mc_install_version,
            mc_import_modpack,
            mc_launch,
            mc_is_running,
            mc_get_instance_meta,
            mc_save_instance_meta,
            mc_rename_instance,
            mc_delete_instance,
            mc_get_official_game_dir,
            mc_get_memory_info,
            mc_ensure_instance_subdir,
            mods_search_modrinth,
            mods_list_project_versions,
            mods_download_resource_file,
            mods_install_modrinth_mod,
            mods_list_local,
            mods_toggle_local,
            mods_delete_local,
            skin_get_offline,
            skin_set_offline,
            skin_set_model,
            skin_clear_offline,
            skin_get_library_dir,
            skin_list_library,
            skin_import_to_library,
            skin_delete_from_library,
            skin_setup_csl,
            realms_list_worlds,
            realms_resolve_target_version,
            mp_get_status,
            mp_detect_lan_port,
            mp_download_easytier,
            mp_host_room,
            mp_join_room,
            mp_stop,
        ])
        .build(tauri::generate_context!())
        .expect("error while building MYPCL Tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { .. } | RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.mp_service.stop_sync();
            }
        }
    });
}
