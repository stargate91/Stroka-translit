use std::{
    fmt::Display,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    time::Duration,
};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Runtime, WebviewWindow, WindowEvent};

use crate::logger;

pub(crate) struct AlwaysOnTopState {
    pub(crate) enabled: AtomicBool,
    pub(crate) generation: AtomicU64,
}

impl AlwaysOnTopState {
    pub(crate) fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            generation: AtomicU64::new(0),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct DragOrigin {
    cursor_x: f64,
    cursor_y: f64,
    win_x: i32,
    win_y: i32,
}

pub(crate) struct DragState(pub(crate) Mutex<Option<DragOrigin>>);

impl DragState {
    pub(crate) fn new() -> Self {
        Self(Mutex::new(None))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ScreenRect {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
}

impl ScreenRect {
    pub(crate) fn has_visible_overlap(self, monitor: Self) -> bool {
        let wx1 = self.x.saturating_add(self.w);
        let wy1 = self.y.saturating_add(self.h);
        let mx1 = monitor.x.saturating_add(monitor.w);
        let my1 = monitor.y.saturating_add(monitor.h);
        let overlap_x = wx1.min(mx1).saturating_sub(self.x.max(monitor.x));
        let overlap_y = wy1.min(my1).saturating_sub(self.y.max(monitor.y));
        overlap_x >= 80 && overlap_y >= 36
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ToggleAction {
    Hide,
    ShowAndFocus,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RecoveryAction {
    None,
    RestoreDefaultSize,
    Recenter,
}

pub(crate) fn decide_toggle_action(visible: bool, focused: bool) -> ToggleAction {
    if visible && focused {
        ToggleAction::Hide
    } else {
        ToggleAction::ShowAndFocus
    }
}

pub(crate) fn should_allow_drag(
    maximized: bool,
    visible: bool,
    minimized: bool,
    pos_x: i32,
    pos_y: i32,
) -> bool {
    !maximized && visible && !minimized && pos_x > -10_000 && pos_y > -10_000
}

pub(crate) fn decide_recovery_action(rect: ScreenRect, monitors: &[ScreenRect]) -> RecoveryAction {
    if rect.w < 200 || rect.h < 150 {
        return RecoveryAction::RestoreDefaultSize;
    }
    if rect.x <= -10_000 || rect.y <= -10_000 {
        return RecoveryAction::Recenter;
    }
    if !monitors.is_empty() && !monitors.iter().any(|m| rect.has_visible_overlap(*m)) {
        return RecoveryAction::Recenter;
    }
    RecoveryAction::None
}

fn log_err<E: Display>(context: &str, result: Result<(), E>) {
    if let Err(err) = result {
        logger::warn("window", &format!("{context}: {err}"));
    }
}

fn unwrap_or_log<T, E: Display>(context: &str, result: Result<T, E>, fallback: T) -> T {
    match result {
        Ok(val) => val,
        Err(err) => {
            logger::warn("window", &format!("{context}: {err}"));
            fallback
        }
    }
}

fn is_window_unminimized_and_visible<R: Runtime>(win: &WebviewWindow<R>) -> bool {
    unwrap_or_log("is_visible", win.is_visible(), false)
        && !unwrap_or_log("is_minimized", win.is_minimized(), true)
}

fn monitor_rects<R: Runtime>(win: &WebviewWindow<R>) -> Vec<ScreenRect> {
    let monitors = match win.available_monitors() {
        Ok(monitors) => monitors,
        Err(err) => {
            logger::warn("window", &format!("available_monitors failed: {err}"));
            return Vec::new();
        }
    };
    monitors
        .into_iter()
        .map(|monitor| {
            let mpos = monitor.position();
            let msize = monitor.size();
            ScreenRect {
                x: mpos.x,
                y: mpos.y,
                w: i32::try_from(msize.width).unwrap_or(i32::MAX),
                h: i32::try_from(msize.height).unwrap_or(i32::MAX),
            }
        })
        .collect()
}

pub(crate) fn is_rect_on_any_monitor<R: Runtime>(win: &WebviewWindow<R>, rect: ScreenRect) -> bool {
    if rect.x <= -10_000 || rect.y <= -10_000 {
        return false;
    }
    let monitors = monitor_rects(win);
    if monitors.is_empty() {
        return true;
    }
    monitors
        .iter()
        .any(|monitor| rect.has_visible_overlap(*monitor))
}

pub(crate) fn ensure_on_screen<R: Runtime>(win: &WebviewWindow<R>) {
    if !is_window_unminimized_and_visible(win) {
        return;
    }
    let Ok(pos) = win
        .outer_position()
        .map_err(|err| logger::warn("window", &format!("outer_position (bounds): {err}")))
    else {
        return;
    };
    let Ok(size) = win
        .outer_size()
        .map_err(|err| logger::warn("window", &format!("outer_size (bounds): {err}")))
    else {
        return;
    };
    let rect = ScreenRect {
        x: pos.x,
        y: pos.y,
        w: i32::try_from(size.width).unwrap_or(600),
        h: i32::try_from(size.height).unwrap_or(450),
    };
    let monitors = monitor_rects(win);

    match decide_recovery_action(rect, &monitors) {
        RecoveryAction::None => {}
        RecoveryAction::RestoreDefaultSize => {
            logger::warn(
                "window",
                &format!(
                    "Collapsed window size ({}x{}) detected; restoring default 600x450",
                    rect.w, rect.h
                ),
            );
            log_err(
                "set_size (recover)",
                win.set_size(tauri::LogicalSize::new(600.0, 450.0)),
            );
            log_err("center (recover)", win.center());
        }
        RecoveryAction::Recenter => {
            logger::warn(
                "window",
                &format!(
                    "Off-screen window rect ({}, {} {}x{}) detected; recentering",
                    rect.x, rect.y, rect.w, rect.h
                ),
            );
            log_err("center (offscreen)", win.center());
        }
    }
}

fn force_always_on_top<R: Runtime>(win: &WebviewWindow<R>, enabled: bool) {
    if enabled {
        if !is_window_unminimized_and_visible(win) {
            return;
        }
        // tao skips SetWindowPos when ALWAYS_ON_TOP is already cached as true, so cycle
        // false -> true to unconditionally restore the HWND to the top of the topmost Z-order.
        log_err(
            "set_always_on_top(false) cycle",
            win.set_always_on_top(false),
        );
        log_err("set_always_on_top(true) cycle", win.set_always_on_top(true));
    } else {
        log_err("set_always_on_top(false)", win.set_always_on_top(false));
    }
}

fn reassert_always_on_top_if_enabled<R: Runtime>(win: &WebviewWindow<R>) {
    let state = win.state::<AlwaysOnTopState>();
    if state.enabled.load(Ordering::SeqCst) && is_window_unminimized_and_visible(win) {
        force_always_on_top(win, true);
    }
}

pub(crate) fn show_and_focus_main<R: Runtime>(app: &AppHandle<R>) {
    let Some(win) = app.get_webview_window("main") else {
        logger::warn("window", "show_and_focus_main: 'main' window not found");
        return;
    };
    log_err("unminimize", win.unminimize());
    log_err("show", win.show());
    ensure_on_screen(&win);
    log_err("set_focus", win.set_focus());
    log_err("emit focus-editor", win.emit("focus-editor", ()));
    log_err("emit theme-changed", win.emit("theme-changed", ()));
    reassert_always_on_top_if_enabled(&win);
    logger::debug("window", "Main window shown and focused");
}

pub(crate) fn toggle_main_window<R: Runtime>(app: &AppHandle<R>) {
    let Some(win) = app.get_webview_window("main") else {
        logger::warn("window", "toggle_main_window: 'main' window not found");
        return;
    };
    let is_visible = unwrap_or_log("is_visible (toggle)", win.is_visible(), false);
    let is_focused = unwrap_or_log("is_focused (toggle)", win.is_focused(), false);
    match decide_toggle_action(is_visible, is_focused) {
        ToggleAction::Hide => {
            log_err("hide (toggle)", win.hide());
            logger::debug("window", "Main window hidden via toggle");
        }
        ToggleAction::ShowAndFocus => {
            show_and_focus_main(app);
        }
    }
}

pub(crate) fn attach_window_handlers<R: Runtime>(win: &WebviewWindow<R>) {
    let win_clone = win.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            log_err("hide on close request", win_clone.hide());
            logger::debug("window", "Main window hidden on close request");
        }
        WindowEvent::Focused(false) => {
            let state = win_clone.state::<AlwaysOnTopState>();
            if state.enabled.load(Ordering::SeqCst) && is_window_unminimized_and_visible(&win_clone)
            {
                let gen_token = state
                    .generation
                    .fetch_add(1, Ordering::SeqCst)
                    .wrapping_add(1);
                let delayed_win = win_clone.clone();
                // Wait briefly before reasserting topmost so native taskbar minimize completes first
                // and does not get interrupted while HWND rect is at (-32000, -32000).
                std::thread::spawn(move || {
                    for delay_ms in [80_u64, 180_u64] {
                        std::thread::sleep(Duration::from_millis(delay_ms));
                        let delayed_state = delayed_win.state::<AlwaysOnTopState>();
                        if delayed_state.generation.load(Ordering::SeqCst) != gen_token
                            || !delayed_state.enabled.load(Ordering::SeqCst)
                            || !is_window_unminimized_and_visible(&delayed_win)
                        {
                            break;
                        }
                        force_always_on_top(&delayed_win, true);
                    }
                });
            }
        }
        WindowEvent::Focused(true) => {
            ensure_on_screen(&win_clone);
            log_err("emit theme-changed", win_clone.emit("theme-changed", ()));
        }
        _ => {}
    });
}

#[tauri::command]
pub fn hide_main_window<R: Runtime>(window: WebviewWindow<R>) {
    log_err("hide_main_window", window.hide());
    logger::debug("window", "Main window hidden by command");
}

#[tauri::command]
pub fn set_always_on_top<R: Runtime>(
    window: WebviewWindow<R>,
    state: tauri::State<'_, AlwaysOnTopState>,
    enabled: bool,
) {
    state.enabled.store(enabled, Ordering::SeqCst);
    state.generation.fetch_add(1, Ordering::SeqCst);
    force_always_on_top(&window, enabled);
    logger::info("window", &format!("Always-on-top set to {enabled}"));
}

#[tauri::command]
pub fn begin_window_drag<R: Runtime>(window: WebviewWindow<R>, drag: tauri::State<'_, DragState>) {
    let Ok(cursor) = window
        .cursor_position()
        .map_err(|err| logger::warn("drag", &format!("cursor_position failed: {err}")))
    else {
        return;
    };
    let Ok(pos) = window
        .outer_position()
        .map_err(|err| logger::warn("drag", &format!("outer_position failed: {err}")))
    else {
        return;
    };
    let is_max = unwrap_or_log("is_maximized (drag)", window.is_maximized(), false);
    let is_vis = unwrap_or_log("is_visible (drag)", window.is_visible(), false);
    let is_min = unwrap_or_log("is_minimized (drag)", window.is_minimized(), true);
    if !should_allow_drag(is_max, is_vis, is_min, pos.x, pos.y) {
        logger::warn(
            "drag",
            &format!(
                "Ignoring drag start (max={is_max}, vis={is_vis}, min={is_min}, pos=({}, {}))",
                pos.x, pos.y
            ),
        );
        return;
    }
    match drag.0.lock() {
        Ok(mut guard) => {
            *guard = Some(DragOrigin {
                cursor_x: cursor.x,
                cursor_y: cursor.y,
                win_x: pos.x,
                win_y: pos.y,
            });
        }
        Err(err) => logger::error("drag", &format!("DragState lock poisoned: {err}")),
    }
}

#[allow(clippy::cast_possible_truncation)]
#[tauri::command]
pub fn step_window_drag<R: Runtime>(window: WebviewWindow<R>, drag: tauri::State<'_, DragState>) {
    if !is_window_unminimized_and_visible(&window) {
        return;
    }
    let origin = match drag.0.lock() {
        Ok(guard) => *guard,
        Err(err) => {
            logger::error("drag", &format!("DragState lock poisoned on step: {err}"));
            return;
        }
    };
    let Some(orig) = origin else {
        return;
    };
    match window.cursor_position() {
        Ok(cursor) => {
            let dx = (cursor.x - orig.cursor_x).round() as i32;
            let dy = (cursor.y - orig.cursor_y).round() as i32;
            let next_x = orig.win_x + dx;
            let next_y = orig.win_y + dy;
            let (w, h) = match window.outer_size() {
                Ok(sz) => (
                    i32::try_from(sz.width).unwrap_or(600),
                    i32::try_from(sz.height).unwrap_or(450),
                ),
                Err(err) => {
                    logger::warn("drag", &format!("outer_size failed on drag step: {err}"));
                    (600, 450)
                }
            };
            if is_rect_on_any_monitor(
                &window,
                ScreenRect {
                    x: next_x,
                    y: next_y,
                    w,
                    h,
                },
            ) {
                log_err(
                    "set_position (drag)",
                    window.set_position(PhysicalPosition::new(next_x, next_y)),
                );
            }
        }
        Err(err) => logger::warn("drag", &format!("cursor_position step failed: {err}")),
    }
}

#[tauri::command]
pub fn end_window_drag(drag: tauri::State<'_, DragState>) {
    match drag.0.lock() {
        Ok(mut guard) => *guard = None,
        Err(err) => logger::error("drag", &format!("DragState lock poisoned on end: {err}")),
    }
}
