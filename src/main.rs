//! Pure-Rust desktop entrypoint for Stroka · Строка powered by `iced` + `tiny-skia`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use iced::widget::{operation, scrollable};
use iced::{event, keyboard, mouse, window, Element, Point, Size, Subscription, Task, Theme};

use stroka::autostart;
use stroka::desktop::{
    copy_to_clipboard, desktop_event_subscription, dispatch_desktop_event, load_window_icon,
    DesktopController, DesktopEvent,
};
use stroka::editor_bridge::EditorState;
use stroka::i18n::dict;
use stroka::keybindings::{
    is_potential_shortcut, is_undo_redo_shortcut, BindingError, BindingKey, KeybindingsConfig,
    ShortcutAction, ShortcutBinding,
};
use stroka::logger;
use stroka::prefs::{config_dir, flush_prefs, load_prefs, AppPrefs, ThemeMode};
use stroka::single_instance::{acquire_single_instance, SingleInstanceStatus};
use stroka::theme::{load_palette, theme_watch_subscription, ThemePalette};
use stroka::ui::{self, ActiveOverlay, CopyFeedback, Message, ViewModel};

const DEFAULT_WINDOW_WIDTH: f32 = 600.0;
const DEFAULT_WINDOW_HEIGHT: f32 = 450.0;
const HISTORY_CAPACITY: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowVisibility {
    Visible,
    Minimized,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AutostartState {
    Enabled,
    Disabled,
    Updating { previous_enabled: bool },
}

impl AutostartState {
    const fn is_enabled(self) -> bool {
        match self {
            Self::Enabled => true,
            Self::Disabled => false,
            Self::Updating { previous_enabled } => previous_enabled,
        }
    }

    const fn is_pending(self) -> bool {
        matches!(self, Self::Updating { .. })
    }

    const fn from_bool(enabled: bool) -> Self {
        if enabled {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
enum TitlebarDragState {
    #[default]
    Idle,
    Pressed {
        origin: Option<Point>,
    },
}

struct StrokaApp {
    window_id: window::Id,
    editor_id: iced::widget::Id,
    editor_scroll_id: iced::widget::Id,
    visibility: WindowVisibility,
    window_size: Size,
    maximized: bool,
    maximized_check_pending: bool,
    prefs: AppPrefs,
    palette: ThemePalette,
    editor: EditorState,
    vk_shift_on: bool,
    copy_feedback: CopyFeedback,
    feedback_nonce: u64,
    overlay: ActiveOverlay,
    desktop: Option<DesktopController>,
    autostart: AutostartState,
    autostart_generation: u64,
    titlebar_drag: TitlebarDragState,
    titlebar_cursor: Option<Point>,
    recording_shortcut: Option<ShortcutAction>,
    binding_error: Option<String>,
}

impl StrokaApp {
    fn boot() -> (Self, Task<Message>) {
        if let Some(dir) = config_dir() {
            let log_dir = dir.join("logs");
            if let Some(log_path) = logger::init(log_dir) {
                logger::info(
                    "startup",
                    &format!("Stroka started; rotating log at {}", log_path.display()),
                );
            } else {
                eprintln!("[stroka] Failed to initialize rotating file logger");
            }
        } else {
            eprintln!("[stroka] Could not resolve config directory; file logging disabled");
        }

        let prefs = load_prefs();
        let theme_res = load_palette(prefs.theme);
        if theme_res.applied_tokens > 0 {
            logger::info(
                "theme",
                &format!(
                    "Applied {} custom theme token(s) at startup",
                    theme_res.applied_tokens
                ),
            );
        }
        let editor_id = iced::widget::Id::unique();
        let editor_scroll_id = iced::widget::Id::unique();
        let start_hidden = autostart::should_start_minimized(std::env::args());

        let level = if prefs.always_on_top {
            window::Level::AlwaysOnTop
        } else {
            window::Level::Normal
        };

        let min_size = ui::min_window_size(prefs.show_hints, prefs.show_keyboard);
        let initial_size = Size::new(
            DEFAULT_WINDOW_WIDTH.max(min_size.width),
            DEFAULT_WINDOW_HEIGHT.max(min_size.height),
        );

        #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
        let mut settings = window::Settings {
            size: initial_size,
            min_size: Some(min_size),
            position: window::Position::Centered,
            visible: !start_hidden,
            resizable: true,
            decorations: false,
            level,
            icon: load_window_icon(),
            exit_on_close_request: false,
            ..window::Settings::default()
        };

        #[cfg(target_os = "windows")]
        {
            settings.platform_specific.undecorated_shadow = true;
            settings.platform_specific.corner_preference =
                window::settings::platform::CornerPreference::Round;
        }

        let (window_id, open_task) = window::open(settings);

        let app = Self {
            window_id,
            editor_id: editor_id.clone(),
            editor_scroll_id,
            visibility: if start_hidden {
                WindowVisibility::Hidden
            } else {
                WindowVisibility::Visible
            },
            window_size: initial_size,
            maximized: false,
            maximized_check_pending: false,
            prefs,
            palette: theme_res.palette,
            editor: EditorState::new(HISTORY_CAPACITY),
            vk_shift_on: false,
            copy_feedback: CopyFeedback::None,
            feedback_nonce: 0,
            overlay: ActiveOverlay::None,
            desktop: None,
            autostart: AutostartState::Disabled,
            autostart_generation: 0,
            titlebar_drag: TitlebarDragState::Idle,
            titlebar_cursor: None,
            recording_shortcut: None,
            binding_error: None,
        };

        let open_mapped = open_task.map(Message::WindowOpened);
        let initial_autostart_check = check_autostart_task(0);
        if start_hidden {
            logger::info("startup", "Started minimized in tray (--minimized)");
            (app, Task::batch([open_mapped, initial_autostart_check]))
        } else {
            (
                app,
                Task::batch([
                    open_mapped,
                    operation::focus(editor_id),
                    initial_autostart_check,
                ]),
            )
        }
    }

    fn title(&self, _window: window::Id) -> String {
        dict(self.prefs.locale).app.document_title.clone()
    }

    fn theme(&self, _window: window::Id) -> Theme {
        match self.prefs.theme {
            ThemeMode::Dark => Theme::Dark,
            ThemeMode::Light => Theme::Light,
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened(_)
            | Message::WindowResized(..)
            | Message::MaximizedChecked(_)
            | Message::MinimizedChecked(_)
            | Message::ToggleCheckedMinimized(_)
            | Message::WindowCloseRequested(_)
            | Message::HideWindow
            | Message::MinimizeWindow
            | Message::ToggleMaximize
            | Message::TitlebarPressed
            | Message::TitlebarMoved(_)
            | Message::TitlebarReleased
            | Message::ResizeDrag(_)
            | Message::Desktop(_) => self.update_window_and_desktop(message),
            Message::ThemeFileChanged
            | Message::ToggleTheme
            | Message::ToggleAlwaysOnTop
            | Message::ToggleAutostart
            | Message::AutostartStatusLoaded(..)
            | Message::AutostartToggled(_)
            | Message::ToggleAppMenu
            | Message::OpenKeybindings
            | Message::OpenAbout
            | Message::ToggleLangMenu
            | Message::SelectLocale(_)
            | Message::CloseOverlays
            | Message::SetLiveMode(_)
            | Message::ToggleHints
            | Message::ToggleKeyboard => self.update_prefs_and_overlays(message),
            Message::ToggleShift
            | Message::FocusEditor
            | Message::EditorAction(_)
            | Message::InsertSnippet(_)
            | Message::VirtualBackspace
            | Message::ConvertToCyrillic
            | Message::ConvertToLatin
            | Message::ClearEditor
            | Message::UndoClear
            | Message::CopyText { .. }
            | Message::ClearCopyFeedback(_) => self.update_editor_action(message),
            Message::ShortcutKeyPressed {
                key,
                physical_key,
                modifiers,
            } => self.handle_shortcut_key(&key, physical_key, modifiers),
            Message::StartRebindShortcut(action) => {
                self.recording_shortcut = Some(action);
                self.binding_error = None;
                Task::none()
            }
            Message::CancelRebindShortcut => {
                self.recording_shortcut = None;
                self.binding_error = None;
                Task::none()
            }
            Message::CaptureShortcutKey {
                key,
                physical_key,
                modifiers,
            } => self.handle_capture_shortcut(&key, physical_key, modifiers),
            Message::ResetKeybindings => self.handle_reset_keybindings(),
            Message::Noop => Task::none(),
        }
    }

    fn update_editor_action(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleShift => {
                self.vk_shift_on = !self.vk_shift_on;
                operation::focus(self.editor_id.clone())
            }
            Message::FocusEditor => operation::focus(self.editor_id.clone()),
            Message::EditorAction(action) => {
                let is_edit = action.is_edit();
                self.editor
                    .handle_action(action, self.prefs.live_enabled, monotonic_millis());
                if is_edit {
                    self.follow_caret_bottom_task()
                } else {
                    Task::none()
                }
            }
            Message::InsertSnippet(snippet) => {
                self.editor.insert_snippet(&snippet);
                Task::batch([
                    operation::focus(self.editor_id.clone()),
                    self.follow_caret_bottom_task(),
                ])
            }
            Message::VirtualBackspace => {
                self.editor.virtual_backspace();
                Task::batch([
                    operation::focus(self.editor_id.clone()),
                    self.follow_caret_bottom_task(),
                ])
            }
            Message::ConvertToCyrillic => {
                self.editor.to_cyrillic();
                Task::batch([
                    operation::focus(self.editor_id.clone()),
                    self.follow_caret_bottom_task(),
                ])
            }
            Message::ConvertToLatin => {
                self.editor.to_latin();
                Task::batch([
                    operation::focus(self.editor_id.clone()),
                    self.follow_caret_bottom_task(),
                ])
            }
            Message::ClearEditor => {
                self.editor.clear();
                Task::batch([
                    operation::focus(self.editor_id.clone()),
                    operation::snap_to(
                        self.editor_scroll_id.clone(),
                        scrollable::RelativeOffset::START,
                    ),
                ])
            }
            Message::UndoClear => {
                self.editor.undo_clear();
                operation::focus(self.editor_id.clone())
            }
            Message::CopyText { hide_after } => self.handle_copy(hide_after),
            Message::ClearCopyFeedback(nonce) => {
                if nonce == self.feedback_nonce {
                    self.copy_feedback = CopyFeedback::None;
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn update_window_and_desktop(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened(_id) => {
                if self.desktop.is_none() {
                    let controller = DesktopController::initialize(
                        self.prefs.locale,
                        self.prefs.keybindings.global_toggle,
                    );
                    self.desktop = Some(controller);
                }
                if self.visibility == WindowVisibility::Visible {
                    operation::focus(self.editor_id.clone())
                } else {
                    Task::none()
                }
            }
            Message::WindowResized(id, size) => {
                let valid_size = size.width > 0.0 && size.height > 0.0;
                if valid_size {
                    self.window_size = size;
                }
                let mut tasks = Vec::new();
                if self.visibility == WindowVisibility::Minimized {
                    tasks.push(window::is_minimized(id).map(Message::MinimizedChecked));
                }
                if valid_size && !self.maximized_check_pending {
                    self.maximized_check_pending = true;
                    tasks.push(window::is_maximized(id).map(Message::MaximizedChecked));
                }
                Task::batch(tasks)
            }
            Message::MaximizedChecked(maximized) => {
                self.maximized_check_pending = false;
                self.maximized = maximized;
                Task::none()
            }
            Message::MinimizedChecked(os_minimized) => {
                if self.visibility == WindowVisibility::Minimized && os_minimized == Some(false) {
                    self.visibility = WindowVisibility::Visible;
                }
                Task::none()
            }
            Message::ToggleCheckedMinimized(os_minimized) => {
                if self.visibility != WindowVisibility::Visible || os_minimized == Some(true) {
                    self.show_and_focus_window()
                } else {
                    self.hide_window()
                }
            }
            Message::WindowCloseRequested(id) if id == self.window_id => self.hide_window(),
            Message::HideWindow => self.hide_window(),
            Message::MinimizeWindow => {
                self.visibility = WindowVisibility::Minimized;
                window::minimize(self.window_id, true)
            }
            Message::ToggleMaximize => {
                self.titlebar_drag = TitlebarDragState::Idle;
                Task::batch([
                    window::toggle_maximize(self.window_id),
                    window::is_maximized(self.window_id).map(Message::MaximizedChecked),
                ])
            }
            Message::TitlebarPressed | Message::TitlebarMoved(_) | Message::TitlebarReleased => {
                self.update_titlebar_drag(message)
            }
            Message::ResizeDrag(direction) => {
                self.titlebar_drag = TitlebarDragState::Idle;
                window::drag_resize(self.window_id, direction)
            }
            Message::Desktop(DesktopEvent::ToggleWindow) => match self.visibility {
                WindowVisibility::Hidden | WindowVisibility::Minimized => {
                    self.show_and_focus_window()
                }
                WindowVisibility::Visible => {
                    window::is_minimized(self.window_id).map(Message::ToggleCheckedMinimized)
                }
            },
            Message::Desktop(DesktopEvent::ShowWindow) => self.show_and_focus_window(),
            Message::Desktop(DesktopEvent::Quit) => {
                logger::info("tray", "Quit requested from tray menu");
                flush_prefs();
                logger::flush();
                iced::exit()
            }
            _ => Task::none(),
        }
    }

    fn update_prefs_and_overlays(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ThemeFileChanged => {
                let res = load_palette(self.prefs.theme);
                self.palette = res.palette;
                logger::info(
                    "theme",
                    &format!("Reloaded theme.css ({} token(s))", res.applied_tokens),
                );
                Task::none()
            }
            Message::ToggleTheme => {
                self.prefs.theme = self.prefs.theme.toggled();
                self.palette = load_palette(self.prefs.theme).palette;
                self.persist_prefs();
                let mode = if self.prefs.theme == ThemeMode::Dark {
                    "dark"
                } else {
                    "light"
                };
                logger::info("prefs", &format!("Theme switched to {mode}"));
                Task::none()
            }
            Message::ToggleAlwaysOnTop => self.handle_toggle_always_on_top(),
            Message::ToggleAutostart => self.handle_toggle_autostart(),
            Message::AutostartStatusLoaded(generation, enabled) => {
                if generation == self.autostart_generation {
                    self.autostart = AutostartState::from_bool(enabled);
                }
                Task::none()
            }
            Message::AutostartToggled(result) => self.handle_autostart_toggled(result),
            Message::ToggleAppMenu => {
                let toggle_task = self.toggle_overlay(ActiveOverlay::AppMenu);
                if self.overlay == ActiveOverlay::AppMenu && !self.autostart.is_pending() {
                    Task::batch([toggle_task, check_autostart_task(self.autostart_generation)])
                } else {
                    toggle_task
                }
            }
            Message::OpenKeybindings => {
                self.set_overlay(ActiveOverlay::ShortcutsModal);
                Task::none()
            }
            Message::OpenAbout => {
                self.set_overlay(ActiveOverlay::AboutModal);
                Task::none()
            }
            Message::ToggleLangMenu => self.toggle_overlay(ActiveOverlay::LanguageMenu),
            Message::SelectLocale(locale) => {
                self.set_overlay(ActiveOverlay::None);
                if locale != self.prefs.locale {
                    self.prefs.locale = locale;
                    self.persist_prefs();
                    if let Some(desktop) = &self.desktop {
                        desktop.sync_locale(locale, self.prefs.keybindings.global_toggle);
                    }
                    logger::info("prefs", &format!("Locale switched to {}", locale.code()));
                }
                operation::focus(self.editor_id.clone())
            }
            Message::CloseOverlays => {
                self.set_overlay(ActiveOverlay::None);
                operation::focus(self.editor_id.clone())
            }
            Message::SetLiveMode(live) => {
                if self.prefs.live_enabled != live {
                    self.prefs.live_enabled = live;
                    self.persist_prefs();
                    logger::info(
                        "prefs",
                        &format!(
                            "Typing mode set to {}",
                            if live { "russian" } else { "latin" }
                        ),
                    );
                }
                operation::focus(self.editor_id.clone())
            }
            Message::ToggleHints => self.toggle_panel(false),
            Message::ToggleKeyboard => self.toggle_panel(true),
            _ => Task::none(),
        }
    }

    fn handle_toggle_always_on_top(&mut self) -> Task<Message> {
        self.prefs.always_on_top = !self.prefs.always_on_top;
        self.persist_prefs();
        logger::info(
            "window",
            if self.prefs.always_on_top {
                "Always on top enabled"
            } else {
                "Always on top disabled"
            },
        );
        let level = if self.prefs.always_on_top {
            window::Level::AlwaysOnTop
        } else {
            window::Level::Normal
        };
        window::set_level(self.window_id, level)
    }

    fn toggle_panel(&mut self, keyboard: bool) -> Task<Message> {
        let (label, visible) = if keyboard {
            self.prefs.show_keyboard = !self.prefs.show_keyboard;
            ("Virtual keyboard", self.prefs.show_keyboard)
        } else {
            self.prefs.show_hints = !self.prefs.show_hints;
            ("Guide panel", self.prefs.show_hints)
        };
        self.persist_prefs();
        let state = if visible { "shown" } else { "hidden" };
        logger::debug("ui", &format!("{label} {state}"));
        self.sync_window_min_size_and_focus()
    }

    fn handle_copy(&mut self, hide_after: bool) -> Task<Message> {
        let content = self.editor.text();
        if content.is_empty() {
            return if hide_after {
                self.hide_window()
            } else {
                Task::none()
            };
        }

        self.feedback_nonce = self.feedback_nonce.wrapping_add(1);
        let nonce = self.feedback_nonce;

        let copy_result = self
            .desktop
            .as_mut()
            .map_or_else(|| copy_to_clipboard(content), |d| d.copy_text(content));

        if let Err(err) = copy_result {
            logger::error(
                "editor",
                &format!("Failed to copy text to clipboard: {err}"),
            );
            self.copy_feedback = CopyFeedback::Error;
            return Task::perform(
                async move {
                    tokio::time::sleep(Duration::from_millis(2600)).await;
                    nonce
                },
                Message::ClearCopyFeedback,
            );
        }

        self.copy_feedback = CopyFeedback::Copied;
        let reset_task = Task::perform(
            async move {
                tokio::time::sleep(Duration::from_millis(900)).await;
                nonce
            },
            Message::ClearCopyFeedback,
        );

        if hide_after {
            Task::batch([reset_task, self.hide_window()])
        } else {
            reset_task
        }
    }

    fn update_titlebar_drag(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TitlebarPressed => {
                self.titlebar_drag = TitlebarDragState::Pressed {
                    origin: self.titlebar_cursor,
                };
                Task::none()
            }
            Message::TitlebarMoved(pos) => {
                self.titlebar_cursor = Some(pos);
                if let TitlebarDragState::Pressed { origin } = &mut self.titlebar_drag {
                    match origin {
                        Some(start)
                            if ui::exceeds_drag_threshold(
                                *start,
                                pos,
                                ui::TITLEBAR_DRAG_THRESHOLD_PX,
                            ) =>
                        {
                            self.titlebar_drag = TitlebarDragState::Idle;
                            self.titlebar_cursor = None;
                            return window::drag(self.window_id);
                        }
                        None => {
                            *origin = Some(pos);
                        }
                        Some(_) => {}
                    }
                }
                Task::none()
            }
            Message::TitlebarReleased => {
                self.titlebar_drag = TitlebarDragState::Idle;
                self.titlebar_cursor = None;
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn handle_toggle_autostart(&mut self) -> Task<Message> {
        if self.autostart.is_pending() {
            return Task::none();
        }
        let previous_enabled = self.autostart.is_enabled();
        let target = !previous_enabled;
        self.autostart = AutostartState::Updating { previous_enabled };
        self.autostart_generation = self.autostart_generation.wrapping_add(1);
        set_autostart_task(target)
    }

    fn handle_autostart_toggled(&mut self, result: Result<bool, String>) -> Task<Message> {
        self.autostart_generation = self.autostart_generation.wrapping_add(1);
        match result {
            Ok(enabled) => {
                self.autostart = AutostartState::from_bool(enabled);
                logger::info(
                    "autostart",
                    if self.autostart.is_enabled() {
                        "Login autostart enabled"
                    } else {
                        "Login autostart disabled"
                    },
                );
            }
            Err(err) => {
                self.autostart = AutostartState::from_bool(self.autostart.is_enabled());
                logger::warn("autostart", &format!("Failed to update autostart: {err}"));
            }
        }
        Task::none()
    }

    fn set_overlay(&mut self, next: ActiveOverlay) {
        self.overlay = next;
        self.recording_shortcut = None;
        self.binding_error = None;
    }

    fn toggle_overlay(&mut self, target: ActiveOverlay) -> Task<Message> {
        let next = if self.overlay == target {
            ActiveOverlay::None
        } else {
            target
        };
        self.set_overlay(next);
        Task::none()
    }

    fn handle_shortcut_key(
        &mut self,
        key: &keyboard::Key,
        physical_key: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
    ) -> Task<Message> {
        if self.recording_shortcut.is_some() {
            return Task::none();
        }

        if let Some(action) = self
            .prefs
            .keybindings
            .match_in_app(key, physical_key, modifiers)
        {
            return match action {
                ShortcutAction::OpenKeybindings => {
                    self.toggle_overlay(ActiveOverlay::ShortcutsModal)
                }
                ShortcutAction::SwitchMode => {
                    let next_live = !self.prefs.live_enabled;
                    self.update(Message::SetLiveMode(next_live))
                }
                ShortcutAction::HideWindow => {
                    if self.overlay == ActiveOverlay::None {
                        self.hide_window()
                    } else {
                        self.set_overlay(ActiveOverlay::None);
                        operation::focus(self.editor_id.clone())
                    }
                }
                ShortcutAction::CopyAndHide => self.handle_copy(true),
                ShortcutAction::GlobalToggle => Task::none(),
            };
        }

        if is_undo_redo_shortcut(key, physical_key, modifiers) {
            if modifiers.shift() || BindingKey::Y.matches_iced(key, physical_key) {
                self.editor.redo();
            } else {
                self.editor.undo();
            }
            return operation::focus(self.editor_id.clone());
        }

        Task::none()
    }

    fn handle_capture_shortcut(
        &mut self,
        key: &keyboard::Key,
        physical_key: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
    ) -> Task<Message> {
        let Some(action) = self.recording_shortcut else {
            return Task::none();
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
            self.recording_shortcut = None;
            self.binding_error = None;
            return Task::none();
        }

        let Some(candidate) = ShortcutBinding::from_iced_event(key, physical_key, modifiers) else {
            return Task::none();
        };

        if let Err(err) = self.prefs.keybindings.validate_candidate(action, candidate) {
            logger::warn(
                "shortcut",
                &format!(
                    "Rejected shortcut {} for {action:?}: {err:?}",
                    candidate.format()
                ),
            );
            let strings = dict(self.prefs.locale);
            self.binding_error = Some(match err {
                BindingError::NeedsModifier => strings.shortcuts.err_needs_modifier.clone(),
                BindingError::ReservedEditor => strings.shortcuts.err_reserved.clone(),
                BindingError::Conflict(_) => strings.shortcuts.err_conflict.clone(),
            });
            return Task::none();
        }

        if action == ShortcutAction::GlobalToggle {
            if let Some(desktop) = &mut self.desktop {
                if let Err(err_msg) = desktop.rebind_global_hotkey(candidate, self.prefs.locale) {
                    self.binding_error = Some(err_msg);
                    self.recording_shortcut = None;
                    return Task::none();
                }
            }
        }

        self.prefs.keybindings.set(action, candidate);
        self.persist_prefs();
        logger::info(
            "shortcut",
            &format!("Rebound {action:?} to {}", candidate.format()),
        );
        self.recording_shortcut = None;
        self.binding_error = None;
        Task::none()
    }

    fn handle_reset_keybindings(&mut self) -> Task<Message> {
        let defaults = KeybindingsConfig::default();
        self.recording_shortcut = None;

        if let Some(desktop) = &mut self.desktop {
            if let Err(err_msg) =
                desktop.rebind_global_hotkey(defaults.global_toggle, self.prefs.locale)
            {
                self.binding_error = Some(err_msg);
            } else {
                self.binding_error = None;
            }
        } else {
            self.binding_error = None;
        }

        self.prefs.keybindings = defaults;
        self.persist_prefs();
        logger::info("shortcut", "Reset keybindings to defaults");
        Task::none()
    }

    fn sync_window_min_size_and_focus(&mut self) -> Task<Message> {
        let min_size = ui::min_window_size(self.prefs.show_hints, self.prefs.show_keyboard);
        let mut tasks = vec![
            window::set_min_size(self.window_id, Some(min_size)),
            operation::focus(self.editor_id.clone()),
        ];
        if !self.maximized
            && (self.window_size.width < min_size.width
                || self.window_size.height < min_size.height)
        {
            let target = Size::new(
                self.window_size.width.max(min_size.width),
                self.window_size.height.max(min_size.height),
            );
            self.window_size = target;
            tasks.push(window::resize(self.window_id, target));
        }
        Task::batch(tasks)
    }

    fn persist_prefs(&self) {
        #[cfg(not(test))]
        stroka::prefs::save_prefs(&self.prefs);
        #[cfg(test)]
        let _ = &self.prefs;
    }

    fn hide_window(&mut self) -> Task<Message> {
        self.visibility = WindowVisibility::Hidden;
        self.set_overlay(ActiveOverlay::None);
        window::set_mode(self.window_id, window::Mode::Hidden)
    }

    fn follow_caret_bottom_task(&self) -> Task<Message> {
        if self.editor.is_caret_on_last_line() {
            operation::snap_to(
                self.editor_scroll_id.clone(),
                scrollable::RelativeOffset::END,
            )
        } else {
            Task::none()
        }
    }

    fn show_and_focus_window(&mut self) -> Task<Message> {
        self.visibility = WindowVisibility::Visible;
        self.palette = load_palette(self.prefs.theme).palette;
        self.editor.move_caret_to_end();
        Task::batch([
            window::set_mode(self.window_id, window::Mode::Windowed),
            window::minimize(self.window_id, false),
            window::gain_focus(self.window_id),
            operation::focus(self.editor_id.clone()),
            operation::snap_to(
                self.editor_scroll_id.clone(),
                scrollable::RelativeOffset::END,
            ),
        ])
    }

    fn view(&self, _window: window::Id) -> Element<'_, Message> {
        let hotkey_active = self.desktop.as_ref().is_some_and(|d| d.hotkey_active);

        ui::view(&ViewModel {
            editor_id: &self.editor_id,
            editor_scroll_id: &self.editor_scroll_id,
            editor_content: self.editor.content(),
            window_width: self.window_size.width,
            char_count: self.editor.char_count(),
            word_count: self.editor.word_count(),
            selected_chars: self.editor.selected_chars(),
            prefs: &self.prefs,
            palette: &self.palette,
            maximized: self.maximized,
            titlebar_pressed: !matches!(self.titlebar_drag, TitlebarDragState::Idle),
            hotkey_active,
            autostart_enabled: self.autostart.is_enabled(),
            vk_shift_on: self.vk_shift_on,
            can_undo_clear: self.editor.can_undo_clear(),
            copy_feedback: self.copy_feedback,
            overlay: self.overlay,
            recording_shortcut: self.recording_shortcut,
            binding_error: self.binding_error.as_deref(),
        })
    }

    fn subscription(&self) -> Subscription<Message> {
        let keyboard_sub = if self.recording_shortcut.is_some() {
            event::listen_with(|evt, _status, _id| match evt {
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key,
                    physical_key,
                    modifiers,
                    ..
                }) => Some(Message::CaptureShortcutKey {
                    key,
                    physical_key,
                    modifiers,
                }),
                _ => None,
            })
        } else {
            event::listen_with(|evt, status, _id| match evt {
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key,
                    physical_key,
                    modifiers,
                    ..
                }) if status != event::Status::Captured
                    && is_potential_shortcut(&key, physical_key, modifiers) =>
                {
                    Some(Message::ShortcutKeyPressed {
                        key,
                        physical_key,
                        modifiers,
                    })
                }
                _ => None,
            })
        };

        let mut subs = vec![
            window::open_events().map(Message::WindowOpened),
            window::resize_events().map(|(id, size)| Message::WindowResized(id, size)),
            window::close_requests().map(Message::WindowCloseRequested),
            desktop_event_subscription().map(Message::Desktop),
            keyboard_sub,
        ];
        if self.visibility != WindowVisibility::Hidden {
            subs.push(theme_watch_subscription().map(|()| Message::ThemeFileChanged));
        }
        if !matches!(self.titlebar_drag, TitlebarDragState::Idle) {
            subs.push(event::listen_with(|evt, _status, _id| match evt {
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::TitlebarReleased)
                }
                _ => None,
            }));
        }
        Subscription::batch(subs)
    }
}

