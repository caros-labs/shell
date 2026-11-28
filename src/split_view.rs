//! Gesture-driven split placement and deferred client resizing.
use crate::{Shell, layout::Rect};

#[derive(Clone, Copy)]
pub struct DividerDrag {
    pub ratio: u8,
}

impl Shell {
    pub fn split_app(&mut self, side: usize) {
        if side > 1
            || self.workspace.home
            || self.switcher.active()
            || self.workspace.panes[self.workspace.focused].is_none()
        {
            return;
        }
        if self.layout.content.width < 488 {
            self.panel.message = "Make the window wider to use two apps.".into();
            return;
        }
        self.divider_drag = None;
        self.transition = None;
        self.workspace.move_to(self.workspace.focused, side, None);
        if self.workspace.panes[1 - side].is_none() {
            self.workspace.focused = 1 - side;
        }
        self.panel.previous.clear();
        self.resize_windows();
    }

    pub fn divider_rect(&self) -> Option<Rect> {
        if self.switcher.active() || self.transition.is_some() {
            return None;
        }
        let panes = self.pane_rects();
        if panes.len() != 2 {
            return None;
        }
        let left = panes[0].1;
        Some(Rect {
            x: left.x + left.width - 14,
            y: left.y,
            width: 36,
            height: (left.height - 24).max(1),
        })
    }

    pub fn drag_divider(&mut self, x: f64) {
        let Some(drag) = &mut self.divider_drag else {
            return;
        };
        let content = self.layout.content;
        drag.ratio = (((x - content.x as f64 - 4.) / (content.width - 8) as f64 * 100.)
            .round()
            .clamp(25., 75.)) as u8;
        self.panel.previous.clear();
    }

    pub fn finish_divider(&mut self, commit: bool) {
        let Some(drag) = self.divider_drag.take() else {
            return;
        };
        if commit && self.workspace.ratio != drag.ratio {
            self.workspace.ratio = drag.ratio;
            self.resize_windows();
        }
        self.panel.previous.clear();
    }
}
