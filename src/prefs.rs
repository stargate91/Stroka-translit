//! Persistent user preferences stored as JSON in the platform config directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::thread;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::i18n::LocaleCode;
use crate::keybindings::KeybindingsConfig;
use crate::logger;

/// Color scheme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    /// Dark theme (default).
    #[default]
    #[serde(rename = "dark")]
    Dark,
    /// Light theme.
    #[serde(rename = "light")]
    Light,
}

impl ThemeMode {
    /// Toggles between dark and light themes.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

/// Persisted UI and behavior preferences for Stroka.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub struct AppPrefs {
    /// Whether live Latin -> Cyrillic transliteration is active while typing.
    pub live_enabled: bool,
    /// Whether the on-screen phonetic keyboard drawer is expanded.
    pub show_keyboard: bool,
    /// Whether the phonetic mapping hint bar is visible.
    pub show_hints: bool,
    /// Whether the window floats above other windows.
    pub always_on_top: bool,
    /// Active UI language.
    pub locale: LocaleCode,
    /// Active color scheme.
    pub theme: ThemeMode,
    /// Custom global and in-window keyboard shortcuts.
    #[serde(default)]
    pub keybindings: KeybindingsConfig,
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self {
            live_enabled: true,
            show_keyboard: false,
            show_hints: false,
            always_on_top: false,
            locale: LocaleCode::En,
            theme: ThemeMode::Dark,
            keybindings: KeybindingsConfig::default(),
        }
    }
}

/// Returns the platform configuration directory (`~/.config/stroka` or `%APPDATA%\swaya\stroka\config`).
#[must_use]
pub fn config_dir() -> Option<PathBuf> {
    ProjectDirs::from("xyz", "swaya", "stroka").map(|dirs| dirs.config_dir().to_path_buf())
}

/// Returns the canonical `prefs.json` path.
#[must_use]
pub fn prefs_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("prefs.json"))
}

/// Parses preferences JSON with per-field fallback to defaults on corrupt or unknown values.
#[must_use]
pub fn load_prefs_from_str(raw: &str) -> AppPrefs {
    let map = match serde_json::from_str::<Value>(raw) {
        Ok(Value::Object(map)) => map,
        Ok(_) => {
            logger::warn(
                "prefs",
                "prefs JSON root is not an object; falling back to defaults",
            );
            return AppPrefs::default();
        }
        Err(err) => {
            logger::warn(
                "prefs",
                &format!("failed to parse prefs JSON ({err}); falling back to defaults"),
            );
            return AppPrefs::default();
        }
    };

    let mut prefs = AppPrefs::default();

    let parse_bool = |key: &str, target: &mut bool| {
        if let Some(val) = map.get(key) {
            if let Some(b) = val.as_bool() {
                *target = b;
            } else {
                logger::warn("prefs", &format!("ignoring non-boolean '{key}' in prefs"));
            }
        }
    };

    parse_bool("liveEnabled", &mut prefs.live_enabled);
    parse_bool("showKeyboard", &mut prefs.show_keyboard);
    parse_bool("showHints", &mut prefs.show_hints);
    parse_bool("alwaysOnTop", &mut prefs.always_on_top);

    if let Some(val) = map.get("locale") {
        if let Some(locale) = val.as_str().and_then(LocaleCode::from_code) {
            prefs.locale = locale;
        } else {
            logger::warn("prefs", "ignoring invalid 'locale' value in prefs");
        }
    }
    if let Some(val) = map.get("theme") {
        match val
            .as_str()
            .map(|s| s.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("dark") => prefs.theme = ThemeMode::Dark,
            Some("light") => prefs.theme = ThemeMode::Light,
            _ => logger::warn("prefs", "ignoring invalid 'theme' value in prefs"),
        }
    }
    if let Some(val) = map.get("keybindings") {
        if let Some(kb) = val.as_object() {
            prefs.keybindings.merge_json_map(kb);
        } else {
            logger::warn("prefs", "ignoring non-object 'keybindings' in prefs");
        }
    }

    prefs
}