fn check_autostart_task(generation: u64) -> Task<Message> {
    Task::perform(
        async move {
            let (tx, rx) = iced::futures::channel::oneshot::channel();
            if let Err(err) = std::thread::Builder::new()
                .name("stroka-autostart-check".to_owned())
                .spawn(move || {
                    let _ = tx.send(autostart::is_enabled());
                })
            {
                logger::warn(
                    "autostart",
                    &format!("failed to spawn autostart check thread: {err}"),
                );
                return (generation, false);
            }
            if let Ok(enabled) = rx.await {
                (generation, enabled)
            } else {
                logger::warn("autostart", "autostart check worker exited unexpectedly");
                (generation, false)
            }
        },
        |(generation, enabled)| Message::AutostartStatusLoaded(generation, enabled),
    )
}

fn set_autostart_task(enable: bool) -> Task<Message> {
    Task::perform(
        async move {
            let (tx, rx) = iced::futures::channel::oneshot::channel();
            if std::thread::Builder::new()
                .name("stroka-autostart-set".to_owned())
                .spawn(move || {
                    let res = autostart::set_enabled(enable).map(|()| autostart::is_enabled());
                    let _ = tx.send(res);
                })
                .is_err()
            {
                return Err("failed to spawn autostart worker thread".to_owned());
            }
            rx.await
                .unwrap_or_else(|_| Err("autostart worker exited unexpectedly".to_owned()))
        },
        Message::AutostartToggled,
    )
}

