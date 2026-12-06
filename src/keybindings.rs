//! Customizable keyboard shortcuts, validation, `iced` matching, and `global-hotkey` conversion.

use std::fmt;

use global_hotkey::hotkey::{Code as GlobalCode, HotKey, Modifiers as GlobalModifiers};
use iced::keyboard;
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

/// Configurable application shortcut actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutAction {
    /// Global show/hide toggle across all applications.
    GlobalToggle,
    /// Open or toggle the Keybindings modal inside Stroka.
    OpenKeybindings,
    /// Switch between Russian and Latin typing modes.
    SwitchMode,
    /// Copy buffer contents to clipboard and hide Stroka.
    CopyAndHide,
    /// Hide the Stroka window (or close an open overlay first).
    HideWindow,
}

/// Ordered list of all customizable shortcut actions shown in the Keybindings modal.
pub const ALL_SHORTCUT_ACTIONS: [ShortcutAction; 5] = [
    ShortcutAction::GlobalToggle,
    ShortcutAction::SwitchMode,
    ShortcutAction::CopyAndHide,
    ShortcutAction::HideWindow,
    ShortcutAction::OpenKeybindings,
];

impl ShortcutAction {
    const fn json_key(self) -> &'static str {
        match self {
            Self::GlobalToggle => "globalToggle",
            Self::OpenKeybindings => "openKeybindings",
            Self::SwitchMode => "switchMode",
            Self::CopyAndHide => "copyAndHide",
            Self::HideWindow => "hideWindow",
        }
    }
}

/// Supported non-modifier trigger keys for global and in-app bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BindingKey {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    #[default]
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Enter,
    Escape,
    Space,
    Tab,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Minus,
    Equal,
    BracketLeft,
    BracketRight,
    Backslash,
    Semicolon,
    Quote,
    Backquote,
    Comma,
    Period,
    Slash,
}

struct KeySpec {
    key: BindingKey,
    id: &'static str,
    aliases: &'static [&'static str],
    global_code: GlobalCode,
    iced_code: keyboard::key::Code,
    iced_named: Option<keyboard::key::Named>,
    latin_char: Option<&'static str>,
    allows_bare: bool,
}

macro_rules! alpha_spec {
    ($variant:ident, $id:literal, $gcode:ident, $icode:ident, $ch:literal) => {
        KeySpec {
            key: BindingKey::$variant,
            id: $id,
            aliases: &[],
            global_code: GlobalCode::$gcode,
            iced_code: keyboard::key::Code::$icode,
            iced_named: None,
            latin_char: Some($ch),
            allows_bare: false,
        }
    };
}

macro_rules! fn_spec {
    ($variant:ident, $id:literal) => {
        KeySpec {
            key: BindingKey::$variant,
            id: $id,
            aliases: &[],
            global_code: GlobalCode::$variant,
            iced_code: keyboard::key::Code::$variant,
            iced_named: Some(keyboard::key::Named::$variant),
            latin_char: None,
            allows_bare: true,
        }
    };
}

