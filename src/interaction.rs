//! Route Shell input to the theme; app input stays with the compositor seat.
use crate::Shell;
use caros_sdk::AppId;
impl Shell {
    pub fn owns_input(&self, x: f64, y: f64) -> bool {
        self.divider_drag.is_some()
            || self.divider_rect().is_some_and(|r| r.contains(x, y))
            || self.switcher.active()
            || self.transition.is_some()
            || self.pointer_captured
            || self.panel.menu.is_some()
            || self.pane_menu.is_some()
            || self
                .panel
                .theme
                .as_ref()
                .is_some_and(|t| t.pane_menu_visible() || t.overlay_contains(x, y))
            || self.pane_body_at(x, y).is_none()
    }
    fn task_at(&self, x: f64, y: f64) -> Option<AppId> {
        (0..self.layout.visible_rows())
            .find(|i| self.layout.app_row(*i).contains(x, y))
            .and_then(|i| self.panel.running().nth(i + self.panel.scroll))
            .map(|app| app.id)
    }
    pub fn begin_press(&mut self, x: f64, y: f64, right_click: bool) {
        if !right_click && self.divider_rect().is_some_and(|r| r.contains(x, y)) {
            self.divider_drag = Some(crate::split_view::DividerDrag {
                ratio: self.workspace.ratio,
            });
            self.panel.previous.clear();
            return;
        }
        // Moving app pixels must not receive clicks in their untransformed positions.
        if self.transition.is_some() && !self.layout.home().contains(x, y) {
            return;
        }
        if right_click {
            self.panel.menu = self.task_at(x, y);
        } else if let Some(theme) = &self.panel.theme {
            theme.pointer(x, y, "down");
        }
    }
    pub fn drag_chrome(&mut self, x: f64, y: f64) {
        if self.divider_drag.is_some() {
            self.drag_divider(x);
            return;
        }
        if let Some(theme) = &self.panel.theme {
            theme.pointer(x, y, "move");
        }
    }
    pub fn end_press(&mut self, x: f64, y: f64) {
        if self.divider_drag.is_some() {
            self.drag_divider(x);
            self.finish_divider(true);
            return;
        }
        if let Some(theme) = &self.panel.theme {
            theme.pointer(x, y, "up");
        }
    }
    pub fn scroll_chrome(&mut self, x: f64, y: f64, delta: f64) {
        if let Some(theme) = &self.panel.theme {
            theme.scroll(x, y, delta);
        }
    }
}
