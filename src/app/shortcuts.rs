//! Shortcut recording modal state machine (`recording` + `binding_error` invariant).

use iced::keyboard;

use crate::desktop::DesktopController;
use crate::i18n::dict;
use crate::keybindings::{BindingError, KeybindingsConfig, ShortcutAction, ShortcutBinding};
use crate::logger;
use crate::prefs::AppPrefs;

/// Encapsulates active shortcut recording and its associated validation error banner.
#[derive(Debug, Default)]
pub struct ShortcutRecorder {
    recording: Option<ShortcutAction>,
    error: Option<String>,
}

impl ShortcutRecorder {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            recording: None,
            error: None,
        }
    }

    #[must_use]
    pub const fn recording(&self) -> Option<ShortcutAction> {
        self.recording
    }

    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    #[must_use]
    pub const fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    pub fn start(&mut self, action: ShortcutAction) {
        self.recording = Some(action);
        self.error = None;
    }

    pub fn clear(&mut self) {
        self.recording = None;
        self.error = None;
    }

    /// Processes a captured key press while recording. Returns `true` when `prefs.keybindings`
    /// changed and should be persisted to disk.
    pub fn capture(
        &mut self,
        key: &keyboard::Key,
        physical_key: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
        prefs: &mut AppPrefs,
        desktop: Option<&mut DesktopController>,
    ) -> bool {
        let Some(action) = self.recording else {
            return false;
        };

        // Escape cancels recording without clobbering the active binding.
        if matches!(
            key.as_ref(),
            keyboard::Key::Named(keyboard::key::Named::Escape)
        ) && !modifiers.control()
            && !modifiers.alt()
            && !modifiers.shift()
            && !modifiers.logo()
        {
            logger::debug("shortcut", "Cancelled shortcut recording via Escape");
            self.clear();
            return false;
        }

        let Some(candidate) = ShortcutBinding::from_iced_event(key, physical_key, modifiers) else {
            return false;
        };

        if let Err(err) = prefs.keybindings.validate_candidate(action, candidate) {
            logger::warn(
                "shortcut",
                &format!(
                    "Rejected shortcut {} for {action:?}: {err:?}",
                    candidate.format()
                ),
            );
            let strings = dict(prefs.locale);
            self.error = Some(match err {
                BindingError::NeedsModifier => strings.shortcuts.err_needs_modifier.clone(),
                BindingError::ReservedEditor => strings.shortcuts.err_reserved.clone(),
                BindingError::Conflict(_) => strings.shortcuts.err_conflict.clone(),
            });
            return false;
        }

        if action == ShortcutAction::GlobalToggle {
            if let Some(desktop) = desktop {
                if let Err(err_msg) = desktop.rebind_global_hotkey(candidate, prefs.locale) {
                    self.error = Some(err_msg);
                    self.recording = None;
                    return false;
                }
            }
        }

        prefs.keybindings.set(action, candidate);
        logger::info(
            "shortcut",
            &format!("Rebound {action:?} to {}", candidate.format()),
        );
        self.clear();
        true
    }

    /// Restores default keybindings and updates the OS global hotkey if a live desktop controller exists.
    pub fn reset(&mut self, prefs: &mut AppPrefs, desktop: Option<&mut DesktopController>) {
        let defaults = KeybindingsConfig::default();
        self.recording = None;

        if let Some(desktop) = desktop {
            if let Err(err_msg) = desktop.rebind_global_hotkey(defaults.global_toggle, prefs.locale)
            {
                self.error = Some(err_msg);
            } else {
                self.error = None;
            }
        } else {
            self.error = None;
        }

        prefs.keybindings = defaults;
        logger::info("shortcut", "Reset keybindings to defaults");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorder_validates_cancels_rebinds_and_resets() {
        let mut recorder = ShortcutRecorder::new();
        let mut prefs = AppPrefs::default();

        recorder.start(ShortcutAction::CopyAndHide);
        assert_eq!(recorder.recording(), Some(ShortcutAction::CopyAndHide));

        // Esc cancels recording without modifying binding.
        let esc = keyboard::Key::Named(keyboard::key::Named::Escape);
        let phys_esc = keyboard::key::Physical::Code(keyboard::key::Code::Escape);
        assert!(!recorder.capture(
            &esc,
            phys_esc,
            keyboard::Modifiers::empty(),
            &mut prefs,
            None
        ));
        assert_eq!(recorder.recording(), None);
        assert_eq!(
            prefs.keybindings.copy_and_hide,
            KeybindingsConfig::default().copy_and_hide
        );

        // Bare letter rejected while keeping recording active.
        recorder.start(ShortcutAction::CopyAndHide);
        let key_k = keyboard::Key::Character("k".into());
        let phys_k = keyboard::key::Physical::Code(keyboard::key::Code::KeyK);
        assert!(!recorder.capture(
            &key_k,
            phys_k,
            keyboard::Modifiers::empty(),
            &mut prefs,
            None
        ));
        assert_eq!(recorder.recording(), Some(ShortcutAction::CopyAndHide));
        assert!(recorder.error().is_some());

        // Valid Ctrl+K succeeds and clears recording & error.
        assert!(recorder.capture(&key_k, phys_k, keyboard::Modifiers::CTRL, &mut prefs, None));
        assert_eq!(recorder.recording(), None);
        assert_eq!(recorder.error(), None);
        assert_eq!(prefs.keybindings.copy_and_hide.format(), "Ctrl+K");

        recorder.reset(&mut prefs, None);
        assert_eq!(prefs.keybindings, KeybindingsConfig::default());
    }
}
