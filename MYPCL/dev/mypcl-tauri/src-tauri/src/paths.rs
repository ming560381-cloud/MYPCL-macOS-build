use crate::models::PortablePaths;
use std::fs;
use std::path::{Path, PathBuf};

pub fn resolve_portable_paths(
    portable_exec_dir: Option<&str>,
    exec_path: &Path,
    is_release: bool,
    cwd: &Path,
) -> PortablePaths {
    let base_dir: PathBuf = if let Some(dir) = portable_exec_dir.map(str::trim).filter(|s| !s.is_empty()) {
        PathBuf::from(dir)
    } else if is_release {
        exec_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| cwd.to_path_buf())
    } else {
        cwd.join("portable-dev")
    };

    let minecraft_dir = base_dir.join(".minecraft");
    let data_dir = base_dir.join("MYPCL");

    PortablePaths {
        base_dir: base_dir.to_string_lossy().to_string(),
        minecraft_dir: minecraft_dir.to_string_lossy().to_string(),
        data_dir: data_dir.to_string_lossy().to_string(),
        config_file: data_dir.join("config.json").to_string_lossy().to_string(),
        accounts_file: data_dir.join("accounts.json").to_string_lossy().to_string(),
        logs_dir: data_dir.join("logs").to_string_lossy().to_string(),
        easytier_dir: data_dir.join("easytier").to_string_lossy().to_string(),
    }
}

pub fn resolve_runtime_paths() -> PortablePaths {
    let env_dir = std::env::var("PORTABLE_EXECUTABLE_DIR").ok();
    let exec_path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("MYPCL.exe"));
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let is_release = !cfg!(debug_assertions);
    let paths = resolve_portable_paths(env_dir.as_deref(), &exec_path, is_release, &cwd);
    ensure_portable_dirs(&paths);
    paths
}

pub fn ensure_portable_dirs(paths: &PortablePaths) {
    for dir in [
        &paths.minecraft_dir,
        &paths.data_dir,
        &paths.logs_dir,
        &paths.easytier_dir,
    ] {
        let _ = fs::create_dir_all(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_release_portable_layout() {
        let exe = Path::new(r"D:\Games\MYPCL\MYPCL.exe");
        let cwd = Path::new(r"C:\Temp");
        let p = resolve_portable_paths(None, exe, true, cwd);
        assert!(p.minecraft_dir.ends_with(".minecraft"));
        assert!(p.data_dir.ends_with("MYPCL"));
        assert!(p.config_file.ends_with("config.json"));
        assert!(p.accounts_file.ends_with("accounts.json"));
        assert!(p.easytier_dir.ends_with("easytier"));
    }

    #[test]
    fn uses_portable_dev_in_debug_mode() {
        let exe = Path::new(r"D:\Dev\target\debug\mypcl.exe");
        let cwd = Path::new(r"D:\Dev");
        let p = resolve_portable_paths(None, exe, false, cwd);
        assert!(p.base_dir.ends_with("portable-dev"));
    }
}
