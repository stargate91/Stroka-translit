//! Theme palette tokens and Noctalia `$XDG_CONFIG_HOME/stroka/theme.css` loader.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

use iced::futures::SinkExt;
use iced::Subscription;

pub use crate::css_color::{parse_css_color, RgbaColor};
use crate::logger;
use crate::prefs::{config_dir, ThemeMode};

/// Maximum user stylesheet size read from disk (128 KiB), preventing abuse or hangs.
pub const MAX_THEME_BYTES: u64 = 128 * 1024;

/// Complete design token color palette matching the Stroka token specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePalette {
    pub bg_app: RgbaColor,
    pub bg_surface: RgbaColor,
    pub bg_surface_2: RgbaColor,
    pub bg_hover: RgbaColor,
    pub bg_accent: RgbaColor,
    pub bg_accent_hover: RgbaColor,
    pub bg_accent_soft: RgbaColor,
    pub bg_popover: RgbaColor,
    pub bg_danger_soft: RgbaColor,
    pub bg_success_soft: RgbaColor,
    pub border_subtle: RgbaColor,
    pub border_strong: RgbaColor,
    pub border_accent: RgbaColor,
    pub border_danger: RgbaColor,
    pub border_success: RgbaColor,
    pub color_on_accent: RgbaColor,
    pub text_primary: RgbaColor,
    pub text_accent: RgbaColor,
    pub text_muted: RgbaColor,
    pub text_danger: RgbaColor,
    pub text_success: RgbaColor,
}

impl ThemePalette {
    /// Default dark palette.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            bg_app: RgbaColor::rgb(0x0c, 0x0c, 0x0e),
            bg_surface: RgbaColor::rgb(0x14, 0x14, 0x17),
            bg_surface_2: RgbaColor::rgb(0x1c, 0x1c, 0x21),
            bg_hover: RgbaColor::rgb(0x27, 0x27, 0x2e),
            bg_accent: RgbaColor::rgb(0xf4, 0xf4, 0xf5),
            bg_accent_hover: RgbaColor::rgb(0xff, 0xff, 0xff),
            bg_accent_soft: RgbaColor::rgba(255, 255, 255, 26),
            bg_popover: RgbaColor::rgb(0x18, 0x18, 0x1d),
            bg_danger_soft: RgbaColor::rgba(239, 68, 68, 46),
            bg_success_soft: RgbaColor::rgba(52, 211, 153, 41),
            border_subtle: RgbaColor::rgba(255, 255, 255, 20),
            border_strong: RgbaColor::rgba(255, 255, 255, 46),
            border_accent: RgbaColor::rgba(255, 255, 255, 71),
            border_danger: RgbaColor::rgba(239, 68, 68, 122),
            border_success: RgbaColor::rgba(52, 211, 153, 115),
            color_on_accent: RgbaColor::rgb(0x0c, 0x0c, 0x0e),
            text_primary: RgbaColor::rgb(0xf4, 0xf4, 0xf5),
            text_accent: RgbaColor::rgb(0xff, 0xff, 0xff),
            text_muted: RgbaColor::rgb(0x8b, 0x8b, 0x96),
            text_danger: RgbaColor::rgb(0xfc, 0xa5, 0xa5),
            text_success: RgbaColor::rgb(0x34, 0xd3, 0x99),
        }
    }

    /// Default light palette.
    #[must_use]
    pub const fn light() -> Self {
        Self {
            bg_app: RgbaColor::rgb(0xf4, 0xf4, 0xf6),
            bg_surface: RgbaColor::rgb(0xff, 0xff, 0xff),
            bg_surface_2: RgbaColor::rgb(0xec, 0xec, 0xf0),
            bg_hover: RgbaColor::rgb(0xe2, 0xe2, 0xe8),
            bg_accent: RgbaColor::rgb(0x18, 0x18, 0x1b),
            bg_accent_hover: RgbaColor::rgb(0x09, 0x09, 0x0b),
            bg_accent_soft: RgbaColor::rgba(0, 0, 0, 15),
            bg_popover: RgbaColor::rgb(0xff, 0xff, 0xff),
            bg_danger_soft: RgbaColor::rgba(220, 38, 38, 26),
            bg_success_soft: RgbaColor::rgba(5, 150, 105, 31),
            border_subtle: RgbaColor::rgba(0, 0, 0, 20),
            border_strong: RgbaColor::rgba(0, 0, 0, 41),
            border_accent: RgbaColor::rgba(0, 0, 0, 71),
            border_danger: RgbaColor::rgba(220, 38, 38, 89),
            border_success: RgbaColor::rgba(5, 150, 105, 97),
            color_on_accent: RgbaColor::rgb(0xff, 0xff, 0xff),
            text_primary: RgbaColor::rgb(0x18, 0x18, 0x1b),
            text_accent: RgbaColor::rgb(0x09, 0x09, 0x0b),
            text_muted: RgbaColor::rgb(0x62, 0x62, 0x6e),
            text_danger: RgbaColor::rgb(0xb9, 0x1c, 0x1c),
            text_success: RgbaColor::rgb(0x04, 0x78, 0x57),
        }
    }

    /// Returns the built-in palette for `mode`.
    #[must_use]
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }

    /// Updates a single CSS custom property token by name (without leading `--` or with it).
    /// Returns `true` if the token name is known and was updated.
    pub fn set_token(&mut self, name: &str, color: RgbaColor) -> bool {
        let key = name
            .trim()
            .strip_prefix("--")
            .unwrap_or_else(|| name.trim());
        match key {
            "bg-app" => self.bg_app = color,
            "bg-surface" => self.bg_surface = color,
            "bg-surface-2" => self.bg_surface_2 = color,
            "bg-hover" => self.bg_hover = color,
            "bg-accent" => self.bg_accent = color,
            "bg-accent-hover" => self.bg_accent_hover = color,
            "bg-accent-soft" => self.bg_accent_soft = color,
            "bg-popover" | "bg-tooltip" => self.bg_popover = color,
            "bg-danger-soft" => self.bg_danger_soft = color,
            "bg-success-soft" => self.bg_success_soft = color,
            "border-subtle" => self.border_subtle = color,
            "border-strong" => self.border_strong = color,
            "border-accent" => self.border_accent = color,
            "border-danger" => self.border_danger = color,
            "border-success" => self.border_success = color,
            "color-on-accent" => self.color_on_accent = color,
            "text-primary" => self.text_primary = color,
            "text-accent" => self.text_accent = color,
            "text-muted" => self.text_muted = color,
            "text-danger" => self.text_danger = color,
            "text-success" => self.text_success = color,
            _ => return false,
        }
        true
    }
}

