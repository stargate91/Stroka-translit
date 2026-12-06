use std::{
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WebviewWindow, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

struct AlwaysOnTopState {
    enabled: AtomicBool,
    generation: AtomicU64,
}

fn force_always_on_top(win: &WebviewWindow, enabled: bool) {
    if enabled {
        // tao skips SetWindowPos when ALWAYS_ON_TOP is already cached as true, so cycle
        // false -> true to unconditionally restore the HWND to the top of the topmost Z-order.
        let _ = win.set_always_on_top(false);
        let _ = win.set_always_on_top(true);
    } else {
        let _ = win.set_always_on_top(false);
    }
}

fn reassert_always_on_top_if_enabled(win: &WebviewWindow) {
    let state = win.state::<AlwaysOnTopState>();
    if state.enabled.load(Ordering::SeqCst) && win.is_visible().unwrap_or(false) {
        force_always_on_top(win, true);
    }
}

fn show_and_focus_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        let _ = win.emit("focus-editor", ());
        reassert_always_on_top_if_enabled(&win);
    }
}

fn toggle_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let is_visible = win.is_visible().unwrap_or(false);
        let is_focused = win.is_focused().unwrap_or(false);
        if is_visible && is_focused {
            let _ = win.hide();
        } else {
            show_and_focus_main(app);
        }
    }
}

#[tauri::command]
fn hide_main_window(window: WebviewWindow) {
    let _ = window.hide();
}

#[tauri::command]
fn set_always_on_top(
    window: WebviewWindow,
    state: tauri::State<'_, AlwaysOnTopState>,
    enabled: bool,
) {
    state.enabled.store(enabled, Ordering::SeqCst);
    state.generation.fetch_add(1, Ordering::SeqCst);
    force_always_on_top(&window, enabled);
}

fn attach_window_handlers(win: &WebviewWindow) {
    let win_clone = win.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = win_clone.hide();
        }
        WindowEvent::Focused(false) => {
            let state = win_clone.state::<AlwaysOnTopState>();
            if state.enabled.load(Ordering::SeqCst) && win_clone.is_visible().unwrap_or(false) {
                force_always_on_top(&win_clone, true);
                let gen_token = state
                    .generation
                    .fetch_add(1, Ordering::SeqCst)
                    .wrapping_add(1);
                let delayed_win = win_clone.clone();
                std::thread::spawn(move || {
                    for delay_ms in [60_u64, 160_u64] {
                        std::thread::sleep(Duration::from_millis(delay_ms));
                        let delayed_state = delayed_win.state::<AlwaysOnTopState>();
                        if delayed_state.generation.load(Ordering::SeqCst) != gen_token
                            || !delayed_state.enabled.load(Ordering::SeqCst)
                            || !delayed_win.is_visible().unwrap_or(false)
                        {
                            break;
                        }
                        force_always_on_top(&delayed_win, true);
                    }
                });
            }
        }
        WindowEvent::Resized(_) => {
            reassert_always_on_top_if_enabled(&win_clone);
        }
        _ => {}
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .manage(AlwaysOnTopState {
            enabled: AtomicBool::new(false),
            generation: AtomicU64::new(0),
        })
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_and_focus_main(app);
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_main_window(app);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            hide_main_window,
            set_always_on_top
        ])
        .setup(|app| {
            let toggle_item = MenuItem::with_id(
                app,
                "toggle",
                "Show or hide Stroka (Ctrl+Alt+T)",
                true,
                None::<&str>,
            )?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Stroka · Строка (Ctrl+Alt+T)")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => toggle_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _tray = tray_builder.build(app)?;

            if let Err(err) = app.global_shortcut().register("Ctrl+Alt+T") {
                eprintln!("Warning: could not register global shortcut Ctrl+Alt+T: {err}");
            }

            if let Some(win) = app.get_webview_window("main") {
                attach_window_handlers(&win);
            }

            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(err) = result {
        eprintln!("error while running Stroka application: {err}");
        std::process::exit(1);
    }
}
