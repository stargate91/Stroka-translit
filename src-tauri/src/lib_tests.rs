use std::{
    env, fs,
    path::PathBuf,
    sync::{atomic::Ordering, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use tauri::{
    test::{get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime},
    App, Manager, PhysicalPosition, WebviewWindow, WebviewWindowBuilder,
};

use crate::{
    logger, theme,
    window_ops::{
        self, attach_window_handlers, decide_recovery_action, decide_toggle_action,
        is_rect_on_any_monitor, should_allow_drag, AlwaysOnTopState, DragOrigin, DragState,
        RecoveryAction, ScreenRect, ToggleAction,
    },
};

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn make_test_app(
) -> Result<(App<MockRuntime>, WebviewWindow<MockRuntime>), Box<dyn std::error::Error>> {
    let app = mock_builder()
        .manage(AlwaysOnTopState::new())
        .manage(DragState::new())
        .invoke_handler(tauri::generate_handler![
            window_ops::hide_main_window,
            window_ops::set_always_on_top,
            window_ops::begin_window_drag,
            window_ops::step_window_drag,
            window_ops::end_window_drag,
            theme::read_user_theme,
            crate::log_frontend_event
        ])
        .build(mock_context(noop_assets()))?;

    let win = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    attach_window_handlers(&win);
    Ok((app, win))
}

fn ipc_call(
    win: &WebviewWindow<MockRuntime>,
    cmd: &str,
    body: tauri::ipc::InvokeBody,
) -> Result<tauri::ipc::InvokeResponseBody, Box<dyn std::error::Error>> {
    let url = "http://tauri.localhost".parse()?;
    let res = get_ipc_response(
        win,
        tauri::webview::InvokeRequest {
            cmd: cmd.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url,
            body,
            headers: tauri::http::HeaderMap::new(),
            invoke_key: tauri::test::INVOKE_KEY.to_string(),
        },
    )
    .map_err(|err| format!("IPC '{cmd}' failed: {err:?}"))?;
    Ok(res)
}

fn drag_origin(app: &App<MockRuntime>) -> Result<Option<DragOrigin>, String> {
    let drag = app.state::<DragState>();
    let guard = drag.0.lock().map_err(|e| format!("lock: {e}"))?;
    Ok(*guard)
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!("stroka_e2e_{tag}_{}_{nanos}", std::process::id()))
}

#[test]
fn e2e_30_toggle_main_window_shows_hidden_focuses_unfocused_and_hides_focused() {
    assert_eq!(
        decide_toggle_action(false, false),
        ToggleAction::ShowAndFocus
    );
    assert_eq!(
        decide_toggle_action(false, true),
        ToggleAction::ShowAndFocus
    );
    assert_eq!(
        decide_toggle_action(true, false),
        ToggleAction::ShowAndFocus
    );
    assert_eq!(decide_toggle_action(true, true), ToggleAction::Hide);
}

#[test]
fn e2e_31_hide_command_via_ipc_executes_cleanly() -> Result<(), Box<dyn std::error::Error>> {
    let (_app, win) = make_test_app()?;
    let _ = ipc_call(&win, "hide_main_window", tauri::ipc::InvokeBody::default())?;
    Ok(())
}

#[test]
fn e2e_32_always_on_top_state_and_generation_update_in_heap(
) -> Result<(), Box<dyn std::error::Error>> {
    let (app, win) = make_test_app()?;
    win.show()?;

    let _ = ipc_call(
        &win,
        "set_always_on_top",
        serde_json::json!({ "enabled": true }).into(),
    )?;
    let state = app.state::<AlwaysOnTopState>();
    assert!(state.enabled.load(Ordering::SeqCst));
    let gen1 = state.generation.load(Ordering::SeqCst);
    assert!(gen1 >= 1);

    let _ = ipc_call(
        &win,
        "set_always_on_top",
        serde_json::json!({ "enabled": false }).into(),
    )?;
    assert!(!state.enabled.load(Ordering::SeqCst));
    assert!(state.generation.load(Ordering::SeqCst) > gen1);
    Ok(())
}

#[test]
fn e2e_33_minimized_window_is_guarded_from_always_on_top_and_drag() {
    assert!(!should_allow_drag(false, true, true, 100, 100));
    assert!(!should_allow_drag(false, true, false, -32_000, -32_000));
}

#[test]
fn e2e_34_drag_refuses_maximized_window() {
    assert!(!should_allow_drag(true, true, false, 0, 0));
}

#[test]
fn e2e_35_drag_refuses_hidden_window_and_allows_normal_visible_window() {
    assert!(!should_allow_drag(false, false, false, 150, 150));
    assert!(should_allow_drag(false, true, false, 150, 150));
}

#[test]
fn e2e_36_drag_lifecycle_captures_and_clears_origin_in_heap(
) -> Result<(), Box<dyn std::error::Error>> {
    let (app, win) = make_test_app()?;
    win.show()?;
    win.set_position(PhysicalPosition::new(220, 140))?;

    let _ = ipc_call(&win, "begin_window_drag", tauri::ipc::InvokeBody::default())?;
    assert!(drag_origin(&app)?.is_some());
    let _ = ipc_call(&win, "end_window_drag", tauri::ipc::InvokeBody::default())?;
    assert!(drag_origin(&app)?.is_none());
    Ok(())
}

#[test]
fn e2e_37_drag_edge_clamping_keeps_minimum_visible_titlebar_overlap() {
    let primary = ScreenRect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    let valid_near_right = ScreenRect {
        x: 1840,
        y: 100,
        w: 600,
        h: 450,
    };
    let pushed_too_far_right = ScreenRect {
        x: 1880,
        y: 100,
        w: 600,
        h: 450,
    };
    assert!(valid_near_right.has_visible_overlap(primary));
    assert!(!pushed_too_far_right.has_visible_overlap(primary));
}

#[test]
fn e2e_38_unplugged_secondary_monitor_triggers_offscreen_detection() {
    let secondary = ScreenRect {
        x: 1920,
        y: 0,
        w: 1920,
        h: 1080,
    };
    let win_on_secondary = ScreenRect {
        x: 2100,
        y: 200,
        w: 600,
        h: 450,
    };
    let primary_only = ScreenRect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    assert!(win_on_secondary.has_visible_overlap(secondary));
    assert!(!win_on_secondary.has_visible_overlap(primary_only));
}

#[test]
fn e2e_39_minimized_minus_32000_sentinel_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let (_app, win) = make_test_app()?;
    assert!(!is_rect_on_any_monitor(
        &win,
        ScreenRect {
            x: -32_000,
            y: -32_000,
            w: 600,
            h: 450
        }
    ));
    Ok(())
}

