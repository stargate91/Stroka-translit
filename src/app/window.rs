//! Window visibility, sizing, minimize/maximize sync, and titlebar drag state machine.

use iced::widget::{operation, scrollable};
use iced::{window, Point, Size, Task};

use crate::ui::{self, Message};

/// Logical visibility state tracked by `StrokaApp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowVisibility {
    Visible,
    Minimized,
    Hidden,
}

#[derive(Debug, Clone, Copy, Default)]
enum TitlebarDragState {
    #[default]
    Idle,
    Pressed {
        origin: Option<Point>,
    },
}

/// Encapsulates window geometry, visibility/minimized state, and titlebar drag thresholds.
pub struct WindowController {
    id: window::Id,
    visibility: WindowVisibility,
    size: Size,
    maximized: bool,
    maximized_check_pending: bool,
    drag: TitlebarDragState,
    cursor: Option<Point>,
}

impl WindowController {
    /// Creates a window controller initialized with `initial_size` and visibility mode.
    #[must_use]
    pub const fn new(id: window::Id, initial_size: Size, start_hidden: bool) -> Self {
        Self {
            id,
            visibility: if start_hidden {
                WindowVisibility::Hidden
            } else {
                WindowVisibility::Visible
            },
            size: initial_size,
            maximized: false,
            maximized_check_pending: false,
            drag: TitlebarDragState::Idle,
            cursor: None,
        }
    }

    #[must_use]
    pub const fn id(&self) -> window::Id {
        self.id
    }

    #[must_use]
    pub const fn visibility(&self) -> WindowVisibility {
        self.visibility
    }

    #[must_use]
    pub const fn size(&self) -> Size {
        self.size
    }

    #[must_use]
    pub const fn maximized(&self) -> bool {
        self.maximized
    }

    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        !matches!(self.drag, TitlebarDragState::Idle)
    }

    /// Returns `true` when a tray/hotkey toggle check should restore and focus the window instead of hiding it.
    #[must_use]
    pub const fn should_show_on_toggle(&self, os_minimized: Option<bool>) -> bool {
        !matches!(self.visibility, WindowVisibility::Visible) || matches!(os_minimized, Some(true))
    }

    /// Queries OS minimized status when a visible window is toggled from tray/global hotkey.
    pub fn check_minimized_for_toggle(&self) -> Task<Message> {
        window::is_minimized(self.id).map(Message::ToggleCheckedMinimized)
    }

    /// Records non-zero resize events and schedules OS minimize/maximize reconciliation queries.
    pub fn on_resized(&mut self, id: window::Id, size: Size) -> Task<Message> {
        let valid_size = size.width > 0.0 && size.height > 0.0;
        if valid_size {
            self.size = size;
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

    pub const fn on_maximized_checked(&mut self, maximized: bool) {
        self.maximized_check_pending = false;
        self.maximized = maximized;
    }

    pub const fn on_minimized_checked(&mut self, os_minimized: Option<bool>) {
        if matches!(self.visibility, WindowVisibility::Minimized)
            && matches!(os_minimized, Some(false))
        {
            self.visibility = WindowVisibility::Visible;
        }
    }

    pub fn hide(&mut self) -> Task<Message> {
        self.visibility = WindowVisibility::Hidden;
        window::set_mode(self.id, window::Mode::Hidden)
    }

    pub fn minimize(&mut self) -> Task<Message> {
        self.visibility = WindowVisibility::Minimized;
        window::minimize(self.id, true)
    }

    pub fn show(
        &mut self,
        editor_id: &iced::widget::Id,
        editor_scroll_id: &iced::widget::Id,
    ) -> Task<Message> {
        self.visibility = WindowVisibility::Visible;
        Task::batch([
            window::set_mode(self.id, window::Mode::Windowed),
            window::minimize(self.id, false),
            window::gain_focus(self.id),
            operation::focus(editor_id.clone()),
            operation::snap_to(editor_scroll_id.clone(), scrollable::RelativeOffset::END),
        ])
    }

    pub fn toggle_maximize(&mut self) -> Task<Message> {
        self.drag = TitlebarDragState::Idle;
        Task::batch([
            window::toggle_maximize(self.id),
            window::is_maximized(self.id).map(Message::MaximizedChecked),
        ])
    }

    pub fn drag_resize(&mut self, direction: window::Direction) -> Task<Message> {
        self.drag = TitlebarDragState::Idle;
        window::drag_resize(self.id, direction)
    }

    pub const fn on_titlebar_pressed(&mut self) {
        self.drag = TitlebarDragState::Pressed {
            origin: self.cursor,
        };
    }

    pub fn on_titlebar_moved(&mut self, pos: Point) -> Task<Message> {
        self.cursor = Some(pos);
        if let TitlebarDragState::Pressed { origin } = &mut self.drag {
            match origin {
                Some(start)
                    if ui::exceeds_drag_threshold(*start, pos, ui::TITLEBAR_DRAG_THRESHOLD_PX) =>
                {
                    self.drag = TitlebarDragState::Idle;
                    self.cursor = None;
                    return window::drag(self.id);
                }
                None => {
                    *origin = Some(pos);
                }
                Some(_) => {}
            }
        }
        Task::none()
    }

    pub const fn on_titlebar_released(&mut self) {
        self.drag = TitlebarDragState::Idle;
        self.cursor = None;
    }

    pub fn sync_min_size_and_focus(
        &mut self,
        min_size: Size,
        editor_id: &iced::widget::Id,
    ) -> Task<Message> {
        let mut tasks = vec![
            window::set_min_size(self.id, Some(min_size)),
            operation::focus(editor_id.clone()),
        ];
        if !self.maximized
            && (self.size.width < min_size.width || self.size.height < min_size.height)
        {
            let target = Size::new(
                self.size.width.max(min_size.width),
                self.size.height.max(min_size.height),
            );
            self.size = target;
            tasks.push(window::resize(self.id, target));
        }
        Task::batch(tasks)
    }

    pub fn set_always_on_top(&self, enabled: bool) -> Task<Message> {
        let level = if enabled {
            window::Level::AlwaysOnTop
        } else {
            window::Level::Normal
        };
        window::set_level(self.id, level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titlebar_drag_threshold_and_minimize_restore_behave_consistently() {
        let mut win = WindowController::new(window::Id::unique(), Size::new(600.0, 450.0), false);

        let _ = win.on_titlebar_moved(Point::new(50.0, 10.0));
        win.on_titlebar_pressed();
        assert!(win.is_dragging());
        let _ = win.on_titlebar_moved(Point::new(52.0, 11.0));
        assert!(win.is_dragging());
        let _ = win.on_titlebar_moved(Point::new(55.0, 10.0));
        assert!(!win.is_dragging());

        let _ = win.minimize();
        assert_eq!(win.visibility(), WindowVisibility::Minimized);
        let _ = win.on_resized(win.id(), Size::new(0.0, 0.0));
        assert!((win.size().width - 600.0).abs() < f32::EPSILON);
        win.on_minimized_checked(Some(true));
        assert_eq!(win.visibility(), WindowVisibility::Minimized);
        win.on_minimized_checked(Some(false));
        assert_eq!(win.visibility(), WindowVisibility::Visible);

        let _ = win.minimize();
        assert!(win.should_show_on_toggle(None));
        win.on_minimized_checked(Some(false));
        assert!(!win.should_show_on_toggle(Some(false)));
    }
}
