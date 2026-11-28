//! Apply workspace decisions to Wayland geometry and keyboard focus.
use crate::{Shell, layout::Rect};
use smithay::utils::SERIAL_COUNTER;

impl Shell {
    pub fn app_body(&self, rect: Rect) -> Rect {
        let header = self
            .panel
            .theme
            .as_ref()
            .map_or(44, |t| t.app_header_height())
            .min((rect.height - 1).max(0));
        Rect {
            y: rect.y + header,
            height: (rect.height - header).max(1),
            ..rect
        }
    }

    pub fn focus_pane(&mut self, index: usize) {
        if index > 1 {
            return;
        }
        self.workspace.focused = index;
        let selected = self.workspace.panes[index].clone();
        for window in &self.windows {
            window.set_activated(selected.as_ref() == Some(window));
        }
        self.seat.get_keyboard().unwrap().set_focus(
            self,
            selected.and_then(|w| w.toplevel().map(|s| s.wl_surface().clone())),
            SERIAL_COUNTER.next_serial(),
        );
    }
    pub fn pane_at(&self, x: f64, y: f64) -> Option<usize> {
        self.workspace
            .rectangles(self.layout.content)
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(i, _)| i)
    }
    pub fn pane_body_at(&self, x: f64, y: f64) -> Option<usize> {
        self.workspace
            .rectangles(self.layout.content)
            .into_iter()
            .find(|(i, r)| self.workspace.panes[*i].is_some() && self.app_body(*r).contains(x, y))
            .map(|(i, _)| i)
    }
    pub fn pane_rects(&self) -> Vec<(usize, Rect)> {
        let mut preview = self.workspace.clone();
        if let Some(drag) = self.divider_drag {
            preview.ratio = drag.ratio;
        }
        preview.rectangles(self.layout.content)
    }
    pub fn workspace_action(&mut self, action: &str, index: usize) {
        if index > 1 {
            return;
        }
        if action == "pane-menu" {
            self.focus_pane(index);
            self.pane_menu = if self.pane_menu == Some(index) {
                None
            } else {
                Some(index)
            };
            return;
        }
        if action == "pane-pick" {
            self.workspace.focused = index;
            self.show_window(None);
            return;
        }
        let Some(window) = self.workspace.panes[index].clone() else {
            return;
        };
        match action {
            "pane-left" | "pane-right" => {
                if self.layout.content.width < 488 {
                    self.panel.message = "Make the CarOS window wider to use two panes.".into();
                    self.pane_menu = None;
                    return;
                }
                let other = self.windows.iter().rev().find(|w| **w != window).cloned();
                self.workspace
                    .move_to(index, usize::from(action == "pane-right"), other);
            }
            "pane-grow" => self.workspace.resize(index, true),
            "pane-shrink" => self.workspace.resize(index, false),
            "pane-expand" => self.workspace.expand(index),
            "pane-restore" => self.workspace.restore(),
            _ => return,
        }
        self.pane_menu = None;
        self.resize_windows();
    }
}