#[test]
fn e2e_40_collapsed_tiny_window_recovers_to_default_size() {
    let primary = [ScreenRect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    }];
    assert_eq!(
        decide_recovery_action(
            ScreenRect {
                x: 100,
                y: 100,
                w: 80,
                h: 40,
            },
            &primary
        ),
        RecoveryAction::RestoreDefaultSize
    );
    assert_eq!(
        decide_recovery_action(
            ScreenRect {
                x: -32_000,
                y: -32_000,
                w: 600,
                h: 450,
            },
            &primary
        ),
        RecoveryAction::Recenter
    );
    assert_eq!(
        decide_recovery_action(
            ScreenRect {
                x: 200,
                y: 150,
                w: 600,
                h: 450,
            },
            &primary
        ),
        RecoveryAction::None
    );
}

#[test]
fn e2e_41_xdg_theme_file_priority_over_home_dot_config() -> Result<(), Box<dyn std::error::Error>> {
    let _env_guard = ENV_LOCK.lock().map_err(|e| format!("env lock: {e}"))?;
    let base = unique_temp_dir("xdg_theme");
    let xdg_dir = base.join("xdg");
    let home_dir = base.join("home");
    fs::create_dir_all(xdg_dir.join("stroka"))?;
    fs::create_dir_all(home_dir.join(".config").join("stroka"))?;

    fs::write(
        xdg_dir.join("stroka").join("theme.css"),
        ":root { --bg-app: #123456; }",
    )?;
    fs::write(
        home_dir.join(".config").join("stroka").join("theme.css"),
        ":root { --bg-app: #654321; }",
    )?;

    let prev_xdg = env::var_os("XDG_CONFIG_HOME");
    let prev_home = env::var_os("HOME");
    env::set_var("XDG_CONFIG_HOME", &xdg_dir);
    env::set_var("HOME", &home_dir);

    let (_app, win) = make_test_app()?;
    let body = ipc_call(&win, "read_user_theme", tauri::ipc::InvokeBody::default())?;
    let css: Option<String> = body.deserialize()?;

    match prev_xdg {
        Some(v) => env::set_var("XDG_CONFIG_HOME", v),
        None => env::remove_var("XDG_CONFIG_HOME"),
    }
    match prev_home {
        Some(v) => env::set_var("HOME", v),
        None => env::remove_var("HOME"),
    }
    let _ = fs::remove_dir_all(&base);

    assert_eq!(css.as_deref(), Some(":root { --bg-app: #123456; }"));
    Ok(())
}

