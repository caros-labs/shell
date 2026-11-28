use crate::{
    Shell,
    bridge::{Command, Update},
};
use caros_sdk::AppState;
use smithay::{
    desktop::Window,
    utils::SERIAL_COUNTER,
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};

fn external_id(window: &Window) -> Option<String> {
    with_states(window.toplevel()?.wl_surface(), |states| {
        states
            .data_map
            .get::<XdgToplevelSurfaceData>()?
            .lock()
            .ok()?
            .app_id
            .clone()
    })
}

impl Shell {
    pub fn window_app_id(&self, window: &Window) -> Option<caros_sdk::AppId> {
        let name = external_id(window)?;
        name.parse()
            .ok()
            .or_else(|| self.window_app_ids.get(&name).copied())
    }
    pub fn show_window(&mut self, selected: Option<Window>) {
        self.finish_divider(false);
        let overview_background = self.switcher.background.clone();
        if self.switcher.active()
            && let Some(id) = selected.as_ref().and_then(|w| self.window_app_id(w))
            && let Some(theme) = &self.panel.theme
            && let Some(preview) = theme.switcher_previews().into_iter().find(|p| p.id == id)
        {
            self.launch_origin = Some(preview.rect);
        }
        self.switcher.close();
        self.panel.previous.clear();
        self.panel.menu = None;
        self.pane_menu = None;
        let previous = self.transition.take();
        let was_home = self.workspace.home;
        let animate = !self.workspace.split
            && self
                .panel
                .theme
                .as_ref()
                .and_then(|t| t.launch_icon_size())
                .is_some();
        let moving = selected
            .clone()
            .or_else(|| self.workspace.panes[self.workspace.focused].clone());
        let origin = moving
            .as_ref()
            .and_then(|window| self.animation_origin(window));
        let home_snapshot = if let Some(background) = overview_background {
            Some(background)
        } else if let Some(previous) = &previous {
            Some(previous.home.clone())
        } else if animate && was_home && selected.is_some() {
            self.panel
                .theme
                .as_mut()
                .map(|t| t.snapshot(self.layout.width, self.layout.height))
        } else {
            previous.as_ref().map(|t| t.home.clone())
        };
        if let Some(window) = selected.clone() {
            if let Some(id) = self.window_app_id(&window) {
                self.switcher.mark_used(id);
            }
            self.workspace.select(window);
        } else {
            self.workspace.home = true;
        }
        self.resize_windows();
        if animate
            && was_home != self.workspace.home
            && let (Some(window), Some(origin)) = (moving, origin)
        {
            let body = self.app_body(self.layout.content);
            let closing = selected.is_none();
            let home = if closing {
                // Render Home once; the animation reuses this texture every frame.
                let _ = self.update_theme();
                self.panel
                    .theme
                    .as_mut()
                    .map(|t| t.snapshot(self.layout.width, self.layout.height))
            } else {
                home_snapshot
            };
            if let Some(home) = home {
                let from = previous
                    .as_ref()
                    .filter(|t| t.window == window)
                    .map(|t| t.pose(std::time::Instant::now()));
                let origin = if closing {
                    origin
                } else {
                    self.launch_origin.take().unwrap_or(origin)
                };
                self.transition = Some(crate::animation::Transition::new(
                    window, body, origin, home, closing, from,
                ));
                self.panel.previous.clear();
            }
        }
    }

    pub fn resize_windows(&mut self) {
        let mapped: Vec<_> = self.space.elements().cloned().collect();
        for window in &mapped {
            self.space.unmap_elem(window);
        }
        for (index, rect) in self.pane_rects() {
            if let Some(window) = &self.workspace.panes[index] {
                let body = self.app_body(rect);
                self.space
                    .map_element(window.clone(), (body.x, body.y), false);
                if let Some(surface) = window.toplevel() {
                    surface.with_pending_state(|state| {
                        state.size = Some((body.width, body.height).into());
                        state.bounds = state.size;
                        state.states.set(smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Maximized);
                    });
                    surface.send_pending_configure();
                }
            }
        }
        if self.workspace.home {
            for window in &self.windows {
                window.set_activated(false);
                if let Some(surface) = window.toplevel() {
                    surface.send_pending_configure();
                }
            }
            self.seat.get_keyboard().unwrap().set_focus(
                self,
                Option::<smithay::reexports::wayland_server::protocol::wl_surface::WlSurface>::None,
                SERIAL_COUNTER.next_serial(),
            );
        } else {
            self.focus_pane(self.workspace.focused);
        }
    }

    pub fn refresh_apps(&mut self) {
        while let Ok(update) = self.bridge.updates.try_recv() {
            match update {
                Update::Apps(apps) => {
                    if !self.panel.connected {
                        self.panel.message.clear();
                    }
                    self.panel.apps = apps;
                    self.panel.connected = true;
                }
                Update::Error(error) => {
                    self.panel.message = error;
                }
                Update::Offline(error) => {
                    self.panel.message = error;
                    self.panel.connected = false;
                }
            }
        }
        self.switcher
            .refresh_ids(self.panel.running().map(|a| a.id).collect());
        self.windows
            .retain(|w| w.toplevel().is_some_and(|s| s.alive()));
        let ready = self
            .windows
            .iter()
            .filter(|w| w.geometry().size.w > 0)
            .filter_map(|w| self.window_app_id(w))
            .collect();
        if self.switcher.ready != ready {
            self.switcher.ready = ready;
            self.panel.previous.clear();
        }
        if self
            .workspace
            .retain(|w| w.toplevel().is_some_and(|s| s.alive()))
        {
            self.pane_menu = None;
            self.resize_windows();
        }
        self.panel.scroll = self.panel.scroll.min(
            self.panel
                .running()
                .count()
                .saturating_sub(self.layout.visible_rows()),
        );
        self.panel.launcher_scroll = self.panel.launcher_scroll.min(
            self.panel
                .apps
                .len()
                .saturating_sub(self.layout.grid_capacity()),
        );
        if self
            .panel
            .menu
            .is_some_and(|id| !self.panel.running().any(|a| a.id == id))
        {
            self.panel.menu = None;
        }
    }

    pub fn activate_app(&mut self, id: caros_sdk::AppId) {
        crate::timing::event("activate", id);
        self.switcher.mark_used(id);
        self.panel.message.clear();
        if self.workspace.home
            && let Some(size) = self.panel.theme.as_ref().and_then(|t| t.launch_icon_size())
            && let Some(index) = self
                .panel
                .apps
                .iter()
                .position(|app| app.id == id)
                .and_then(|i| i.checked_sub(self.panel.launcher_scroll))
                .filter(|i| *i < self.layout.grid_capacity())
        {
            let tile = self.layout.launcher_tile(index);
            self.launch_origin = Some(crate::layout::Rect {
                x: tile.x + (tile.width - size) / 2,
                y: tile.y,
                width: size,
                height: size,
            });
        }
        if let Some(window) = self
            .windows
            .iter()
            .find(|w| self.window_app_id(w) == Some(id))
            .cloned()
        {
            self.show_window(Some(window));
        } else if self.panel.connected
            && self
                .panel
                .apps
                .iter()
                .any(|a| a.id == id && matches!(a.state, AppState::Stopped | AppState::Failed))
        {
            let _ = self.bridge.commands.send(Command::Start(id));
        }
    }
}
