//! Localization dictionary, CLDR pluralization, and locale-aware number formatting.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// Supported application UI locales.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum LocaleCode {
    /// English.
    #[default]
    #[serde(rename = "en")]
    En,
    /// Hungarian.
    #[serde(rename = "hu")]
    Hu,
    /// Russian.
    #[serde(rename = "ru")]
    Ru,
}

/// Ordered list of supported locales for language cycling and selectors.
pub const SUPPORTED_LOCALES: [LocaleCode; 3] = [LocaleCode::En, LocaleCode::Hu, LocaleCode::Ru];

impl LocaleCode {
    /// Short ISO 639-1 code matching persisted JSON preferences.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Hu => "hu",
            Self::Ru => "ru",
        }
    }

    /// Native display name shown in language selectors.
    #[must_use]
    pub const fn native_label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Hu => "Magyar",
            Self::Ru => "Русский",
        }
    }

    /// Parses a persisted locale string (case-insensitive prefix match).
    #[must_use]
    pub fn from_code(raw: &str) -> Option<Self> {
        let trimmed = raw.trim().to_ascii_lowercase();
        match trimmed.as_str() {
            "en" => Some(Self::En),
            "hu" => Some(Self::Hu),
            "ru" => Some(Self::Ru),
            _ => None,
        }
    }

    /// Cycles to the next supported locale in order (`En -> Hu -> Ru -> En`).
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::En => Self::Hu,
            Self::Hu => Self::Ru,
            Self::Ru => Self::En,
        }
    }
}

/// CLDR plural category for cardinal counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluralCategory {
    /// Singular (`1` in English/Hungarian; `1, 21, 31...` excluding `11` in Russian).
    One,
    /// Russian `2..4` excluding `12..14`.
    Few,
    /// Russian `0, 5..9, 11..14`.
    Many,
    /// Fallback plural form.
    Other,
}

/// CLDR plural form template map (`{{count}}` placeholder).
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct PluralTable {
    /// Optional `one` form.
    #[serde(default)]
    pub one: Option<String>,
    /// Optional `few` form.
    #[serde(default)]
    pub few: Option<String>,
    /// Optional `many` form.
    #[serde(default)]
    pub many: Option<String>,
    /// Required/fallback `other` form.
    pub other: String,
}

impl PluralTable {
    /// Resolves the template string for the given plural category.
    #[must_use]
    pub fn template(&self, category: PluralCategory) -> &str {
        match category {
            PluralCategory::One => self.one.as_deref().unwrap_or(&self.other),
            PluralCategory::Few => self.few.as_deref().unwrap_or(&self.other),
            PluralCategory::Many => self.many.as_deref().unwrap_or(&self.other),
            PluralCategory::Other => &self.other,
        }
    }
}

/// Application metadata and top bar strings.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppStrings {
    pub name: String,
    pub subtitle: String,
    pub document_title: String,
    pub hotkey_unavailable: String,
}

/// System tray labels.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrayStrings {
    pub tooltip: String,
    pub toggle: String,
    pub quit: String,
}

/// Keyboard shortcut help strings.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShortcutStrings {
    pub title: String,
    pub global_toggle: String,
    pub switch_mode: String,
    pub copy_hide: String,
    pub hide_window: String,
    pub open_keybindings: String,
    pub recording: String,
    pub hint: String,
    pub reset: String,
    pub err_needs_modifier: String,
    pub err_reserved: String,
    pub err_conflict: String,
}

/// Toolbar labels.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolbarStrings {
    pub mode_russian: String,
    pub mode_latin: String,
    pub map_label: String,
    pub keys_label: String,
}

/// Main text editor strings.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EditorStrings {
    pub placeholder: String,
}

/// Virtual keyboard key labels.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeyboardStrings {
    pub shift: String,
    pub space: String,
    pub backspace: String,
}

/// Footer status bar strings.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FooterStrings {
    pub chars: PluralTable,
    pub words: PluralTable,
    pub stats: String,
    pub selected: String,
}

/// Action bar button and feedback strings.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActionStrings {
    pub to_cyrillic: String,
    pub to_latin: String,
    pub clear: String,
    pub undo_clear: String,
    pub copy: String,
    pub copied: String,
    pub copy_error: String,
}

/// Titlebar app menu labels.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MenuStrings {
    pub autostart: String,
    pub keybindings: String,
    pub about: String,
}

/// About modal strings.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AboutStrings {
    pub title: String,
    pub description: String,
    pub version_label: String,
    pub stack_label: String,
    pub stack_value: String,
    pub license_label: String,
    pub config_label: String,
}

/// Complete typed translation dictionary for one locale.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocaleDict {
    pub app: AppStrings,
    pub tray: TrayStrings,
    pub shortcuts: ShortcutStrings,
    pub toolbar: ToolbarStrings,
    pub editor: EditorStrings,
    pub keyboard: KeyboardStrings,
    pub footer: FooterStrings,
    pub actions: ActionStrings,
    pub menu: MenuStrings,
    pub about: AboutStrings,
}