const KEY_SPECS: &[KeySpec] = &[
    alpha_spec!(A, "A", KeyA, KeyA, "a"),
    alpha_spec!(B, "B", KeyB, KeyB, "b"),
    alpha_spec!(C, "C", KeyC, KeyC, "c"),
    alpha_spec!(D, "D", KeyD, KeyD, "d"),
    alpha_spec!(E, "E", KeyE, KeyE, "e"),
    alpha_spec!(F, "F", KeyF, KeyF, "f"),
    alpha_spec!(G, "G", KeyG, KeyG, "g"),
    alpha_spec!(H, "H", KeyH, KeyH, "h"),
    alpha_spec!(I, "I", KeyI, KeyI, "i"),
    alpha_spec!(J, "J", KeyJ, KeyJ, "j"),
    alpha_spec!(K, "K", KeyK, KeyK, "k"),
    alpha_spec!(L, "L", KeyL, KeyL, "l"),
    alpha_spec!(M, "M", KeyM, KeyM, "m"),
    alpha_spec!(N, "N", KeyN, KeyN, "n"),
    alpha_spec!(O, "O", KeyO, KeyO, "o"),
    alpha_spec!(P, "P", KeyP, KeyP, "p"),
    alpha_spec!(Q, "Q", KeyQ, KeyQ, "q"),
    alpha_spec!(R, "R", KeyR, KeyR, "r"),
    alpha_spec!(S, "S", KeyS, KeyS, "s"),
    alpha_spec!(T, "T", KeyT, KeyT, "t"),
    alpha_spec!(U, "U", KeyU, KeyU, "u"),
    alpha_spec!(V, "V", KeyV, KeyV, "v"),
    alpha_spec!(W, "W", KeyW, KeyW, "w"),
    alpha_spec!(X, "X", KeyX, KeyX, "x"),
    alpha_spec!(Y, "Y", KeyY, KeyY, "y"),
    alpha_spec!(Z, "Z", KeyZ, KeyZ, "z"),
    alpha_spec!(Digit0, "0", Digit0, Digit0, "0"),
    alpha_spec!(Digit1, "1", Digit1, Digit1, "1"),
    alpha_spec!(Digit2, "2", Digit2, Digit2, "2"),
    alpha_spec!(Digit3, "3", Digit3, Digit3, "3"),
    alpha_spec!(Digit4, "4", Digit4, Digit4, "4"),
    alpha_spec!(Digit5, "5", Digit5, Digit5, "5"),
    alpha_spec!(Digit6, "6", Digit6, Digit6, "6"),
    alpha_spec!(Digit7, "7", Digit7, Digit7, "7"),
    alpha_spec!(Digit8, "8", Digit8, Digit8, "8"),
    alpha_spec!(Digit9, "9", Digit9, Digit9, "9"),
    fn_spec!(F1, "F1"),
    fn_spec!(F2, "F2"),
    fn_spec!(F3, "F3"),
    fn_spec!(F4, "F4"),
    fn_spec!(F5, "F5"),
    fn_spec!(F6, "F6"),
    fn_spec!(F7, "F7"),
    fn_spec!(F8, "F8"),
    fn_spec!(F9, "F9"),
    fn_spec!(F10, "F10"),
    fn_spec!(F11, "F11"),
    fn_spec!(F12, "F12"),
    KeySpec {
        key: BindingKey::Enter,
        id: "Enter",
        aliases: &["return"],
        global_code: GlobalCode::Enter,
        iced_code: keyboard::key::Code::Enter,
        iced_named: Some(keyboard::key::Named::Enter),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Escape,
        id: "Esc",
        aliases: &["escape"],
        global_code: GlobalCode::Escape,
        iced_code: keyboard::key::Code::Escape,
        iced_named: Some(keyboard::key::Named::Escape),
        latin_char: None,
        allows_bare: true,
    },
    KeySpec {
        key: BindingKey::Space,
        id: "Space",
        aliases: &["spacebar", " "],
        global_code: GlobalCode::Space,
        iced_code: keyboard::key::Code::Space,
        iced_named: Some(keyboard::key::Named::Space),
        latin_char: Some(" "),
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Tab,
        id: "Tab",
        aliases: &[],
        global_code: GlobalCode::Tab,
        iced_code: keyboard::key::Code::Tab,
        iced_named: Some(keyboard::key::Named::Tab),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Backspace,
        id: "Backspace",
        aliases: &[],
        global_code: GlobalCode::Backspace,
        iced_code: keyboard::key::Code::Backspace,
        iced_named: Some(keyboard::key::Named::Backspace),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Delete,
        id: "Del",
        aliases: &["delete"],
        global_code: GlobalCode::Delete,
        iced_code: keyboard::key::Code::Delete,
        iced_named: Some(keyboard::key::Named::Delete),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Insert,
        id: "Ins",
        aliases: &["insert"],
        global_code: GlobalCode::Insert,
        iced_code: keyboard::key::Code::Insert,
        iced_named: Some(keyboard::key::Named::Insert),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Home,
        id: "Home",
        aliases: &[],
        global_code: GlobalCode::Home,
        iced_code: keyboard::key::Code::Home,
        iced_named: Some(keyboard::key::Named::Home),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::End,
        id: "End",
        aliases: &[],
        global_code: GlobalCode::End,
        iced_code: keyboard::key::Code::End,
        iced_named: Some(keyboard::key::Named::End),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::PageUp,
        id: "PgUp",
        aliases: &["pageup"],
        global_code: GlobalCode::PageUp,
        iced_code: keyboard::key::Code::PageUp,
        iced_named: Some(keyboard::key::Named::PageUp),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::PageDown,
        id: "PgDn",
        aliases: &["pagedown"],
        global_code: GlobalCode::PageDown,
        iced_code: keyboard::key::Code::PageDown,
        iced_named: Some(keyboard::key::Named::PageDown),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::ArrowUp,
        id: "Up",
        aliases: &["arrowup"],
        global_code: GlobalCode::ArrowUp,
        iced_code: keyboard::key::Code::ArrowUp,
        iced_named: Some(keyboard::key::Named::ArrowUp),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::ArrowDown,
        id: "Down",
        aliases: &["arrowdown"],
        global_code: GlobalCode::ArrowDown,
        iced_code: keyboard::key::Code::ArrowDown,
        iced_named: Some(keyboard::key::Named::ArrowDown),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::ArrowLeft,
        id: "Left",
        aliases: &["arrowleft"],
        global_code: GlobalCode::ArrowLeft,
        iced_code: keyboard::key::Code::ArrowLeft,
        iced_named: Some(keyboard::key::Named::ArrowLeft),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::ArrowRight,
        id: "Right",
        aliases: &["arrowright"],
        global_code: GlobalCode::ArrowRight,
        iced_code: keyboard::key::Code::ArrowRight,
        iced_named: Some(keyboard::key::Named::ArrowRight),
        latin_char: None,
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Minus,
        id: "-",
        aliases: &["minus"],
        global_code: GlobalCode::Minus,
        iced_code: keyboard::key::Code::Minus,
        iced_named: None,
        latin_char: Some("-"),
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Equal,
        id: "=",
        aliases: &["equal"],
        global_code: GlobalCode::Equal,
        iced_code: keyboard::key::Code::Equal,
        iced_named: None,
        latin_char: Some("="),
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::BracketLeft,
        id: "[",
        aliases: &["bracketleft"],
        global_code: GlobalCode::BracketLeft,
        iced_code: keyboard::key::Code::BracketLeft,
        iced_named: None,
        latin_char: Some("["),
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::BracketRight,
        id: "]",
        aliases: &["bracketright"],
        global_code: GlobalCode::BracketRight,
        iced_code: keyboard::key::Code::BracketRight,
        iced_named: None,
        latin_char: Some("]"),
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Backslash,
        id: "\\",
        aliases: &["backslash"],
        global_code: GlobalCode::Backslash,
        iced_code: keyboard::key::Code::Backslash,
        iced_named: None,
        latin_char: Some("\\"),
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Semicolon,
        id: ";",
        aliases: &["semicolon"],
        global_code: GlobalCode::Semicolon,
        iced_code: keyboard::key::Code::Semicolon,
        iced_named: None,
        latin_char: Some(";"),
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Quote,
        id: "'",
        aliases: &["quote"],
        global_code: GlobalCode::Quote,
        iced_code: keyboard::key::Code::Quote,
        iced_named: None,
        latin_char: Some("'"),
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Backquote,
        id: "`",
        aliases: &["backquote"],
        global_code: GlobalCode::Backquote,
        iced_code: keyboard::key::Code::Backquote,
        iced_named: None,
        latin_char: Some("`"),
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Comma,
        id: ",",
        aliases: &["comma"],
        global_code: GlobalCode::Comma,
        iced_code: keyboard::key::Code::Comma,
        iced_named: None,
        latin_char: Some(","),
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Period,
        id: ".",
        aliases: &["period"],
        global_code: GlobalCode::Period,
        iced_code: keyboard::key::Code::Period,
        iced_named: None,
        latin_char: Some("."),
        allows_bare: false,
    },
    KeySpec {
        key: BindingKey::Slash,
        id: "/",
        aliases: &["slash"],
        global_code: GlobalCode::Slash,
        iced_code: keyboard::key::Code::Slash,
        iced_named: None,
        latin_char: Some("/"),
        allows_bare: false,
    },
];

