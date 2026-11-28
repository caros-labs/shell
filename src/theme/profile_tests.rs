//! Manual software-render benchmark; use CAROS_PROFILE_THEME to compare packages.
use super::*;
use crate::{layout::Layout, ui::Panel};
use caros_sdk::{AppId, AppState, AppStatus};

#[test]
#[ignore = "manual theme performance benchmark"]
fn profile_theme_redraws() {
    let path = std::env::var_os("CAROS_PROFILE_THEME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/blank"));
    let mut theme =
        ThemeRuntime::create(package::compile(&path), platform::install().unwrap()).unwrap();
    let layout = theme.layout(Layout::new(1920, 480)).unwrap();
    let panel = Panel {
        connected: true,
        apps: ["Maps", "Music", "Phone", "Messages", "Weather", "Settings"]
            .into_iter()
            .map(|name| AppStatus {
                id: AppId::new(),
                name: name.into(),
                state: AppState::Stopped,
                pid: None,
                restarts: 0,
                last_exit: None,
            })
            .collect(),
        ..Panel::default()
    };
    for cycle in 0..3 {
        for visible in [false, true] {
            theme.sync(&panel, layout, None, visible).unwrap();
            let start = std::time::Instant::now();
            theme.render(1920, 480);
            eprintln!(
                "BENCH cycle={cycle} app_visible={visible} render_ms={:.3}",
                start.elapsed().as_secs_f64() * 1000.
            );
        }
    }
    theme.sync(&panel, layout, None, false).unwrap();
    theme.render(1920, 480);
    let tile = layout.launcher_tile(0);
    for cycle in 0..3 {
        for hover in [true, false] {
            theme.pointer(
                if hover {
                    (tile.x + tile.width / 2) as f64
                } else {
                    0.
                },
                if hover { (tile.y + 20) as f64 } else { 0. },
                "move",
            );
            let start = std::time::Instant::now();
            theme.render(1920, 480);
            eprintln!(
                "BENCH hover={hover} cycle={cycle} render_ms={:.3}",
                start.elapsed().as_secs_f64() * 1000.
            );
        }
    }
}
