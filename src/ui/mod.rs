use caros_sdk::{AppId, AppState, AppStatus};
#[derive(Default)]
pub struct Panel {
    pub apps: Vec<AppStatus>,
    pub scroll: usize,
    pub launcher_scroll: usize,
    pub connected: bool,
    pub message: String,
    pub menu: Option<AppId>,
    pub theme: Option<crate::theme::ThemeRuntime>,
    pub previous: String,
}
impl Panel {
    pub fn running(&self) -> impl Iterator<Item = &AppStatus> {
        self.apps.iter().filter(|a| {
            matches!(
                a.state,
                AppState::Running | AppState::Stopping | AppState::RestartPending
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launcher_keeps_all_apps_while_taskbar_only_keeps_active_apps() {
        let states = [
            AppState::Stopped,
            AppState::Running,
            AppState::Stopping,
            AppState::RestartPending,
            AppState::Failed,
        ];
        let panel = Panel {
            apps: states
                .iter()
                .map(|state| AppStatus {
                    id: AppId::new(),
                    name: "App".into(),
                    state: *state,
                    pid: None,
                    restarts: 0,
                    last_exit: None,
                })
                .collect(),
            ..Panel::default()
        };
        assert_eq!(panel.apps.len(), 5);
        assert_eq!(
            panel.running().map(|a| a.state).collect::<Vec<_>>(),
            vec![
                AppState::Running,
                AppState::Stopping,
                AppState::RestartPending
            ]
        );
    }
}