impl BindingKey {
    fn spec(self) -> &'static KeySpec {
        KEY_SPECS
            .iter()
            .find(|s| s.key == self)
            .unwrap_or(&KEY_SPECS[0])
    }

    /// Canonical string label used in UI badges and serialized preferences.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.spec().id
    }

    /// Parses a key token (canonical label or alias, case-insensitive).
    #[must_use]
    pub fn from_token(token: &str) -> Option<Self> {
        let lower = token.trim().to_ascii_lowercase();
        KEY_SPECS.iter().find_map(|s| {
            if s.id.to_ascii_lowercase() == lower || s.aliases.iter().any(|a| *a == lower) {
                Some(s.key)
            } else {
                None
            }
        })
    }

    /// Maps an `iced` logical + physical key pair to a supported `BindingKey`.
    /// Returns `None` for pure modifier keys (`Ctrl`, `Shift`, `Alt`, `Super`) or unsupported keys.
    #[must_use]
    pub fn from_iced(key: &keyboard::Key, physical: keyboard::key::Physical) -> Option<Self> {
        if let keyboard::Key::Named(named) = key.as_ref() {
            return KEY_SPECS
                .iter()
                .find(|s| s.iced_named == Some(named))
                .map(|s| s.key);
        }

        if let keyboard::key::Physical::Code(code) = physical {
            if let Some(found) = KEY_SPECS.iter().find(|s| s.iced_code == code) {
                return Some(found.key);
            }
        }

        if let Some(ch) = key.to_latin(physical) {
            let lower = ch.to_ascii_lowercase();
            return KEY_SPECS
                .iter()
                .find(|s| s.latin_char.is_some_and(|lit| lit.starts_with(lower)))
                .map(|s| s.key);
        }

        None
    }

    fn matches_iced(self, key: &keyboard::Key, physical: keyboard::key::Physical) -> bool {
        let spec = self.spec();
        if let Some(expected_named) = spec.iced_named {
            return matches!(key.as_ref(), keyboard::Key::Named(n) if n == expected_named);
        }
        if matches!(physical, keyboard::key::Physical::Code(code) if code == spec.iced_code) {
            return true;
        }
        if let (Some(expected_char), Some(actual_char)) = (spec.latin_char, key.to_latin(physical))
        {
            return expected_char
                .chars()
                .next()
                .is_some_and(|ec| ec == actual_char.to_ascii_lowercase());
        }
        false
    }
}

