//! Running-app overview; previews use existing client buffers, never app resizes.
use crate::{Shell, layout::Rect};
use caros_sdk::AppId;
use slint_interpreter::Value;
use smithay::backend::renderer::element::{Id, memory::MemoryRenderBuffer};

#[derive(Default)]
pub struct Switcher {
    pub recency: Vec<AppId>,
    pub ready: std::collections::BTreeSet<AppId>,
    pub background: Option<MemoryRenderBuffer>,
    pub shadow: Option<MemoryRenderBuffer>,
    pub card_ids: std::collections::BTreeMap<AppId, Id>,
}
impl Switcher {
    pub fn active(&self) -> bool {
        self.background.is_some()
    }
    pub fn close(&mut self) {
        self.background = None;
    }
    pub fn mark_used(&mut self, id: AppId) {
        self.recency.retain(|existing| *existing != id);
        self.recency.push(id);
    }
    pub fn refresh_ids(&mut self, apps: Vec<AppId>) {
        self.recency.retain(|id| apps.contains(id));
        for id in &apps {
            if !self.recency.contains(id) {
                self.recency.push(*id);
            }
        }
        self.card_ids.retain(|id, _| apps.contains(id));
        for id in apps {
            self.card_ids.entry(id).or_insert_with(Id::new);
        }
    }
}
pub struct Preview {
    pub depth: f64,
    pub id: AppId,
    pub rect: Rect,
    pub exposed_width: i32,
    pub exposed_offset: i32,
}
impl Shell {
    pub fn open_switcher(&mut self) {
        if self.switcher.active() {
            return;
        }
        if !self
            .panel
            .theme
            .as_ref()
            .is_some_and(|t| t.supports_switcher())
        {
            return;
        }
        self.switcher
            .shadow
            .get_or_insert_with(crate::switcher_shadow::create);
        self.finish_divider(false);
        self.transition = None;
        self.workspace.home = true;
        self.panel.menu = None;
        self.pane_menu = None;
        self.resize_windows();
        self.panel.previous.clear();
        let _ = self.update_theme();
        if let Some(theme) = &mut self.panel.theme {
            self.switcher.background =
                Some(theme.switcher_background(self.layout.width, self.layout.height));
        }
        self.switcher
            .refresh_ids(self.panel.running().map(|a| a.id).collect());
        self.panel.previous.clear();
    }
    pub fn sync_switcher(&self) {
        let Some(theme) = &self.panel.theme else {
            return;
        };
        if !theme.supports_switcher() {
            return;
        }
        let mut running: Vec<_> = self.panel.running().collect();
        running.sort_by_key(|app| self.switcher.recency.iter().position(|id| *id == app.id));
        let apps = running
            .into_iter()
            .map(|app| {
                let preview = self
                    .windows
                    .iter()
                    .any(|w| self.window_app_id(w) == Some(app.id) && w.geometry().size.w > 0);
                Value::Struct(
                    [
                        ("id".into(), Value::String(app.id.to_string().into())),
                        ("name".into(), Value::String(app.name.clone().into())),
                        (
                            "state".into(),
                            Value::String(format!("{:?}", app.state).into()),
                        ),
                        ("preview".into(), Value::Bool(preview)),
                    ]
                    .into_iter()
                    .collect(),
                )
            })
            .collect::<Vec<_>>();
        theme.set_switcher(self.switcher.active(), apps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_apps_move_right_and_stopped_apps_leave_the_stack() {
        let [a, b, c] = [AppId::new(), AppId::new(), AppId::new()];
        let mut switcher = Switcher::default();
        switcher.refresh_ids(vec![a, b, c]);
        switcher.mark_used(a);
        assert_eq!(switcher.recency, vec![b, c, a]);
        switcher.refresh_ids(vec![a, c]);
        assert_eq!(switcher.recency, vec![c, a]);
    }
}