#[test]
fn e2e_42_oversized_theme_over_128kib_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let _env_guard = ENV_LOCK.lock().map_err(|e| format!("env lock: {e}"))?;
    let base = unique_temp_dir("big_theme");
    let xdg_dir = base.join("xdg");
    fs::create_dir_all(xdg_dir.join("stroka"))?;
    let big_css = "a".repeat(usize::try_from(theme::MAX_THEME_BYTES)? + 128);
    fs::write(xdg_dir.join("stroka").join("theme.css"), big_css)?;

    let prev_xdg = env::var_os("XDG_CONFIG_HOME");
    env::set_var("XDG_CONFIG_HOME", &xdg_dir);

    let (_app, win) = make_test_app()?;
    let body = ipc_call(&win, "read_user_theme", tauri::ipc::InvokeBody::default())?;
    let css: Option<String> = body.deserialize()?;

    match prev_xdg {
        Some(v) => env::set_var("XDG_CONFIG_HOME", v),
        None => env::remove_var("XDG_CONFIG_HOME"),
    }
    let _ = fs::remove_dir_all(&base);

    assert!(css.is_none());
    Ok(())
}

#[test]
fn e2e_43_log_frontend_event_ipc_persists_to_real_disk_log(
) -> Result<(), Box<dyn std::error::Error>> {
    let log_dir = unique_temp_dir("fe_log");
    let _ = logger::init(log_dir.clone());
    let target_log = logger::active_log_path().ok_or("active log path missing")?;

    let (_app, win) = make_test_app()?;
    let marker = format!("e2e-marker-{}", std::process::id());
    let _ = ipc_call(
        &win,
        "log_frontend_event",
        serde_json::json!({
            "level": "error",
            "source": "window.onerror",
            "message": marker
        })
        .into(),
    )?;

    let content = fs::read_to_string(&target_log)?;
    assert!(content.contains(&format!("[ERROR] [fe:window.onerror] {marker}")));
    let _ = fs::remove_dir_all(&log_dir);
    Ok(())
}

#[test]
fn e2e_44_sustained_rotation_stress_exceeds_max_bytes_cleanly(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = unique_temp_dir("rot_stress");
    let sink = logger::FileSink::new(dir.clone(), 16_384, 3);
    let payload = "X".repeat(2048);

    for idx in 0..40 {
        sink.append_line(&format!(
            "[2026-12-06T09:00:00.000Z] [INFO] [stress-{idx}] {payload}"
        ))?;
    }

    assert!(dir.join("stroka.log").exists());
    assert!(dir.join("stroka.1.log").exists());
    assert!(dir.join("stroka.2.log").exists());
    assert!(dir.join("stroka.3.log").exists());
    assert!(!dir.join("stroka.4.log").exists());
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}