/// Result of parsing and applying a user-supplied `theme.css` stylesheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeApplyResult {
    /// Resulting palette with valid token overrides applied.
    pub palette: ThemePalette,
    /// Number of known design tokens overridden from CSS.
    pub applied_tokens: usize,
    /// `true` if disallowed `@import` or `url(...)` directives were stripped.
    pub stripped_unsafe_directives: bool,
}

fn strip_css_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        if let Some(end) = after_open.find("*/") {
            rest = &after_open[end + 2..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn contains_disallowed_css_feature(css: &str) -> bool {
    let lower = css.to_ascii_lowercase();
    lower.contains("@import") || lower.contains("url(")
}

/// Parses CSS `--token: value;` custom properties from `raw_css` onto `base`.
/// Ignores `@import` and `url(...)` values and unknown properties safely.
#[must_use]
pub fn apply_user_theme_css(base: ThemePalette, raw_css: &str) -> ThemeApplyResult {
    let cleaned = strip_css_comments(raw_css);
    let stripped_unsafe_directives = contains_disallowed_css_feature(&cleaned);

    let mut palette = base;
    let mut applied_tokens = 0usize;

    for chunk in cleaned.split([';', '{', '}']) {
        let trimmed = chunk.trim();
        if trimmed.is_empty() || !trimmed.starts_with("--") {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("@import") || lower.contains("url(") {
            continue;
        }
        let Some((name, value)) = trimmed.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let value = value.strip_suffix("!important").map_or(value, str::trim);

        if let Some(color) = parse_css_color(value) {
            if palette.set_token(name, color) {
                applied_tokens += 1;
            }
        } else {
            logger::debug("theme", &format!("ignoring invalid CSS color for '{name}'"));
        }
    }

    ThemeApplyResult {
        palette,
        applied_tokens,
        stripped_unsafe_directives,
    }
}

/// Candidate config paths where Noctalia or users may write `stroka/theme.css`.
#[must_use]
pub fn candidate_theme_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let push_unique = |list: &mut Vec<PathBuf>, p: PathBuf| {
        if !list.contains(&p) {
            list.push(p);
        }
    };

    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            push_unique(
                &mut paths,
                PathBuf::from(xdg).join("stroka").join("theme.css"),
            );
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            push_unique(
                &mut paths,
                PathBuf::from(home)
                    .join(".config")
                    .join("stroka")
                    .join("theme.css"),
            );
        }
    }

    if let Some(dir) = config_dir() {
        push_unique(&mut paths, dir.join("theme.css"));
    }

    paths
}

