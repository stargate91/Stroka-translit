//! OS desktop integration: tray icon & menu, customizable global toggle hotkey,
//! persistent clipboard access, desktop event bus, and window icon decoding.

use std::sync::{Arc, Mutex, OnceLock};

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use iced::futures::channel::mpsc::{unbounded, UnboundedSender};
use iced::futures::{SinkExt, StreamExt};
use iced::window;
use iced::Subscription;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::i18n::{dict, format_hotkey_template, LocaleCode};
use crate::keybindings::ShortcutBinding;
use crate::logger;

const ICON_32_PNG: &[u8] = include_bytes!("../assets/32x32.png");
const ICON_128_PNG: &[u8] = include_bytes!("../assets/128x128.png");
const MAX_PENDING_DESKTOP_EVENTS: usize = 32;

/// Desktop-wide events routed back into the `iced` daemon loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopEvent {
    /// Show, focus, or hide the main window (from tray click, tray menu, or global hotkey).
    ToggleWindow,
    /// Show and focus the main window (for example when a second instance is launched).
    ShowWindow,
    /// Terminate the application cleanly (from tray `Quit`).
    Quit,
}

#[derive(Default)]
struct DesktopEventBus {
    tx: Option<UnboundedSender<DesktopEvent>>,
    pending: Vec<DesktopEvent>,
}

static EVENT_BUS: OnceLock<Mutex<DesktopEventBus>> = OnceLock::new();

fn event_bus() -> &'static Mutex<DesktopEventBus> {
    EVENT_BUS.get_or_init(|| Mutex::new(DesktopEventBus::default()))
}

/// Dispatches a [`DesktopEvent`] to the `iced` subscription, buffering briefly if called before boot.
pub fn dispatch_desktop_event(event: DesktopEvent) {
    match event_bus().lock() {
        Ok(mut bus) => {
            if let Some(tx) = bus.tx.as_ref() {
                if tx.unbounded_send(event).is_ok() {
                    return;
                }
                logger::warn("desktop", "desktop event channel closed; buffering event");
                bus.tx = None;
            }
            if bus.pending.len() < MAX_PENDING_DESKTOP_EVENTS {
                bus.pending.push(event);
            } else {
                logger::warn("desktop", "dropping desktop event: pending buffer full");
            }
        }
        Err(_) => {
            logger::error("desktop", "desktop event bus mutex poisoned");
        }
    }
}

