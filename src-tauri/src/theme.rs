use std::{env, fs, path::PathBuf};

use tauri::{AppHandle, Manager, Runtime};

use crate::logger;

pub(crate) const MAX_THEME_BYTES: u64 = 131_072; // 128 KiB guard for user theme.css

fn non_empty_env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key).and_then(|val| {
        if val.is_empty() {
            None
        } else {
            Some(PathBuf::from(val))
        }
    })
}

fn candidate_theme_paths<R: Runtime>(app: &AppHandle<R>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(xdg) = non_empty_env_path("XDG_CONFIG_HOME") {
        paths.push(xdg.join("stroka").join("theme.css"));
    }
    if let Some(home) = non_empty_env_path("HOME").or_else(|| non_empty_env_path("USERPROFILE")) {
        let candidate = home.join(".config").join("stroka").join("theme.css");
        if !paths.contains(&candidate) {
            paths.push(candidate);
        }
    }
    match app.path().app_config_dir() {
        Ok(app_cfg) => {
            let candidate = app_cfg.join("theme.css");
            if !paths.contains(&candidate) {
                paths.push(candidate);
            }
        }
        Err(err) => logger::warn("theme", &format!("Could not resolve app_config_dir: {err}")),
    }
    paths
}

#[tauri::command]
pub fn read_user_theme<R: Runtime>(app: AppHandle<R>) -> Option<String> {
    for path in candidate_theme_paths(&app) {
        let meta = match fs::metadata(&path) {
            Ok(meta) => meta,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            Err(err) => {
                logger::warn(
                    "theme",
                    &format!("Could not stat user theme {}: {err}", path.display()),
                );
                continue;
            }
        };
        if !meta.is_file() {
            continue;
        }
        if meta.len() > MAX_THEME_BYTES {
            logger::warn(
                "theme",
                &format!(
                    "Ignoring user theme {} ({} bytes exceeds {MAX_THEME_BYTES})",
                    path.display(),
                    meta.len()
                ),
            );
            return None;
        }
        match fs::read_to_string(&path) {
            Ok(css) => return Some(css),
            Err(err) => {
                logger::warn(
                    "theme",
                    &format!("Failed to read user theme {}: {err}", path.display()),
                );
                return None;
            }
        }
    }
    None
}