const EN_JSON: &str = include_str!("../locales/en.json");
const HU_JSON: &str = include_str!("../locales/hu.json");
const RU_JSON: &str = include_str!("../locales/ru.json");

static EN_DICT: OnceLock<LocaleDict> = OnceLock::new();
static HU_DICT: OnceLock<LocaleDict> = OnceLock::new();
static RU_DICT: OnceLock<LocaleDict> = OnceLock::new();

/// Parses the raw embedded JSON for a locale.
///
/// # Errors
///
/// Returns `serde_json::Error` if the embedded locale JSON is malformed.
pub fn parse_embedded_locale(locale: LocaleCode) -> Result<LocaleDict, serde_json::Error> {
    let raw = match locale {
        LocaleCode::En => EN_JSON,
        LocaleCode::Hu => HU_JSON,
        LocaleCode::Ru => RU_JSON,
    };
    serde_json::from_str(raw)
}

/// Returns the cached translation dictionary for `locale`.
#[must_use]
pub fn dict(locale: LocaleCode) -> &'static LocaleDict {
    let cell = match locale {
        LocaleCode::En => &EN_DICT,
        LocaleCode::Hu => &HU_DICT,
        LocaleCode::Ru => &RU_DICT,
    };
    cell.get_or_init(|| match parse_embedded_locale(locale) {
        Ok(dict) => dict,
        Err(err) => {
            crate::logger::error(
                "i18n",
                &format!(
                    "failed to parse embedded {} locale JSON: {err}",
                    locale.code()
                ),
            );
            LocaleDict::default()
        }
    })
}

