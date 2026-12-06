//! Pure-Rust desktop entrypoint for Stroka · Строка powered by `iced` + `tiny-skia`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use iced::widget::{operation, scrollable};
use iced::{event, keyboard, mouse, window, Element, Point, Size, Subscription, Task, Theme};

use stroka::autostart;
use stroka::desktop::{
    copy_to_clipboard, desktop_event_subscription, load_window_icon, DesktopController,
    DesktopEvent,
};
use stroka::editor_bridge::EditorState;
use stroka::i18n::dict;
use stroka::keybindings::{
    is_potential_shortcut, is_undo_redo_shortcut, BindingError, KeybindingsConfig, ShortcutAction,
    ShortcutBinding,
};
use stroka::logger;
use stroka::prefs::{config_dir, flush_prefs, load_prefs, save_prefs, AppPrefs, ThemeMode};
use stroka::theme::{load_palette, theme_watch_subscription, ThemePalette};
use stroka::ui::{self, ActiveOverlay, CopyFeedback, Message, ViewModel};

const DEFAULT_WINDOW_WIDTH: f32 = 600.0;
const DEFAULT_WINDOW_HEIGHT: f32 = 450.0;
const MIN_WINDOW_WIDTH: f32 = 480.0;
const MIN_WINDOW_HEIGHT: f32 = 320.0;
const HISTORY_CAPACITY: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowVisibility {
    Visible,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AutostartState {
    Enabled,
    Disabled,
}

impl AutostartState {
    const fn is_enabled(self) -> bool {
        matches!(self, Self::Enabled)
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
            }
        }

        let prefs = load_prefs();
        let theme_res = load_palette(prefs.theme);
        let editor_id = iced::widget::Id::unique();
        let editor_scroll_id = iced::widget::Id::unique();
        let start_hidden = autostart::should_start_minimized(std::env::args());
        let autostart = AutostartState::from_bool(autostart::is_enabled());

        let level = if prefs.always_on_top {
            window::Level::AlwaysOnTop
        } else {
            window::Level::Normal
        };

        #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
        let mut settings = window::Settings {
            size: Size::new(DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT),
            min_size: Some(Size::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT)),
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
            autostart,
            titlebar_drag: TitlebarDragState::Idle,
            titlebar_cursor: None,
            recording_shortcut: None,
            binding_error: None,
        };

        let open_mapped = open_task.map(Message::WindowOpened);
        if start_hidden {
            logger::info("startup", "Started minimized in tray (--minimized)");
            (app, open_mapped)
        } else {
            (app, Task::batch([open_mapped, operation::focus(editor_id)]))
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
            | Message::Undo
            | Message::Redo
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
            Message::Undo => {
                self.editor.undo();
                operation::focus(self.editor_id.clone())
            }
            Message::Redo => {
                self.editor.redo();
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
            Message::WindowResized(id, _size) => {
                if self.maximized_check_pending {
                    return Task::none();
                }
                self.maximized_check_pending = true;
                window::is_maximized(id).map(Message::MaximizedChecked)
            }
            Message::MaximizedChecked(maximized) => {
                self.maximized_check_pending = false;
                self.maximized = maximized;
                Task::none()
            }
            Message::WindowCloseRequested(id) if id == self.window_id => self.hide_window(),
            Message::HideWindow => self.hide_window(),
            Message::MinimizeWindow => window::minimize(self.window_id, true),
            Message::ToggleMaximize => {
                self.titlebar_drag = TitlebarDragState::Idle;
                Task::batch([
                    window::toggle_maximize(self.window_id),
                    window::is_maximized(self.window_id).map(Message::MaximizedChecked),
                ])
            }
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
                Task::none()
            }
            Message::ResizeDrag(direction) => {
                self.titlebar_drag = TitlebarDragState::Idle;
                window::drag_resize(self.window_id, direction)
            }
            Message::Desktop(DesktopEvent::ToggleWindow) => {
                if self.visibility == WindowVisibility::Visible {
                    self.hide_window()
                } else {
                    self.show_and_focus_window()
                }
            }
            Message::Desktop(DesktopEvent::Quit) => {
                logger::info("tray", "Quit requested from tray menu");
                flush_prefs();
                iced::exit()
            }
            _ => Task::none(),
        }
    }

    fn update_prefs_and_overlays(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ThemeFileChanged => {
                self.palette = load_palette(self.prefs.theme).palette;
                Task::none()
            }
            Message::ToggleTheme => {
                self.prefs.theme = self.prefs.theme.toggled();
                self.palette = load_palette(self.prefs.theme).palette;
                save_prefs(&self.prefs);
                logger::info(
                    "prefs",
                    &format!(
                        "Theme switched to {}",
                        match self.prefs.theme {
                            ThemeMode::Dark => "dark",
                            ThemeMode::Light => "light",
                        }
                    ),
                );
                Task::none()
            }
            Message::ToggleAlwaysOnTop => {
                self.prefs.always_on_top = !self.prefs.always_on_top;
                save_prefs(&self.prefs);
                let level = if self.prefs.always_on_top {
                    window::Level::AlwaysOnTop
                } else {
                    window::Level::Normal
                };
                window::set_level(self.window_id, level)
            }
            Message::ToggleAutostart => self.handle_toggle_autostart(),
            Message::ToggleAppMenu => {
                self.autostart = AutostartState::from_bool(autostart::is_enabled());
                self.toggle_overlay(ActiveOverlay::AppMenu)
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
                    save_prefs(&self.prefs);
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
                    save_prefs(&self.prefs);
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
            Message::ToggleHints => {
                self.prefs.show_hints = !self.prefs.show_hints;
                save_prefs(&self.prefs);
                operation::focus(self.editor_id.clone())
            }
            Message::ToggleKeyboard => {
                self.prefs.show_keyboard = !self.prefs.show_keyboard;
                save_prefs(&self.prefs);
                operation::focus(self.editor_id.clone())
            }
            _ => Task::none(),
        }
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

        if let Err(err) = copy_to_clipboard(content) {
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

    fn handle_toggle_autostart(&mut self) -> Task<Message> {
        let target = !self.autostart.is_enabled();
        match autostart::set_enabled(target) {
            Ok(()) => {
                self.autostart = AutostartState::from_bool(autostart::is_enabled());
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
            if modifiers.shift()
                || matches!(key.as_ref(), keyboard::Key::Character("y" | "Y"))
                || matches!(
                    physical_key,
                    keyboard::key::Physical::Code(keyboard::key::Code::KeyY)
                )
            {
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
        save_prefs(&self.prefs);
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
        save_prefs(&self.prefs);
        Task::none()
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
        self.editor.move_caret_to_end();
        Task::batch([
            window::set_mode(self.window_id, window::Mode::Windowed),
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
            char_count: self.editor.char_count(),
            word_count: self.editor.word_count(),
            selected_chars: self.editor.selected_chars(),
            prefs: &self.prefs,
            palette: &self.palette,
            maximized: self.maximized,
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
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::TitlebarReleased)
                }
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
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::TitlebarReleased)
                }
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

        Subscription::batch([
            window::open_events().map(Message::WindowOpened),
            window::resize_events().map(|(id, size)| Message::WindowResized(id, size)),
            window::close_requests().map(Message::WindowCloseRequested),
            desktop_event_subscription().map(Message::Desktop),
            theme_watch_subscription().map(|()| Message::ThemeFileChanged),
            keyboard_sub,
        ])
    }
}

fn monotonic_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn main() -> iced::Result {
    iced::daemon(StrokaApp::boot, StrokaApp::update, StrokaApp::view)
        .title(StrokaApp::title)
        .theme(StrokaApp::theme)
        .subscription(StrokaApp::subscription)
        .antialiasing(true)
        .run()
}