/// Decodes an embedded PNG asset into `(rgba_bytes, width, height)`.
#[must_use]
fn decode_png_rgba(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let buffer_size = reader.output_buffer_size()?;
    let mut buf = vec![0u8; buffer_size];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());

    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &[r, g, b] in buf.as_chunks::<3>().0 {
                out.extend_from_slice(&[r, g, b, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &[g, a] in buf.as_chunks::<2>().0 {
                out.extend_from_slice(&[g, g, g, a]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in &buf {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => return None,
    };

    Some((rgba, info.width, info.height))
}

/// Loads the `128x128` PNG window icon for `iced::window::Settings`.
#[must_use]
pub fn load_window_icon() -> Option<window::Icon> {
    let Some((rgba, width, height)) = decode_png_rgba(ICON_128_PNG) else {
        logger::warn("desktop", "128x128.png window icon could not be decoded");
        return None;
    };
    match window::icon::from_rgba(rgba, width, height) {
        Ok(icon) => Some(icon),
        Err(err) => {
            logger::warn("desktop", &format!("failed to create window icon: {err}"));
            None
        }
    }
}

/// Holds the active tray icon, menu items, global hotkey manager, and persistent clipboard
/// handle on the main event loop thread.
pub struct DesktopController {
    tray: Option<TrayIcon>,
    toggle_item: Option<MenuItem>,
    quit_item: Option<MenuItem>,
    hotkey_manager: Option<GlobalHotKeyManager>,
    active_hotkey: Option<HotKey>,
    clipboard: Option<arboard::Clipboard>,
    pub hotkey_active: bool,
}

impl DesktopController {
    /// Initializes system tray and the configured global toggle shortcut cleanly, logging non-fatal failures.
    #[must_use]
    pub fn initialize(locale: LocaleCode, global_binding: ShortcutBinding) -> Self {
        let strings = dict(locale);
        let hotkey_label = global_binding.format();
        let tooltip_text = format_hotkey_template(&strings.tray.tooltip, &hotkey_label);
        let toggle_text = format_hotkey_template(&strings.tray.toggle, &hotkey_label);
        install_event_handlers();

        let mut tray = None;
        let mut toggle_item_out = None;
        let mut quit_item_out = None;

        let toggle_item = MenuItem::with_id("toggle", &toggle_text, true, None);
        let quit_item = MenuItem::with_id("quit", &strings.tray.quit, true, None);

        let menu = Menu::new();
        if let Err(err) = menu.append(&toggle_item) {
            logger::warn("tray", &format!("failed to append toggle item: {err}"));
        }
        if let Err(err) = menu.append(&quit_item) {
            logger::warn("tray", &format!("failed to append quit item: {err}"));
        }

        let icon = decode_png_rgba(ICON_32_PNG)
            .and_then(|(rgba, w, h)| tray_icon::Icon::from_rgba(rgba, w, h).ok());

        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(&tooltip_text)
            .with_menu_on_left_click(false);

        if let Some(tray_icon) = icon {
            builder = builder.with_icon(tray_icon);
        } else {
            logger::warn("tray", "32x32.png icon could not be decoded for tray");
        }

        match builder.build() {
            Ok(built) => {
                tray = Some(built);
                toggle_item_out = Some(toggle_item);
                quit_item_out = Some(quit_item);
                logger::info("tray", "System tray initialized");
            }
            Err(err) => {
                logger::warn("tray", &format!("Failed to initialize system tray: {err}"));
            }
        }

        let mut hotkey_manager = None;
        let mut active_hotkey = None;
        let mut hotkey_active = false;

        match GlobalHotKeyManager::new() {
            Ok(manager) => {
                let hotkey = global_binding.to_global_hotkey();
                match manager.register(hotkey) {
                    Ok(()) => {
                        active_hotkey = Some(hotkey);
                        hotkey_active = true;
                        logger::info(
                            "shortcut",
                            &format!("Registered global shortcut {hotkey_label}"),
                        );
                    }
                    Err(err) => {
                        logger::warn(
                            "shortcut",
                            &format!("Could not register global shortcut {hotkey_label}: {err}"),
                        );
                    }
                }
                hotkey_manager = Some(manager);
            }
            Err(err) => {
                logger::warn(
                    "shortcut",
                    &format!("GlobalHotKeyManager unavailable: {err}"),
                );
            }
        }

        let clipboard = match arboard::Clipboard::new() {
            Ok(cb) => Some(cb),
            Err(err) => {
                logger::warn(
                    "clipboard",
                    &format!("Initial clipboard init deferred: {err}"),
                );
                None
            }
        };

        Self {
            tray,
            toggle_item: toggle_item_out,
            quit_item: quit_item_out,
            hotkey_manager,
            active_hotkey,
            clipboard,
            hotkey_active,
        }
    }

    /// Copies UTF-8 text using the persistent `arboard::Clipboard` handle (retaining Linux X11/Wayland ownership),
    /// lazily creating or recreating the handle if needed.
    ///
    /// # Errors
    ///
    /// Returns an error description if opening or writing the OS clipboard fails.
    pub fn copy_text(&mut self, text: &str) -> Result<(), String> {
        if let Some(cb) = self.clipboard.as_mut() {
            match cb.set_text(text.to_owned()) {
                Ok(()) => return Ok(()),
                Err(err) => {
                    logger::warn(
                        "clipboard",
                        &format!("persistent clipboard handle failed ({err}); recreating"),
                    );
                    self.clipboard = None;
                }
            }
        }
        let mut fresh = arboard::Clipboard::new().map_err(|err| err.to_string())?;
        fresh
            .set_text(text.to_owned())
            .map_err(|err| err.to_string())?;
        self.clipboard = Some(fresh);
        Ok(())
    }

    /// Updates tray tooltip and context menu labels to match the active locale and global shortcut.
    pub fn sync_locale(&self, locale: LocaleCode, global_binding: ShortcutBinding) {
        let strings = dict(locale);
        let hotkey_label = global_binding.format();
        let tooltip_text = format_hotkey_template(&strings.tray.tooltip, &hotkey_label);
        let toggle_text = format_hotkey_template(&strings.tray.toggle, &hotkey_label);

        if let Some(tray) = &self.tray {
            if let Err(err) = tray.set_tooltip(Some(&tooltip_text)) {
                logger::warn("tray", &format!("Failed to update tray tooltip: {err}"));
            }
        }
        if let Some(toggle_item) = &self.toggle_item {
            toggle_item.set_text(&toggle_text);
        }
        if let Some(quit_item) = &self.quit_item {
            quit_item.set_text(&strings.tray.quit);
        }
    }

    /// Re-registers the global show/hide shortcut live, rolling back to the previous hotkey on failure.
    ///
    /// # Errors
    ///
    /// Returns a localized user-facing error message if `GlobalHotKeyManager` rejects the shortcut.
    pub fn rebind_global_hotkey(
        &mut self,
        binding: ShortcutBinding,
        locale: LocaleCode,
    ) -> Result<(), String> {
        let hotkey_label = binding.format();
        let next_hotkey = binding.to_global_hotkey();

        if self.active_hotkey == Some(next_hotkey) && self.hotkey_active {
            self.sync_locale(locale, binding);
            return Ok(());
        }

        let Some(manager) = &self.hotkey_manager else {
            return Err(format_hotkey_template(
                &dict(locale).app.hotkey_unavailable,
                &hotkey_label,
            ));
        };

        let previous = self.active_hotkey;
        if let Some(old) = previous {
            if let Err(err) = manager.unregister(old) {
                logger::warn(
                    "shortcut",
                    &format!("Failed to unregister prior hotkey: {err}"),
                );
            }
        }

        match manager.register(next_hotkey) {
            Ok(()) => {
                self.active_hotkey = Some(next_hotkey);
                self.hotkey_active = true;
                self.sync_locale(locale, binding);
                logger::info(
                    "shortcut",
                    &format!("Rebound global shortcut to {hotkey_label}"),
                );
                Ok(())
            }
            Err(err) => {
                logger::warn(
                    "shortcut",
                    &format!("Could not rebind global shortcut to {hotkey_label}: {err}"),
                );
                if let Some(old) = previous {
                    if manager.register(old).is_ok() {
                        self.active_hotkey = Some(old);
                        self.hotkey_active = true;
                    } else {
                        self.active_hotkey = None;
                        self.hotkey_active = false;
                    }
                } else {
                    self.active_hotkey = None;
                    self.hotkey_active = false;
                }
                Err(format_hotkey_template(
                    &dict(locale).app.hotkey_unavailable,
                    &hotkey_label,
                ))
            }
        }
    }
}

fn install_event_handlers() {
    TrayIconEvent::set_event_handler(Some(|event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            dispatch_desktop_event(DesktopEvent::ToggleWindow);
        }
    }));

    MenuEvent::set_event_handler(Some(Arc::new(|event: MenuEvent| match event.id.as_ref() {
        "toggle" => dispatch_desktop_event(DesktopEvent::ToggleWindow),
        "quit" => dispatch_desktop_event(DesktopEvent::Quit),
        _ => {}
    })));

    GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
        if event.state == HotKeyState::Pressed {
            dispatch_desktop_event(DesktopEvent::ToggleWindow);
        }
    }));
}