/// Loads preferences from a specific file path, returning defaults when missing or unreadable.
#[must_use]
pub fn load_prefs_from_path(path: &Path) -> AppPrefs {
    match fs::read_to_string(path) {
        Ok(raw) => load_prefs_from_str(&raw),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => AppPrefs::default(),
        Err(err) => {
            logger::warn(
                "prefs",
                &format!("failed to read {}: {err}", path.display()),
            );
            AppPrefs::default()
        }
    }
}

/// Loads preferences from the default platform config path.
#[must_use]
pub fn load_prefs() -> AppPrefs {
    prefs_path().map_or_else(AppPrefs::default, |path| load_prefs_from_path(&path))
}

static PREFS_TMP_NONCE: AtomicU64 = AtomicU64::new(0);

/// Saves preferences atomically (write + rename with rollback backup on non-atomic filesystems).
///
/// # Errors
///
/// Returns an `io::Error` if directory creation, JSON serialization, or file write fails.
pub fn save_prefs_to_path(path: &Path, prefs: &AppPrefs) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let json = serde_json::to_string_pretty(prefs).map_err(std::io::Error::other)?;
    let nonce = PREFS_TMP_NONCE.fetch_add(1, Ordering::Relaxed);
    let tmp_path = path.with_extension(format!("json.{nonce}.tmp"));
    fs::write(&tmp_path, json)?;

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        if !path.exists() {
            if let Err(rm_err) = fs::remove_file(&tmp_path) {
                logger::warn(
                    "prefs",
                    &format!(
                        "failed to clean temp prefs {}: {rm_err}",
                        tmp_path.display()
                    ),
                );
            }
            return Err(rename_err);
        }
        // Fallback for filesystems where overwriting via rename requires moving the target first.
        let bak_path = path.with_extension(format!("json.{nonce}.bak"));
        if let Err(bak_err) = fs::rename(path, &bak_path) {
            if let Err(rm_err) = fs::remove_file(&tmp_path) {
                logger::warn(
                    "prefs",
                    &format!(
                        "failed to clean temp prefs {}: {rm_err}",
                        tmp_path.display()
                    ),
                );
            }
            return Err(bak_err);
        }
        if let Err(second_err) = fs::rename(&tmp_path, path) {
            if let Err(restore_err) = fs::rename(&bak_path, path) {
                logger::error(
                    "prefs",
                    &format!(
                        "failed to restore backup {} -> {} after write failure ({second_err}): {restore_err}",
                        bak_path.display(),
                        path.display()
                    ),
                );
            }
            let _ = fs::remove_file(&tmp_path);
            return Err(second_err);
        }
        if let Err(rm_err) = fs::remove_file(&bak_path) {
            logger::warn(
                "prefs",
                &format!(
                    "failed to clean backup prefs {}: {rm_err}",
                    bak_path.display()
                ),
            );
        }
    }
    Ok(())
}

enum PrefsWriteMsg {
    Save(AppPrefs),
    Flush(mpsc::SyncSender<()>),
}

static PREFS_TX: OnceLock<Mutex<mpsc::Sender<PrefsWriteMsg>>> = OnceLock::new();

fn ensure_prefs_writer() -> Option<&'static Mutex<mpsc::Sender<PrefsWriteMsg>>> {
    if let Some(tx) = PREFS_TX.get() {
        return Some(tx);
    }

    let (tx, rx) = mpsc::channel::<PrefsWriteMsg>();
    let spawned = thread::Builder::new()
        .name("stroka-prefs-writer".to_owned())
        .spawn(move || {
            while let Ok(msg) = rx.recv() {
                match msg {
                    PrefsWriteMsg::Save(mut latest) => {
                        let mut pending_flush = None;
                        while let Ok(next) = rx.try_recv() {
                            match next {
                                PrefsWriteMsg::Save(newer) => latest = newer,
                                PrefsWriteMsg::Flush(ack) => {
                                    pending_flush = Some(ack);
                                    break;
                                }
                            }
                        }
                        write_prefs_sync(&latest);
                        if let Some(ack) = pending_flush {
                            let _ = ack.send(());
                        }
                    }
                    PrefsWriteMsg::Flush(ack) => {
                        let _ = ack.send(());
                    }
                }
            }
        });

    match spawned {
        Ok(_) => {
            let _ = PREFS_TX.set(Mutex::new(tx));
            PREFS_TX.get()
        }
        Err(err) => {
            logger::warn(
                "prefs",
                &format!("failed to spawn prefs writer thread: {err}"),
            );
            None
        }
    }
}