/// Complete keybinding combination (`Ctrl`/`Alt`/`Shift`/`Super` + trigger key).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct ShortcutBinding {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
    pub key: BindingKey,
}

impl Default for ShortcutBinding {
    fn default() -> Self {
        Self {
            ctrl: true,
            alt: true,
            shift: false,
            super_key: false,
            key: BindingKey::T,
        }
    }
}

impl fmt::Display for ShortcutBinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format())
    }
}

impl Serialize for ShortcutBinding {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.format())
    }
}

impl<'de> Deserialize<'de> for ShortcutBinding {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).ok_or_else(|| de::Error::custom(format!("invalid keybinding: {raw}")))
    }
}

impl ShortcutBinding {
    /// Parses a human-readable binding like `"Ctrl+Alt+T"`, `"F2"`, or `"Ctrl+Shift+Enter"`.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }

        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut super_key = false;
        let mut trigger: Option<BindingKey> = None;

        for part in trimmed.split('+') {
            let tok = part.trim();
            if tok.is_empty() {
                return None;
            }
            match tok.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" | "option" => alt = true,
                "shift" => shift = true,
                "super" | "meta" | "win" | "cmd" | "command" => super_key = true,
                _ => {
                    if trigger.is_some() {
                        return None;
                    }
                    trigger = BindingKey::from_token(tok);
                    trigger?;
                }
            }
        }

        trigger.map(|key| Self {
            ctrl,
            alt,
            shift,
            super_key,
            key,
        })
    }

    /// Formats the binding in canonical UI form (e.g. `"Ctrl+Alt+T"`).
    #[must_use]
    pub fn format(self) -> String {
        let mut parts = Vec::with_capacity(5);
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.super_key {
            parts.push(if cfg!(target_os = "macos") {
                "Cmd"
            } else {
                "Super"
            });
        }
        parts.push(self.key.as_str());
        parts.join("+")
    }

    /// Captures a candidate binding from an `iced` keyboard event, ignoring standalone modifier presses.
    #[must_use]
    pub fn from_iced_event(
        key: &keyboard::Key,
        physical: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
    ) -> Option<Self> {
        let trigger = BindingKey::from_iced(key, physical)?;
        let (ctrl, super_key) = normalized_primary_mods(modifiers);
        Some(Self {
            ctrl,
            alt: modifiers.alt(),
            shift: modifiers.shift(),
            super_key,
            key: trigger,
        })
    }

    /// Returns `true` if `event` matches this exact combination.
    #[must_use]
    pub fn matches_iced(
        self,
        key: &keyboard::Key,
        physical: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
    ) -> bool {
        let (ctrl, super_key) = normalized_primary_mods(modifiers);
        self.ctrl == ctrl
            && self.alt == modifiers.alt()
            && self.shift == modifiers.shift()
            && self.super_key == super_key
            && self.key.matches_iced(key, physical)
    }

    /// Converts to a `global_hotkey::hotkey::HotKey` for system-wide registration.
    #[must_use]
    pub fn to_global_hotkey(self) -> HotKey {
        let mut mods = GlobalModifiers::empty();
        if self.ctrl {
            mods |= GlobalModifiers::CONTROL;
        }
        if self.alt {
            mods |= GlobalModifiers::ALT;
        }
        if self.shift {
            mods |= GlobalModifiers::SHIFT;
        }
        if self.super_key {
            mods |= GlobalModifiers::META;
        }
        HotKey::new(
            (!mods.is_empty()).then_some(mods),
            self.key.spec().global_code,
        )
    }

    const fn has_non_shift_modifier(self) -> bool {
        self.ctrl || self.alt || self.super_key
    }

    const fn is_editor_reserved(self) -> bool {
        self.ctrl
            && !self.alt
            && !self.super_key
            && matches!(
                self.key,
                BindingKey::A
                    | BindingKey::C
                    | BindingKey::V
                    | BindingKey::X
                    | BindingKey::Y
                    | BindingKey::Z
            )
    }
}