/// Computes the CLDR cardinal plural category for `count` in `locale`.
#[must_use]
pub const fn plural_category(locale: LocaleCode, count: usize) -> PluralCategory {
    match locale {
        LocaleCode::En | LocaleCode::Hu => {
            if count == 1 {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
        LocaleCode::Ru => {
            let mod10 = count % 10;
            let mod100 = count % 100;
            if mod10 == 1 && mod100 != 11 {
                PluralCategory::One
            } else if (mod10 >= 2 && mod10 <= 4) && !(mod100 >= 12 && mod100 <= 14) {
                PluralCategory::Few
            } else if mod10 == 0 || (mod10 >= 5 && mod10 <= 9) || (mod100 >= 11 && mod100 <= 14) {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
    }
}

/// Formats an integer with CLDR-matching thousands grouping per locale.
///
/// - English: `1,234` (groups starting at 1,000)
/// - Hungarian: `1234` / `12 345` (groups starting at 10,000 per CLDR `minimumGroupingDigits=2`)
/// - Russian: `1\u{00a0}234` (NBSP grouping starting at 1,000)
#[must_use]
pub fn format_number(locale: LocaleCode, count: usize) -> String {
    let digits = count.to_string();
    let (sep, min_digits_to_group) = match locale {
        LocaleCode::En => (',', 4usize),
        LocaleCode::Hu => (' ', 5usize),
        LocaleCode::Ru => ('\u{00a0}', 4usize),
    };

    if digits.len() < min_digits_to_group {
        return digits;
    }

    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    let len = digits.len();
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(ch);
    }
    out
}

/// Formats the localized footer stats summary (`"12 characters · 2 words"`).
#[must_use]
pub fn format_stats(locale: LocaleCode, char_count: usize, word_count: usize) -> String {
    let d = dict(locale);
    let chars_formatted = format_number(locale, char_count);
    let words_formatted = format_number(locale, word_count);

    let chars_part = d
        .footer
        .chars
        .template(plural_category(locale, char_count))
        .replace("{{count}}", &chars_formatted);
    let words_part = d
        .footer
        .words
        .template(plural_category(locale, word_count))
        .replace("{{count}}", &words_formatted);

    d.footer
        .stats
        .replace("{{charsPart}}", &chars_part)
        .replace("{{wordsPart}}", &words_part)
}

/// Formats the localized footer selection count badge (`"5 selected"`).
#[must_use]
pub fn format_selection(locale: LocaleCode, selected_chars: usize) -> String {
    let count_str = format_number(locale, selected_chars);
    dict(locale)
        .footer
        .selected
        .replace("{{count}}", &count_str)
}

/// Formats a localized label containing the active `{{hotkey}}` binding.
#[must_use]
pub fn format_hotkey_template(template: &str, hotkey: &str) -> String {
    template.replace("{{hotkey}}", hotkey)
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn embedded_locales_parse_cleanly() -> TestResult {
        for locale in SUPPORTED_LOCALES {
            let parsed = parse_embedded_locale(locale)?;
            let required_fields = [
                parsed.app.name.as_str(),
                parsed.app.subtitle.as_str(),
                parsed.app.document_title.as_str(),
                parsed.app.hotkey_unavailable.as_str(),
                parsed.tray.tooltip.as_str(),
                parsed.tray.toggle.as_str(),
                parsed.tray.quit.as_str(),
                parsed.shortcuts.title.as_str(),
                parsed.shortcuts.global_toggle.as_str(),
                parsed.shortcuts.switch_mode.as_str(),
                parsed.shortcuts.copy_hide.as_str(),
                parsed.shortcuts.hide_window.as_str(),
                parsed.shortcuts.open_keybindings.as_str(),
                parsed.shortcuts.recording.as_str(),
                parsed.shortcuts.hint.as_str(),
                parsed.shortcuts.reset.as_str(),
                parsed.shortcuts.err_needs_modifier.as_str(),
                parsed.shortcuts.err_reserved.as_str(),
                parsed.shortcuts.err_conflict.as_str(),
                parsed.toolbar.mode_russian.as_str(),
                parsed.toolbar.mode_latin.as_str(),
                parsed.toolbar.map_label.as_str(),
                parsed.toolbar.keys_label.as_str(),
                parsed.editor.placeholder.as_str(),
                parsed.keyboard.shift.as_str(),
                parsed.keyboard.space.as_str(),
                parsed.keyboard.backspace.as_str(),
                parsed.footer.chars.other.as_str(),
                parsed.footer.words.other.as_str(),
                parsed.footer.stats.as_str(),
                parsed.footer.selected.as_str(),
                parsed.actions.to_cyrillic.as_str(),
                parsed.actions.to_latin.as_str(),
                parsed.actions.clear.as_str(),
                parsed.actions.undo_clear.as_str(),
                parsed.actions.copy.as_str(),
                parsed.actions.copied.as_str(),
                parsed.actions.copy_error.as_str(),
                parsed.menu.autostart.as_str(),
                parsed.menu.keybindings.as_str(),
                parsed.menu.about.as_str(),
                parsed.about.title.as_str(),
                parsed.about.description.as_str(),
                parsed.about.version_label.as_str(),
                parsed.about.stack_label.as_str(),
                parsed.about.stack_value.as_str(),
                parsed.about.license_label.as_str(),
                parsed.about.config_label.as_str(),
            ];
            for value in required_fields {
                assert_ne!(value.trim(), "");
            }
            if locale == LocaleCode::Ru {
                assert!(parsed
                    .footer
                    .chars
                    .one
                    .as_deref()
                    .is_some_and(|s| !s.is_empty()));
                assert!(parsed
                    .footer
                    .chars
                    .few
                    .as_deref()
                    .is_some_and(|s| !s.is_empty()));
                assert!(parsed
                    .footer
                    .chars
                    .many
                    .as_deref()
                    .is_some_and(|s| !s.is_empty()));
                assert!(parsed
                    .footer
                    .words
                    .one
                    .as_deref()
                    .is_some_and(|s| !s.is_empty()));
                assert!(parsed
                    .footer
                    .words
                    .few
                    .as_deref()
                    .is_some_and(|s| !s.is_empty()));
                assert!(parsed
                    .footer
                    .words
                    .many
                    .as_deref()
                    .is_some_and(|s| !s.is_empty()));
            }
        }
        Ok(())
    }

    #[test]
    fn english_stats_and_grouping() {
        assert_eq!(format_stats(LocaleCode::En, 1, 1), "1 character · 1 word");
        assert_eq!(
            format_stats(LocaleCode::En, 1234, 2),
            "1,234 characters · 2 words"
        );
        assert_eq!(format_stats(LocaleCode::En, 0, 0), "0 characters · 0 words");
    }

    #[test]
    fn hungarian_minimum_grouping_and_stats() {
        assert_eq!(format_number(LocaleCode::Hu, 1234), "1234");
        assert_eq!(format_number(LocaleCode::Hu, 12345), "12 345");
        assert_eq!(format_stats(LocaleCode::Hu, 5, 2), "5 karakter · 2 szó");
    }

    #[test]
    fn russian_three_way_plurals() {
        assert_eq!(format_stats(LocaleCode::Ru, 1, 1), "1 символ · 1 слово");
        assert_eq!(format_stats(LocaleCode::Ru, 2, 3), "2 символа · 3 слова");
        assert_eq!(format_stats(LocaleCode::Ru, 5, 5), "5 символов · 5 слов");
        assert_eq!(format_stats(LocaleCode::Ru, 21, 11), "21 символ · 11 слов");
        assert_eq!(
            format_stats(LocaleCode::Ru, 114, 25),
            "114 символов · 25 слов"
        );
        assert_eq!(format_number(LocaleCode::Ru, 1234), "1\u{00a0}234");
    }

    #[test]
    fn selection_formatting() {
        assert_eq!(format_selection(LocaleCode::En, 1200), "· 1,200 selected");
    }

    #[test]
    fn locale_cycling() {
        assert_eq!(LocaleCode::En.next(), LocaleCode::Hu);
        assert_eq!(LocaleCode::Hu.next(), LocaleCode::Ru);
        assert_eq!(LocaleCode::Ru.next(), LocaleCode::En);
        assert_eq!(LocaleCode::from_code("hu"), Some(LocaleCode::Hu));
        assert_eq!(LocaleCode::from_code("fr"), None);
    }
}
