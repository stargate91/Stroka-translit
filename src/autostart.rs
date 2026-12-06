//! Cross-platform login autostart management without `unsafe` FFI:
//! - Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` via `reg.exe` (`CREATE_NO_WINDOW`)
//! - Linux / Unix: XDG `$XDG_CONFIG_HOME/autostart/stroka.desktop`

use std::path::Path;

/// CLI flag passed when launched automatically at user login so Stroka starts silently in the tray.
pub const MINIMIZED_ARG: &str = "--minimized";

#[cfg(target_os = "windows")]
const WIN_RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const WIN_VALUE_NAME: &str = "Stroka";
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Returns `true` if process CLI arguments request silent background tray startup.
#[must_use]
pub fn should_start_minimized<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter()
        .skip(1)
        .any(|a| matches!(a.as_ref(), "--minimized" | "--hidden"))
}

/// Formats the Windows `Run` registry value with quoted executable path and `--minimized`.
#[must_use]
pub fn format_windows_run_value(exe: &Path) -> String {
    format!("\"{}\" {MINIMIZED_ARG}", exe.display())
}

/// Formats an XDG autostart `.desktop` entry launching `exe` silently in tray mode.
#[must_use]
pub fn format_linux_desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName=Stroka\nComment=Phonetic Russian transliteration pad\nExec=\"{}\" {MINIMIZED_ARG}\nIcon=stroka\nTerminal=false\nCategories=Utility;\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    )
}

#[cfg(target_os = "windows")]
fn silent_reg_command() -> std::process::Command {
    use std::os::windows::process::CommandExt;

    let mut cmd = std::process::Command::new("reg");
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Queries the OS autostart configuration to report whether Stroka is currently registered.
#[must_use]
pub fn is_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        silent_reg_command()
            .args(["query", WIN_RUN_KEY, "/v", WIN_VALUE_NAME])
            .output()
            .is_ok_and(|out| out.status.success())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let Some(path) = linux_desktop_path() else {
            return false;
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return false;
        };
        is_desktop_entry_active(&raw)
    }
}

/// Enables or disables automatic startup at user login.
///
/// # Errors
///
/// Returns a diagnostic string if resolving the executable path or updating the OS autostart entry fails.
pub fn set_enabled(enable: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if enable {
            let exe = std::env::current_exe()
                .map_err(|err| format!("failed to locate stroka executable: {err}"))?;
            let command_value = format_windows_run_value(&exe);
            let output = silent_reg_command()
                .args([
                    "add",
                    WIN_RUN_KEY,
                    "/v",
                    WIN_VALUE_NAME,
                    "/t",
                    "REG_SZ",
                    "/d",
                    &command_value,
                    "/f",
                ])
                .output()
                .map_err(|err| format!("failed to run reg add: {err}"))?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(format!("reg add failed: {}", stderr.trim()));
            }
        } else if is_enabled() {
            let output = silent_reg_command()
                .args(["delete", WIN_RUN_KEY, "/v", WIN_VALUE_NAME, "/f"])
                .output()
                .map_err(|err| format!("failed to run reg delete: {err}"))?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(format!("reg delete failed: {}", stderr.trim()));
            }
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let path = linux_desktop_path()
            .ok_or_else(|| "could not resolve XDG autostart directory".to_owned())?;
        if enable {
            let exe = std::env::current_exe()
                .map_err(|err| format!("failed to locate stroka executable: {err}"))?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| format!("failed to create autostart dir: {err}"))?;
            }
            std::fs::write(&path, format_linux_desktop_entry(&exe))
                .map_err(|err| format!("failed to write {}: {err}", path.display()))?;
        } else if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|err| format!("failed to remove {}: {err}", path.display()))?;
        }
        Ok(())
    }
}

#[cfg(any(not(target_os = "windows"), test))]
fn is_desktop_entry_active(raw: &str) -> bool {
    let mut disabled = false;
    let mut has_exec = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("Hidden=true")
            || trimmed.eq_ignore_ascii_case("X-GNOME-Autostart-enabled=false")
        {
            disabled = true;
        } else if trimmed.starts_with("Exec=") {
            has_exec = true;
        }
    }
    has_exec && !disabled
}

#[cfg(not(target_os = "windows"))]
fn linux_desktop_path() -> Option<std::path::PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return Some(
                std::path::PathBuf::from(xdg)
                    .join("autostart")
                    .join("stroka.desktop"),
            );
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return Some(
                std::path::PathBuf::from(home)
                    .join(".config")
                    .join("autostart")
                    .join("stroka.desktop"),
            );
        }
    }
    directories::BaseDirs::new().map(|d| d.config_dir().join("autostart").join("stroka.desktop"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimized_cli_flags() {
        assert!(!should_start_minimized(["stroka.exe"]));
        assert!(should_start_minimized(["stroka.exe", "--minimized"]));
        assert!(should_start_minimized(["stroka", "--hidden"]));
        assert!(!should_start_minimized(["stroka", "--other"]));
    }

    #[test]
    fn formats_windows_and_linux_autostart_entries() {
        let win_exe = Path::new(r"C:\Program Files\Stroka\stroka.exe");
        assert_eq!(
            format_windows_run_value(win_exe),
            r#""C:\Program Files\Stroka\stroka.exe" --minimized"#
        );

        let linux_exe = Path::new("/usr/local/bin/stroka");
        let desktop = format_linux_desktop_entry(linux_exe);
        assert!(desktop.contains("Exec=\"/usr/local/bin/stroka\" --minimized"));
        assert!(is_desktop_entry_active(&desktop));
        assert!(!is_desktop_entry_active(
            "[Desktop Entry]\nExec=stroka\nHidden=true\n"
        ));
    }
}