fn normalized_primary_mods(modifiers: keyboard::Modifiers) -> (bool, bool) {
    #[cfg(target_os = "macos")]
    {
        (modifiers.control(), modifiers.logo())
    }
    #[cfg(not(target_os = "macos"))]
    {
        (modifiers.control() || modifiers.command(), modifiers.logo())
    }
}

/// Validation failure returned when recording a new shortcut binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingError {
    /// Printable/navigation keys require a modifier (`Ctrl`/`Alt`/`Super`) or a function key (`F1`–`F12`).
    NeedsModifier,
    /// Preserved standard clipboard/selection/undo editor commands (`Ctrl+C`, `Ctrl+V`, `Ctrl+X`, `Ctrl+A`, `Ctrl+Z`, `Ctrl+Y`).
    ReservedEditor,
    /// Another Stroka action is already assigned to this combination.
    Conflict(ShortcutAction),
}

/// Complete customizable shortcut map persisted in `prefs.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KeybindingsConfig {
    pub global_toggle: ShortcutBinding,
    pub open_keybindings: ShortcutBinding,
    pub switch_mode: ShortcutBinding,
    pub copy_and_hide: ShortcutBinding,
    pub hide_window: ShortcutBinding,
}

impl Default for KeybindingsConfig {
    fn default() -> Self {
        Self {
            global_toggle: ShortcutBinding {
                ctrl: true,
                alt: true,
                shift: false,
                super_key: false,
                key: BindingKey::T,
            },
            open_keybindings: ShortcutBinding {
                ctrl: false,
                alt: false,
                shift: false,
                super_key: false,
                key: BindingKey::F1,
            },
            switch_mode: ShortcutBinding {
                ctrl: false,
                alt: false,
                shift: false,
                super_key: false,
                key: BindingKey::F2,
            },
            copy_and_hide: ShortcutBinding {
                ctrl: true,
                alt: false,
                shift: false,
                super_key: false,
                key: BindingKey::Enter,
            },
            hide_window: ShortcutBinding {
                ctrl: false,
                alt: false,
                shift: false,
                super_key: false,
                key: BindingKey::Escape,
            },
        }
    }
}

impl KeybindingsConfig {
    /// Returns the active binding for `action`.
    #[must_use]
    pub const fn get(&self, action: ShortcutAction) -> ShortcutBinding {
        match action {
            ShortcutAction::GlobalToggle => self.global_toggle,
            ShortcutAction::OpenKeybindings => self.open_keybindings,
            ShortcutAction::SwitchMode => self.switch_mode,
            ShortcutAction::CopyAndHide => self.copy_and_hide,
            ShortcutAction::HideWindow => self.hide_window,
        }
    }

