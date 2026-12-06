mod logger;
mod theme;
mod window_ops;

#[cfg(test)]
#[path = "lib_tests.rs"]
mod e2e_tests;

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    Manager,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

struct TrayControls {
    tray: TrayIcon<tauri::Wry>,
    toggle_item: MenuItem<tauri::Wry>,
    quit_item: MenuItem<tauri::Wry>,
}

struct TrayMenuState(std::sync::Mutex<Option<TrayControls>>);
struct ShortcutStatusState(std::sync::atomic::AtomicBool);

#[tauri::command]
fn is_global_shortcut_active(state: tauri::State<'_, ShortcutStatusState>) -> bool {
    state.0.load(std::sync::atomic::Ordering::Relaxed)
}

#[tauri::command]
fn set_tray_locale(
    app: tauri::AppHandle,
    state: tauri::State<'_, TrayMenuState>,
    tooltip: String,
    toggle_label: String,
    quit_label: String,
    window_title: String,
) {
    match state.0.lock() {
        Ok(guard) => {
            if let Some(controls) = guard.as_ref() {
                if let Err(err) = controls.tray.set_tooltip(Some(&tooltip)) {
                    logger::warn("tray", &format!("Failed to update tray tooltip: {err}"));
                }
                if let Err(err) = controls.toggle_item.set_text(&toggle_label) {
                    logger::warn(
                        "tray",
                        &format!("Failed to update toggle menu label: {err}"),
                    );
                }
                if let Err(err) = controls.quit_item.set_text(&quit_label) {
                    logger::warn("tray", &format!("Failed to update quit menu label: {err}"));
                }
            } else {
                logger::warn(
                    "tray",
                    "set_tray_locale called before tray initialization completed",
                );
            }
        }
        Err(err) => logger::error("tray", &format!("TrayMenuState lock poisoned: {err}")),
    }
    if let Some(win) = app.get_webview_window("main") {
        if let Err(err) = win.set_title(&window_title) {
            logger::warn("window", &format!("Failed to update window title: {err}"));
        }
    } else {
        logger::warn("window", "set_tray_locale: 'main' window not found");
    }
}

#[tauri::command]
fn log_frontend_event(level: String, source: String, message: String) {
    let parsed_level = logger::Level::parse(&level);
    let trimmed_source = if source.trim().is_empty() {
        "frontend".to_string()
    } else {
        format!("fe:{source}")
    };
    logger::write(parsed_level, &trimmed_source, &message);
}

fn setup_app(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    match app.path().app_log_dir() {
        Ok(dir) => {
            if let Some(log_path) = logger::init(dir) {
                logger::info(
                    "startup",
                    &format!("Stroka started; rotating log at {}", log_path.display()),
                );
            }
        }
        Err(err) => {
            eprintln!("Warning: could not resolve app_log_dir: {err}");
        }
    }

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
            "toggle" => window_ops::toggle_main_window(app),
            "quit" => {
                logger::info("tray", "Quit requested from tray menu");
                app.exit(0);
            }
            other => logger::warn("tray", &format!("Unknown tray menu item clicked: {other}")),
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window_ops::toggle_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        tray_builder = tray_builder.icon(icon);
    } else {
        logger::warn("tray", "Default window icon missing for tray setup");
    }
    let tray = tray_builder.build(app)?;
    match app.state::<TrayMenuState>().0.lock() {
        Ok(mut guard) => {
            *guard = Some(TrayControls {
                tray,
                toggle_item,
                quit_item,
            });
        }
        Err(err) => logger::error("tray", &format!("TrayMenuState init lock poisoned: {err}")),
    }

    match app.global_shortcut().register("Ctrl+Alt+T") {
        Ok(()) => {
            app.state::<ShortcutStatusState>()
                .0
                .store(true, std::sync::atomic::Ordering::Relaxed);
            logger::info("shortcut", "Registered global shortcut Ctrl+Alt+T");
        }
        Err(err) => {
            app.state::<ShortcutStatusState>()
                .0
                .store(false, std::sync::atomic::Ordering::Relaxed);
            logger::error(
                "shortcut",
                &format!("Could not register global shortcut Ctrl+Alt+T: {err}"),
            );
        }
    }

    if let Some(win) = app.get_webview_window("main") {
        window_ops::attach_window_handlers(&win);
        window_ops::ensure_on_screen(&win);
    } else {
        logger::error("startup", "'main' webview window missing during setup");
    }

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    std::panic::set_hook(Box::new(|info| {
        logger::error("panic", &format!("Unhandled Rust panic: {info}"));
    }));

    let result = tauri::Builder::default()
        .manage(window_ops::AlwaysOnTopState::new())
        .manage(window_ops::DragState::new())
        .manage(TrayMenuState(std::sync::Mutex::new(None)))
        .manage(ShortcutStatusState(std::sync::atomic::AtomicBool::new(
            false,
        )))
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            logger::debug("single_instance", "Second instance activated main window");
            window_ops::show_and_focus_main(app);
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        window_ops::toggle_main_window(app);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            window_ops::hide_main_window,
            window_ops::set_always_on_top,
            window_ops::begin_window_drag,
            window_ops::step_window_drag,
            window_ops::end_window_drag,
            theme::read_user_theme,
            set_tray_locale,
            is_global_shortcut_active,
            log_frontend_event
        ])
        .setup(setup_app)
        .run(tauri::generate_context!());

    if let Err(err) = result {
        logger::error("startup", &format!("Error while running Stroka: {err}"));
        std::process::exit(1);
    }
}