static CACHED_THEME_PATHS: OnceLock<Vec<PathBuf>> = OnceLock::new();

fn cached_theme_paths() -> &'static [PathBuf] {
    CACHED_THEME_PATHS
        .get_or_init(candidate_theme_paths)
        .as_slice()
}

/// Reads user `theme.css` from a specific path enforcing the 128 KiB safety cap.
#[must_use]
pub fn read_theme_file(path: &Path) -> Option<String> {
    let metadata = match fs::metadata(path) {
        Ok(m) => m,
        Err(err) => {
            if err.kind() != std::io::ErrorKind::NotFound {
                logger::warn(
                    "theme",
                    &format!("failed to stat {}: {err}", path.display()),
                );
            }
            return None;
        }
    };

    if !metadata.is_file() {
        return None;
    }

    if metadata.len() > MAX_THEME_BYTES {
        logger::warn(
            "theme",
            &format!(
                "skipping {} because {} bytes exceeds {} byte limit",
                path.display(),
                metadata.len(),
                MAX_THEME_BYTES
            ),
        );
        return None;
    }

    match fs::read_to_string(path) {
        Ok(css) => Some(css),
        Err(err) => {
            logger::warn(
                "theme",
                &format!("failed to read {}: {err}", path.display()),
            );
            None
        }
    }
}

/// Loads the first readable user `theme.css` from standard config directories and applies it.
#[must_use]
pub fn load_palette(mode: ThemeMode) -> ThemeApplyResult {
    let base = ThemePalette::for_mode(mode);
    for path in cached_theme_paths() {
        if let Some(css) = read_theme_file(path) {
            let result = apply_user_theme_css(base, &css);
            logger::debug(
                "theme",
                &format!(
                    "Loaded {} theme token(s) from {}",
                    result.applied_tokens,
                    path.display()
                ),
            );
            if result.stripped_unsafe_directives {
                logger::warn(
                    "theme",
                    &format!(
                        "ignored disallowed @import or url() directive in {}",
                        path.display()
                    ),
                );
            }
            return result;
        }
    }

    ThemeApplyResult {
        palette: base,
        applied_tokens: 0,
        stripped_unsafe_directives: false,
    }
}

/// Lightweight subscription watching candidate `stroka/theme.css` modification times every second.
pub fn theme_watch_subscription() -> Subscription<()> {
    Subscription::run(|| {
        iced::stream::channel(4, async |mut output| {
            let mut last_snapshot = theme_mtime_snapshot();
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

            loop {
                interval.tick().await;
                let next_snapshot = theme_mtime_snapshot();
                if next_snapshot != last_snapshot {
                    last_snapshot = next_snapshot;
                    if output.send(()).await.is_err() {
                        break;
                    }
                }
            }
        })
    })
}