    /// Updates `action` to `binding`.
    pub const fn set(&mut self, action: ShortcutAction, binding: ShortcutBinding) {
        match action {
            ShortcutAction::GlobalToggle => self.global_toggle = binding,
            ShortcutAction::OpenKeybindings => self.open_keybindings = binding,
            ShortcutAction::SwitchMode => self.switch_mode = binding,
            ShortcutAction::CopyAndHide => self.copy_and_hide = binding,
            ShortcutAction::HideWindow => self.hide_window = binding,
        }
    }

    /// Validates whether `candidate` can safely be bound to `action`.
    ///
    /// # Errors
    ///
    /// Returns [`BindingError`] if the shortcut would break editor typing, collide with standard
    /// clipboard/undo shortcuts, or duplicate another Stroka action.
    pub fn validate_candidate(
        &self,
        action: ShortcutAction,
        candidate: ShortcutBinding,
    ) -> Result<(), BindingError> {
        if !candidate.has_non_shift_modifier() && !candidate.key.spec().allows_bare {
            return Err(BindingError::NeedsModifier);
        }
        if action != ShortcutAction::GlobalToggle && candidate.is_editor_reserved() {
            return Err(BindingError::ReservedEditor);
        }
        for other in ALL_SHORTCUT_ACTIONS {
            if other != action && self.get(other) == candidate {
                return Err(BindingError::Conflict(other));
            }
        }
        Ok(())
    }

    /// Matches an in-app key press against configured in-window actions (`GlobalToggle` excluded).
    #[must_use]
    pub fn match_in_app(
        &self,
        key: &keyboard::Key,
        physical: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
    ) -> Option<ShortcutAction> {
        [
            ShortcutAction::OpenKeybindings,
            ShortcutAction::SwitchMode,
            ShortcutAction::CopyAndHide,
            ShortcutAction::HideWindow,
        ]
        .into_iter()
        .find(|&action| self.get(action).matches_iced(key, physical, modifiers))
    }

    /// Returns `true` when `text_editor` must yield this key press to `StrokaApp`
    /// (custom in-app shortcuts plus `Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y` history).
    #[must_use]
    pub fn blocks_editor_key(
        &self,
        key: &keyboard::Key,
        physical: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
    ) -> bool {
        self.match_in_app(key, physical, modifiers).is_some()
            || is_undo_redo_shortcut(key, physical, modifiers)
    }

    /// Merges valid fields from a partial JSON `"keybindings"` object, leaving invalid fields at their current values.
    pub fn merge_json_map(&mut self, map: &serde_json::Map<String, serde_json::Value>) {
        for action in ALL_SHORTCUT_ACTIONS {
            if let Some(binding) = map
                .get(action.json_key())
                .and_then(serde_json::Value::as_str)
                .and_then(ShortcutBinding::parse)
            {
                self.set(action, binding);
            }
        }
    }
}

/// Fast pre-filter for `iced` window-level keyboard listeners matching only events that could
/// satisfy any valid app shortcut (modifiers held, function keys `F1`–`F12`, or `Escape`).
#[must_use]
pub fn is_potential_shortcut(
    key: &keyboard::Key,
    physical: keyboard::key::Physical,
    modifiers: keyboard::Modifiers,
) -> bool {
    modifiers.control()
        || modifiers.command()
        || modifiers.alt()
        || modifiers.logo()
        || BindingKey::from_iced(key, physical).is_some_and(|k| k.spec().allows_bare)
}

