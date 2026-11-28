use super::{ThemeRuntime, Value};
use crate::{Shell, bridge::Command, layout::Layout, ui::Panel};
use slint::VecModel;
use std::rc::Rc;
impl ThemeRuntime {
    pub fn sync_workspace(&self, shell: &Shell) -> Result<(), String> {
        let panes = shell
            .pane_rects()
            .into_iter()
            .map(|(index, rect)| {
                let window = shell.workspace.panes[index].as_ref();
                let id = window.and_then(|w| shell.window_app_id(w));
                let name = id
                    .and_then(|id| shell.panel.apps.iter().find(|a| a.id == id))
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| {
                        if window.is_some() {
                            "Application".into()
                        } else {
                            "Add a second app".into()
                        }
                    });
                Value::Struct(
                    [
                        ("slot".into(), Value::Number(index as f64)),
                        ("x".into(), Value::Number(rect.x as f64)),
                        ("y".into(), Value::Number(rect.y as f64)),
                        ("w".into(), Value::Number(rect.width as f64)),
                        ("h".into(), Value::Number(rect.height as f64)),
                        ("name".into(), Value::String(name.into())),
                        (
                            "selected".into(),
                            Value::Bool(shell.workspace.focused == index),
                        ),
                        ("occupied".into(), Value::Bool(window.is_some())),
                    ]
                    .into_iter()
                    .collect(),
                )
            })
            .collect::<Vec<_>>();
        let _ = self.set("split-resizing", Value::Bool(shell.divider_drag.is_some()));
        self.set("panes", Value::Model(Rc::new(VecModel::from(panes)).into()))?;
        self.set("split-active", Value::Bool(shell.workspace.split))?;
        self.set(
            "restore-available",
            Value::Bool(shell.workspace.can_restore()),
        )?;
        self.set(
            "window-menu",
            Value::Number(shell.pane_menu.map_or(-1.0, |i| i as f64)),
        )
    }

    pub fn sync(
        &self,
        panel: &Panel,
        layout: Layout,
        active: Option<caros_sdk::AppId>,
        has_window: bool,
    ) -> Result<(), String> {
        let model = |apps: Vec<&caros_sdk::AppStatus>| {
            Value::Model(
                Rc::new(VecModel::from(
                    apps.into_iter()
                        .map(|app| {
                            Value::Struct(
                                [
                                    ("id".into(), Value::String(app.id.to_string().into())),
                                    ("name".into(), Value::String(app.name.clone().into())),
                                    ("selected".into(), Value::Bool(active == Some(app.id))),
                                    (
                                        "state".into(),
                                        Value::String(format!("{:?}", app.state).into()),
                                    ),
                                ]
                                .into_iter()
                                .collect(),
                            )
                        })
                        .collect::<Vec<_>>(),
                ))
                .into(),
            )
        };
        self.set(
            "apps",
            model(
                panel
                    .apps
                    .iter()
                    .skip(panel.launcher_scroll)
                    .take(layout.grid_capacity())
                    .collect(),
            ),
        )?;
        self.set(
            "tasks",
            model(
                panel
                    .running()
                    .skip(panel.scroll)
                    .take(layout.visible_rows())
                    .collect(),
            ),
        )?;
        self.set("app-visible", Value::Bool(has_window))?;
        self.set("connected", Value::Bool(panel.connected))?;
        self.set("message", Value::String(panel.message.clone().into()))?;
        self.set(
            "menu-app",
            Value::String(
                panel
                    .menu
                    .map(|id| id.to_string())
                    .unwrap_or_default()
                    .into(),
            ),
        )
    }
}
impl Shell {
    pub fn update_theme(&mut self) -> Result<(), String> {
        slint::platform::update_timers_and_animations();
        let actions = self
            .panel
            .theme
            .as_ref()
            .map(|t| t.actions())
            .unwrap_or_default();
        for action in actions {
            match action.name.as_str() {
                "split-pick-left" | "split-pick-right" => {
                    let slot = usize::from(action.name == "split-pick-right");
                    if self.workspace.split
                        && !self.workspace.home
                        && self.workspace.panes[slot].is_none()
                        && let Ok(id) = action.app.parse()
                        && self.panel.apps.iter().any(|a| a.id == id)
                    {
                        self.workspace.focused = slot;
                        self.activate_app(id);
                    }
                }
                "split-left" => self.split_app(0),
                "split-right" => self.split_app(1),
                "home" => self.show_window(None),
                "switcher" => self.open_switcher(),
                "pane-dismiss" => self.pane_menu = None,
                name if name.starts_with("pane-") => {
                    if let Ok(index) = action.app.parse::<usize>() {
                        self.workspace_action(name, index);
                    }
                }
                "dismiss-menu" => self.panel.menu = None,
                "scroll-taskbar" | "scroll-launcher" => {
                    let offset = if action.name == "scroll-taskbar" {
                        &mut self.panel.scroll
                    } else {
                        &mut self.panel.launcher_scroll
                    };
                    if action.app == "1" {
                        *offset = offset.saturating_add(1);
                    } else if action.app == "-1" {
                        *offset = offset.saturating_sub(1);
                    }
                }
                "activate" | "close" | "menu" => {
                    if let Ok(id) = action.app.parse() {
                        if !self.panel.apps.iter().any(|a| a.id == id) {
                            continue;
                        }
                        match action.name.as_str() {
                            "activate" => self.activate_app(id),
                            "menu" => self.panel.menu = Some(id),
                            "close" => {
                                let _ = self.bridge.commands.send(Command::Stop(id));
                                self.panel.menu = None;
                            }
                            _ => {}
                        }
                    }
                }
                _ => tracing::warn!(action=%action.name,"Unknown theme action ignored"),
            }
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
        let Some(theme) = self.panel.theme.as_ref() else {
            return Ok(());
        };
        let layout = theme.layout(self.layout)?;
        if self.layout != layout {
            self.layout = layout;
            self.resize_windows();
        }
        let visible = !self.workspace.home || self.transition.as_ref().is_some_and(|t| t.closing);
        let id = if visible {
            self.workspace.panes[self.workspace.focused]
                .as_ref()
                .and_then(|w| self.window_app_id(w))
        } else {
            None
        };
        let key = format!(
            "{layout:?}{:?}{:?}{:?}{id:?}{}{}{}{:?}{}",
            self.workspace,
            self.pane_menu,
            self.panel.apps,
            self.panel.scroll,
            self.panel.launcher_scroll,
            self.panel.connected,
            self.panel.menu,
            self.panel.message
        );
        if key != self.panel.previous {
            let theme = self.panel.theme.as_ref().unwrap();
            theme.sync(&self.panel, layout, id, visible)?;
            theme.sync_workspace(self)?;
            self.sync_switcher();
            self.panel.previous = key;
        }
        Ok(())
    }
}