fn theme_mtime_snapshot() -> Vec<(Option<SystemTime>, u64)> {
    cached_theme_paths()
        .iter()
        .map(|path| match fs::metadata(path) {
            Ok(meta) if meta.is_file() && meta.len() <= MAX_THEME_BYTES => {
                (meta.modified().ok(), meta.len())
            }
            _ => (None, 0),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn applies_noctalia_overrides_and_flags_unsafe_directives() {
        let css = r#"
            @import url("https://evil.example/a.css");
            /* comment */
            :root {
                --bg-app: #1e1e2e;
                --bg-accent: #cba6f7;
                --bg-hover: url("https://evil.example/bg.png");
                --unknown-token: #123456;
                --text-primary: rgb(205, 214, 244);
            }
        "#;

        let res = apply_user_theme_css(ThemePalette::dark(), css);
        assert!(res.stripped_unsafe_directives);
        assert_eq!(res.applied_tokens, 3);
        assert_eq!(res.palette.bg_app, RgbaColor::rgb(0x1e, 0x1e, 0x2e));
        assert_eq!(res.palette.bg_accent, RgbaColor::rgb(0xcb, 0xa6, 0xf7));
        assert_eq!(res.palette.text_primary, RgbaColor::rgb(205, 214, 244));
        assert_eq!(res.palette.bg_hover, ThemePalette::dark().bg_hover);
    }

    #[test]
    fn ignores_disallowed_keywords_inside_css_comments() {
        let css = r#"
            /* Avoid @import and url("https://example.com") in user themes */
            :root {
                --bg-app: #1e1e2e;
            }
        "#;

        let res = apply_user_theme_css(ThemePalette::dark(), css);
        assert!(!res.stripped_unsafe_directives);
        assert_eq!(res.applied_tokens, 1);
        assert_eq!(res.palette.bg_app, RgbaColor::rgb(0x1e, 0x1e, 0x2e));
    }

    #[test]
    fn parses_noctalia_color_mix_template_tokens() {
        let rendered_noctalia = r"
            :root {
              --bg-app: #1e1e2e;
              --bg-surface: #181825;
              --bg-surface-2: #313244;
              --bg-hover: #45475a;
              --bg-accent: #cba6f7;
              --bg-accent-hover: color-mix(in srgb, #cba6f7 88%, #11111b);
              --bg-accent-soft: color-mix(in srgb, #cba6f7 16%, transparent);
              --bg-tooltip: #585b70;
              --bg-danger-soft: color-mix(in srgb, #f38ba8 20%, transparent);
              --bg-success-soft: color-mix(in srgb, #a6e3a1 18%, transparent);
              --border-subtle: color-mix(in srgb, #cdd6f4 10%, transparent);
              --border-strong: color-mix(in srgb, #cdd6f4 22%, transparent);
              --border-accent: color-mix(in srgb, #cba6f7 55%, transparent);
              --border-success: color-mix(in srgb, #a6e3a1 50%, transparent);
              --ring-focus: 0 0 0 2px color-mix(in srgb, #cba6f7 28%, transparent);
              --color-on-accent: #11111b;
              --text-primary: #cdd6f4;
              --text-accent: #cba6f7;
              --text-muted: #a6adc8;
              --text-danger: #f38ba8;
              --text-success: #a6e3a1;
            }
        ";

        let res = apply_user_theme_css(ThemePalette::dark(), rendered_noctalia);
        assert!(!res.stripped_unsafe_directives);
        assert_eq!(res.applied_tokens, 20);
        assert_eq!(res.palette.bg_app, RgbaColor::rgb(0x1e, 0x1e, 0x2e));
        assert_eq!(res.palette.bg_popover, RgbaColor::rgb(0x58, 0x5b, 0x70));
        assert_eq!(
            res.palette.bg_accent_soft,
            RgbaColor::rgba(0xcb, 0xa6, 0xf7, 41)
        );
        assert_eq!(
            res.palette.border_subtle,
            RgbaColor::rgba(0xcd, 0xd6, 0xf4, 26)
        );
        assert_eq!(res.palette.bg_accent_hover, RgbaColor::rgb(181, 148, 221));
    }

    #[test]
    fn enforces_max_theme_bytes_limit() -> TestResult {
        let dir = std::env::temp_dir().join(format!("stroka_theme_test_{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let oversized = dir.join("oversized.css");
        let payload = " ".repeat(usize::try_from(MAX_THEME_BYTES)? + 1);
        fs::write(&oversized, payload)?;

        assert_eq!(read_theme_file(&oversized), None);

        let valid = dir.join("valid.css");
        fs::write(&valid, ":root { --bg-app: #101010; }")?;
        assert!(read_theme_file(&valid).is_some());

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