/// Returns `true` for standard editor history shortcuts handled by `StrokaApp` (`Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y`).
#[must_use]
pub fn is_undo_redo_shortcut(
    key: &keyboard::Key,
    physical: keyboard::key::Physical,
    modifiers: keyboard::Modifiers,
) -> bool {
    let (ctrl, super_key) = normalized_primary_mods(modifiers);
    ctrl && !modifiers.alt()
        && !super_key
        && (BindingKey::Z.matches_iced(key, physical) || BindingKey::Y.matches_iced(key, physical))
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), &'static str>;

    #[test]
    fn parses_and_formats_roundtrip_bindings() -> TestResult {
        let b = ShortcutBinding::parse("ctrl + shift + return").ok_or("parse ctrl+shift+return")?;
        assert_eq!(b.format(), "Ctrl+Shift+Enter");
        assert!(b.ctrl && b.shift && !b.alt);
        assert_eq!(b.key, BindingKey::Enter);

        let f2 = ShortcutBinding::parse("f2").ok_or("parse f2")?;
        assert_eq!(f2.format(), "F2");
        assert_eq!(ShortcutBinding::parse(""), None);
        assert_eq!(ShortcutBinding::parse("Ctrl+Alt"), None);
        Ok(())
    }

    #[test]
    fn validates_conflicts_reserved_and_bare_keys() -> TestResult {
        let cfg = KeybindingsConfig::default();

        // Bare printable key rejected so typing stays intact.
        let bare_t = ShortcutBinding::parse("T").ok_or("parse T")?;
        assert_eq!(
            cfg.validate_candidate(ShortcutAction::SwitchMode, bare_t),
            Err(BindingError::NeedsModifier)
        );

        // Bare F6 or Ctrl+K allowed.
        let f6 = ShortcutBinding::parse("F6").ok_or("parse F6")?;
        assert_eq!(
            cfg.validate_candidate(ShortcutAction::SwitchMode, f6),
            Ok(())
        );
        let ctrl_k = ShortcutBinding::parse("Ctrl+K").ok_or("parse Ctrl+K")?;
        assert_eq!(
            cfg.validate_candidate(ShortcutAction::CopyAndHide, ctrl_k),
            Ok(())
        );

        // Clipboard/undo reserved inside app.
        let ctrl_c = ShortcutBinding::parse("Ctrl+C").ok_or("parse Ctrl+C")?;
        assert_eq!(
            cfg.validate_candidate(ShortcutAction::CopyAndHide, ctrl_c),
            Err(BindingError::ReservedEditor)
        );

        // Conflict with another action rejected.
        assert_eq!(
            cfg.validate_candidate(ShortcutAction::SwitchMode, cfg.copy_and_hide),
            Err(BindingError::Conflict(ShortcutAction::CopyAndHide))
        );
        Ok(())
    }

    #[test]
    fn matches_russian_physical_key_and_blocks_editor_dynamically() -> TestResult {
        let cfg = KeybindingsConfig {
            copy_and_hide: ShortcutBinding::parse("Ctrl+K").ok_or("parse Ctrl+K")?,
            ..KeybindingsConfig::default()
        };

        // Pressing Cyrillic 'л' (physical KeyK) with Ctrl matches Ctrl+K.
        let cyr_k = keyboard::Key::Character("л".into());
        let phys_k = keyboard::key::Physical::Code(keyboard::key::Code::KeyK);
        assert_eq!(
            cfg.match_in_app(&cyr_k, phys_k, keyboard::Modifiers::CTRL),
            Some(ShortcutAction::CopyAndHide)
        );
        assert!(cfg.blocks_editor_key(&cyr_k, phys_k, keyboard::Modifiers::CTRL));

        // Old Ctrl+Enter is no longer intercepted when rebound.
        let enter = keyboard::Key::Named(keyboard::key::Named::Enter);
        let phys_enter = keyboard::key::Physical::Code(keyboard::key::Code::Enter);
        assert!(!cfg.blocks_editor_key(&enter, phys_enter, keyboard::Modifiers::CTRL));

        // Potential shortcut pre-filter admits bare F2 / Escape and modified combos, not bare letters.
        let f2 = keyboard::Key::Named(keyboard::key::Named::F2);
        let phys_f2 = keyboard::key::Physical::Code(keyboard::key::Code::F2);
        assert!(is_potential_shortcut(
            &f2,
            phys_f2,
            keyboard::Modifiers::empty()
        ));
        assert!(!is_potential_shortcut(
            &cyr_k,
            phys_k,
            keyboard::Modifiers::empty()
        ));
        assert!(is_potential_shortcut(
            &cyr_k,
            phys_k,
            keyboard::Modifiers::ALT
        ));
        Ok(())
    }

    #[test]
    fn converts_to_global_hotkey() {
        let cfg = KeybindingsConfig::default();
        let hk = cfg.global_toggle.to_global_hotkey();
        assert_eq!(hk.key, GlobalCode::KeyT);
        assert_eq!(hk.mods, GlobalModifiers::CONTROL | GlobalModifiers::ALT);
    }
}