/// Copies UTF-8 text to the system clipboard.
///
/// # Errors
///
/// Returns an error description if opening or writing the OS clipboard fails.
pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|err| err.to_string())?;
    clipboard
        .set_text(text.to_owned())
        .map_err(|err| err.to_string())
}

/// Event-driven subscription delivering tray clicks, tray menu selections, single-instance wake-ups,
/// and global shortcut presses.
pub fn desktop_event_subscription() -> Subscription<DesktopEvent> {
    Subscription::run(|| {
        iced::stream::channel(32, async |mut output| {
            let (tx, mut rx) = unbounded::<DesktopEvent>();
            if let Ok(mut bus) = event_bus().lock() {
                for event in bus.pending.drain(..) {
                    let _ = tx.unbounded_send(event);
                }
                bus.tx = Some(tx);
            }

            while let Some(event) = rx.next().await {
                if output.send(event).await.is_err() {
                    break;
                }
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_png_icons_decode_to_valid_rgba() {
        assert!(decode_png_rgba(ICON_32_PNG).is_some());
        assert!(decode_png_rgba(ICON_128_PNG).is_some());
        assert!(load_window_icon().is_some());
    }

    #[test]
    fn event_bus_buffers_pre_subscription_events() {
        let before = event_bus().lock().map_or(0, |b| b.pending.len());
        dispatch_desktop_event(DesktopEvent::ShowWindow);
        let after = event_bus().lock().map_or(0, |b| b.pending.len());
        assert_eq!(after, before + 1);
    }
}