fn monotonic_millis() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let elapsed = START.get_or_init(Instant::now).elapsed();
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}

fn main() -> iced::Result {
    let notify_existing = !autostart::should_start_minimized(std::env::args());
    let _instance_guard = match acquire_single_instance(notify_existing, || {
        dispatch_desktop_event(DesktopEvent::ShowWindow);
    }) {
        SingleInstanceStatus::Primary(guard) => guard,
        SingleInstanceStatus::Secondary => return Ok(()),
    };

    let result = iced::daemon(StrokaApp::boot, StrokaApp::update, StrokaApp::view)
        .title(StrokaApp::title)
        .theme(StrokaApp::theme)
        .subscription(StrokaApp::subscription)
        .antialiasing(true)
        .run();

    if let Err(err) = &result {
        logger::error(
            "app",
            &format!("Stroka UI runtime exited with error: {err}"),
        );
        logger::flush();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_app() -> StrokaApp {
        let prefs = AppPrefs::default();
        let palette = ThemePalette::for_mode(prefs.theme);
        StrokaApp {
            window_id: window::Id::unique(),
            editor_id: iced::widget::Id::unique(),
            editor_scroll_id: iced::widget::Id::unique(),
            visibility: WindowVisibility::Visible,
            window_size: Size::new(DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT),
            maximized: false,
            maximized_check_pending: false,
            prefs,
            palette,
            editor: EditorState::new(HISTORY_CAPACITY),
            vk_shift_on: false,
            copy_feedback: CopyFeedback::None,
            feedback_nonce: 0,
            overlay: ActiveOverlay::None,
            desktop: None,
            autostart: AutostartState::Disabled,
            autostart_generation: 0,
            titlebar_drag: TitlebarDragState::Idle,
            titlebar_cursor: None,
            recording_shortcut: None,
            binding_error: None,
        }
    }

    #[test]
    fn shortcut_capture_validates_cancels_rebinds_and_resets() {
        let mut app = test_app();
        let _ = app.update(Message::OpenKeybindings);
        assert_eq!(app.overlay, ActiveOverlay::ShortcutsModal);

        let _ = app.update(Message::StartRebindShortcut(ShortcutAction::CopyAndHide));
        assert_eq!(app.recording_shortcut, Some(ShortcutAction::CopyAndHide));

        // Esc cancels recording without modifying binding.
        let esc = keyboard::Key::Named(keyboard::key::Named::Escape);
        let phys_esc = keyboard::key::Physical::Code(keyboard::key::Code::Escape);
        let _ = app.update(Message::CaptureShortcutKey {
            key: esc,
            physical_key: phys_esc,
            modifiers: keyboard::Modifiers::empty(),
        });
        assert_eq!(app.recording_shortcut, None);
        assert_eq!(
            app.prefs.keybindings.copy_and_hide,
            KeybindingsConfig::default().copy_and_hide
        );

        // Bare letter rejected while keeping recording active.
        let _ = app.update(Message::StartRebindShortcut(ShortcutAction::CopyAndHide));
        let key_k = keyboard::Key::Character("k".into());
        let phys_k = keyboard::key::Physical::Code(keyboard::key::Code::KeyK);
        let _ = app.update(Message::CaptureShortcutKey {
            key: key_k.clone(),
            physical_key: phys_k,
            modifiers: keyboard::Modifiers::empty(),
        });
        assert_eq!(app.recording_shortcut, Some(ShortcutAction::CopyAndHide));
        assert!(app.binding_error.is_some());

        // Valid Ctrl+K succeeds and clears recording & error.
        let _ = app.update(Message::CaptureShortcutKey {
            key: key_k,
            physical_key: phys_k,
            modifiers: keyboard::Modifiers::CTRL,
        });
        assert_eq!(app.recording_shortcut, None);
        assert_eq!(app.binding_error, None);
        assert_eq!(app.prefs.keybindings.copy_and_hide.format(), "Ctrl+K");

        // Reset restores defaults.
        let _ = app.update(Message::ResetKeybindings);
        assert_eq!(app.prefs.keybindings, KeybindingsConfig::default());
    }

    #[test]
    fn hide_shortcut_closes_overlay_before_hiding_window_and_qwertz_undo_works() {
        let mut app = test_app();
        let _ = app.update(Message::OpenAbout);
        assert_eq!(app.overlay, ActiveOverlay::AboutModal);

        let esc = keyboard::Key::Named(keyboard::key::Named::Escape);
        let phys_esc = keyboard::key::Physical::Code(keyboard::key::Code::Escape);
        let _ = app.update(Message::ShortcutKeyPressed {
            key: esc.clone(),
            physical_key: phys_esc,
            modifiers: keyboard::Modifiers::empty(),
        });
        assert_eq!(app.overlay, ActiveOverlay::None);
        assert_eq!(app.visibility, WindowVisibility::Visible);

        let _ = app.update(Message::ShortcutKeyPressed {
            key: esc,
            physical_key: phys_esc,
            modifiers: keyboard::Modifiers::empty(),
        });
        assert_eq!(app.visibility, WindowVisibility::Hidden);

        // SwitchMode toggles live_enabled.
        let f2 = keyboard::Key::Named(keyboard::key::Named::F2);
        let phys_f2 = keyboard::key::Physical::Code(keyboard::key::Code::F2);
        assert!(app.prefs.live_enabled);
        let _ = app.update(Message::ShortcutKeyPressed {
            key: f2,
            physical_key: phys_f2,
            modifiers: keyboard::Modifiers::empty(),
        });
        assert!(!app.prefs.live_enabled);

        // QWERTZ Ctrl+Z (physical KeyY) performs Undo; Ctrl+Y (physical KeyZ) performs Redo.
        let _ = app.update(Message::InsertSnippet("привет".to_owned()));
        assert_eq!(app.editor.text(), "привет");

        let _ = app.update(Message::ShortcutKeyPressed {
            key: keyboard::Key::Character("z".into()),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyY),
            modifiers: keyboard::Modifiers::CTRL,
        });
        assert_eq!(app.editor.text(), "");

        let _ = app.update(Message::ShortcutKeyPressed {
            key: keyboard::Key::Character("y".into()),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyZ),
            modifiers: keyboard::Modifiers::CTRL,
        });
        assert_eq!(app.editor.text(), "привет");
    }

    #[test]
    fn titlebar_drag_and_minimized_toggle_and_nonces_behave_consistently() {
        let mut app = test_app();

        // Titlebar drag threshold transitions.
        let _ = app.update(Message::TitlebarMoved(Point::new(50.0, 10.0)));
        let _ = app.update(Message::TitlebarPressed);
        assert!(matches!(
            app.titlebar_drag,
            TitlebarDragState::Pressed { .. }
        ));
        let _ = app.update(Message::TitlebarMoved(Point::new(52.0, 11.0)));
        assert!(matches!(
            app.titlebar_drag,
            TitlebarDragState::Pressed { .. }
        ));
        let _ = app.update(Message::TitlebarMoved(Point::new(55.0, 10.0)));
        assert!(matches!(app.titlebar_drag, TitlebarDragState::Idle));

        // Minimize -> ignores zero-size / still-minimized resize, restores on false.
        let _ = app.update(Message::MinimizeWindow);
        assert_eq!(app.visibility, WindowVisibility::Minimized);
        let _ = app.update(Message::WindowResized(app.window_id, Size::new(0.0, 0.0)));
        assert!((app.window_size.width - DEFAULT_WINDOW_WIDTH).abs() < f32::EPSILON);
        let _ = app.update(Message::MinimizedChecked(Some(true)));
        assert_eq!(app.visibility, WindowVisibility::Minimized);
        let _ = app.update(Message::MinimizedChecked(Some(false)));
        assert_eq!(app.visibility, WindowVisibility::Visible);
        let _ = app.update(Message::MinimizeWindow);
        let _ = app.update(Message::ToggleCheckedMinimized(None));
        assert_eq!(app.visibility, WindowVisibility::Visible);
        let _ = app.update(Message::ToggleCheckedMinimized(Some(false)));
        assert_eq!(app.visibility, WindowVisibility::Hidden);

        // Stale copy feedback nonce does not clear newer feedback.
        app.copy_feedback = CopyFeedback::Copied;
        app.feedback_nonce = 7;
        let _ = app.update(Message::ClearCopyFeedback(6));
        assert_eq!(app.copy_feedback, CopyFeedback::Copied);
        let _ = app.update(Message::ClearCopyFeedback(7));
        assert_eq!(app.copy_feedback, CopyFeedback::None);

        // Concurrent ToggleAutostart is ignored while pending, and stale status load is dropped.
        let _ = app.update(Message::ToggleAutostart);
        let pending_gen = app.autostart_generation;
        assert!(app.autostart.is_pending());
        let _ = app.update(Message::ToggleAutostart);
        assert_eq!(app.autostart_generation, pending_gen);
        let _ = app.update(Message::AutostartStatusLoaded(0, true));
        assert!(!app.autostart.is_enabled());
        let _ = app.update(Message::AutostartStatusLoaded(pending_gen, true));
        assert_eq!(app.autostart, AutostartState::Enabled);
        let _ = app.update(Message::AutostartToggled(Ok(false)));
        assert!(!app.autostart.is_pending());
        assert_eq!(app.autostart, AutostartState::Disabled);
    }
}
