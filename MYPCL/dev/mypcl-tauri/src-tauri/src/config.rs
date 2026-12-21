use crate::models::{LauncherConfig, LauncherConfigPatch, PortablePaths};
use std::fs;
use std::sync::Mutex;
use sysinfo::System;

pub const DEFAULT_EASYTIER_RELAYS: &[&str] = &[
    "tcp://public.easytier.top:11010",
    "tcp://public.easytier.cn:11010",
];

pub fn total_system_memory_mb() -> u64 {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.total_memory() / 1024 / 1024
}

pub fn create_default_config(paths: &PortablePaths) -> LauncherConfig {
    let total_mb = total_system_memory_mb();
    let rec = ((total_mb as f64 * 0.45) / 512.0).floor() as u64 * 512;
    let recommended_max = rec.clamp(2048, 8192);
    let ms_client_id = std::env::var("MYPCL_MS_CLIENT_ID")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    LauncherConfig {
        game_dir: paths.minecraft_dir.clone(),
        saved_game_dirs: Vec::new(),
        java_path: String::new(),
        min_memory_mb: 512,
        max_memory_mb: recommended_max,
        memory_mode: "auto".to_string(),
        memory_optimize: false,
        window_width: 960,
        window_height: 540,
        fullscreen: false,
        download_mirror: "bmclapi".to_string(),
        theme_mode: "light".to_string(),
        accent_preset: "ice-blue".to_string(),
        glass_opacity: 0.88,
        selected_instance_id: String::new(),
        selected_account_id: String::new(),
        ms_client_id,
        preferred_realms_instance_id: String::new(),
        easytier_relays: DEFAULT_EASYTIER_RELAYS.iter().map(|s| s.to_string()).collect(),
        jvm_args: "-XX:+UseG1GC -XX:+UnlockExperimentalVMOptions -Dfile.encoding=UTF-8".to_string(),
        close_behavior: "exit".to_string(),
    }
}

pub struct ConfigStore {
    paths: PortablePaths,
    config: Mutex<LauncherConfig>,
}

impl ConfigStore {
    pub fn new(paths: PortablePaths) -> Self {
        let loaded = Self::load(&paths);
        Self {
            paths,
            config: Mutex::new(loaded),
        }
    }

    fn load(paths: &PortablePaths) -> LauncherConfig {
        let defaults = create_default_config(paths);
        let content = match fs::read_to_string(&paths.config_file) {
            Ok(s) => s,
            Err(_) => {
                Self::save_raw(paths, &defaults);
                return defaults;
            }
        };
        // Strip UTF-8 BOM if present
        let clean = content.strip_prefix('\u{feff}').unwrap_or(&content);
        let mut cfg = defaults.clone();
        if let Ok(patch) = serde_json::from_str::<LauncherConfigPatch>(clean) {
            apply_patch(&mut cfg, patch);
            if cfg.game_dir.trim().is_empty() {
                cfg.game_dir = defaults.game_dir;
            }
            if cfg.easytier_relays.is_empty() {
                cfg.easytier_relays = defaults.easytier_relays;
            }
        }
        cfg
    }

    fn save_raw(paths: &PortablePaths, cfg: &LauncherConfig) {
        let _ = fs::create_dir_all(&paths.data_dir);
        if let Ok(json) = serde_json::to_string_pretty(cfg) {
            let _ = fs::write(&paths.config_file, json.as_bytes());
        }
    }

    pub fn get(&self) -> LauncherConfig {
        self.config.lock().unwrap().clone()
    }

    pub fn update(&self, patch: LauncherConfigPatch) -> LauncherConfig {
        let mut guard = self.config.lock().unwrap();
        apply_patch(&mut guard, patch);
        Self::save_raw(&self.paths, &guard);
        guard.clone()
    }
}

fn apply_patch(cfg: &mut LauncherConfig, patch: LauncherConfigPatch) {
    if let Some(v) = patch.game_dir {
        cfg.game_dir = v;
    }
    if let Some(v) = patch.saved_game_dirs {
        cfg.saved_game_dirs = v;
    }
    if let Some(v) = patch.java_path {
        cfg.java_path = v;
    }
    if let Some(v) = patch.min_memory_mb {
        cfg.min_memory_mb = v;
    }
    if let Some(v) = patch.max_memory_mb {
        cfg.max_memory_mb = v;
    }
    if let Some(v) = patch.memory_mode {
        cfg.memory_mode = v;
    }
    if let Some(v) = patch.memory_optimize {
        cfg.memory_optimize = v;
    }
    if let Some(v) = patch.window_width {
        cfg.window_width = v;
    }
    if let Some(v) = patch.window_height {
        cfg.window_height = v;
    }
    if let Some(v) = patch.fullscreen {
        cfg.fullscreen = v;
    }
    if let Some(v) = patch.download_mirror {
        cfg.download_mirror = v;
    }
    if let Some(v) = patch.theme_mode {
        cfg.theme_mode = v;
    }
    if let Some(v) = patch.accent_preset {
        cfg.accent_preset = v;
    }
    if let Some(v) = patch.glass_opacity {
        cfg.glass_opacity = v.clamp(0.65, 1.0);
    }
    if let Some(v) = patch.selected_instance_id {
        cfg.selected_instance_id = v;
    }
    if let Some(v) = patch.selected_account_id {
        cfg.selected_account_id = v;
    }
    if let Some(v) = patch.ms_client_id {
        cfg.ms_client_id = v;
    }
    if let Some(v) = patch.preferred_realms_instance_id {
        cfg.preferred_realms_instance_id = v;
    }
    if let Some(v) = patch.easytier_relays {
        cfg.easytier_relays = v
            .into_iter()
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty())
            .collect();
    }
    if let Some(v) = patch.jvm_args {
        cfg.jvm_args = v;
    }
    if let Some(v) = patch.close_behavior {
        cfg.close_behavior = v;
    }
}