fn write_prefs_sync(prefs: &AppPrefs) {
    let Some(path) = prefs_path() else {
        logger::warn("prefs", "could not resolve config directory for prefs.json");
        return;
    };

    if let Err(err) = save_prefs_to_path(&path, prefs) {
        logger::warn(
            "prefs",
            &format!("failed to save {}: {err}", path.display()),
        );
    }
}

/// Queues preferences to be saved asynchronously on a dedicated writer thread,
/// coalescing rapid changes so UI toggles remain non-blocking.
pub fn save_prefs(prefs: &AppPrefs) {
    if let Some(lock) = ensure_prefs_writer() {
        match lock.lock() {
            Ok(tx) => {
                if let Err(err) = tx.send(PrefsWriteMsg::Save(prefs.clone())) {
                    logger::warn(
                        "prefs",
                        &format!("prefs writer channel closed ({err}); saving synchronously"),
                    );
                } else {
                    return;
                }
            }
            Err(_) => {
                logger::warn("prefs", "prefs writer mutex poisoned; saving synchronously");
            }
        }
    }
    write_prefs_sync(prefs);
}

/// Flushes any queued background preference write before process exit.
pub fn flush_prefs() {
    if let Some(lock) = PREFS_TX.get() {
        match lock.lock() {
            Ok(tx) => {
                let (ack_tx, ack_rx) = mpsc::sync_channel(1);
                if tx.send(PrefsWriteMsg::Flush(ack_tx)).is_err() || ack_rx.recv().is_err() {
                    logger::warn("prefs", "prefs writer exited before flush completed");
                }
            }
            Err(_) => {
                logger::warn("prefs", "prefs writer mutex poisoned during flush");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keybindings::ShortcutBinding;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn corrupt_json_returns_defaults() {
        assert_eq!(load_prefs_from_str("{not json"), AppPrefs::default());
        assert_eq!(load_prefs_from_str("null"), AppPrefs::default());
        assert_eq!(load_prefs_from_str("[1, 2, 3]"), AppPrefs::default());
    }

    #[test]
    fn partial_and_invalid_fields_preserve_valid_ones() {
        let raw = r#"{
            "liveEnabled": false,
            "showHints": true,
            "locale": "invalid-lang",
            "theme": "light",
            "alwaysOnTop": "not-a-bool",
            "keybindings": {
                "globalToggle": "Ctrl+Shift+Space",
                "switchMode": "not+valid+key"
            }
        }"#;
        let parsed = load_prefs_from_str(raw);
        assert!(!parsed.live_enabled);
        assert!(parsed.show_hints);
        assert!(!parsed.show_keyboard);
        assert!(!parsed.always_on_top);
        assert_eq!(parsed.locale, LocaleCode::En);
        assert_eq!(parsed.theme, ThemeMode::Light);
        assert_eq!(
            parsed.keybindings.global_toggle.format(),
            "Ctrl+Shift+Space"
        );
        assert_eq!(
            parsed.keybindings.switch_mode,
            KeybindingsConfig::default().switch_mode
        );
    }

    #[test]
    fn roundtrip_save_and_load() -> TestResult {
        let dir = std::env::temp_dir().join(format!("stroka_prefs_test_{}", std::process::id()));
        let path = dir.join("prefs.json");
        let mut kb = KeybindingsConfig::default();
        if let Some(custom_toggle) = ShortcutBinding::parse("Ctrl+Shift+K") {
            kb.global_toggle = custom_toggle;
        }
        let custom = AppPrefs {
            live_enabled: false,
            show_keyboard: true,
            show_hints: true,
            always_on_top: true,
            locale: LocaleCode::Ru,
            theme: ThemeMode::Light,
            keybindings: kb,
        };

        save_prefs_to_path(&path, &custom)?;
        let reloaded = load_prefs_from_path(&path);
        assert_eq!(reloaded, custom);

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
