use super::*;
use crate::{
    layout::{Layout, TaskbarSide},
    ui::Panel,
};
use caros_sdk::{AppId, AppState, AppStatus};
pub(super) struct Fixture(pub(super) std::path::PathBuf);
impl Fixture {
    pub(super) fn new(name: &str, source: &str, api: u32) -> Self {
        let root = std::env::temp_dir().join(format!("caros-theme-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("theme.json"),format!(r#"{{"id":"test","name":"Test","version":"1","api_version":{api},"entry":"shell.slint"}}"#)).unwrap();
        std::fs::write(root.join("shell.slint"), source).unwrap();
        Self(root)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn basic_package_renders_and_routes_controls() {
    let mut theme = ThemeRuntime::load(None).expect("Basic theme must compile");
    let layout = theme.layout(Layout::new(1920, 480)).unwrap();
    let id = AppId::new();
    let panel = Panel {
        apps: vec![AppStatus {
            id,
            name: "Test app".into(),
            state: AppState::Running,
            pid: Some(1),
            restarts: 0,
            last_exit: None,
        }],
        connected: true,
        ..Panel::default()
    };
    theme.sync(&panel, layout, Some(id), false).unwrap();
    theme.render(1920, 480);
    assert!(theme.pixels.iter().any(|p| p.alpha == 255));
    if let Ok(path) = std::env::var("CAROS_THEME_PREVIEW") {
        let mut image = b"P6\n1920 480\n255\n".to_vec();
        for p in &theme.pixels {
            image.extend([p.red, p.green, p.blue]);
        }
        std::fs::write(path, image).unwrap();
    }
    let click = |rect: crate::layout::Rect| {
        theme.pointer((rect.x + 20) as f64, (rect.y + 20) as f64, "down");
        theme.pointer((rect.x + 20) as f64, (rect.y + 20) as f64, "up");
    };
    click(layout.home());
    assert!(theme.actions().iter().any(|a| a.name == "home"));
    click(layout.launcher_tile(0));
    assert!(
        theme
            .actions()
            .iter()
            .any(|a| a.name == "activate" && a.app == id.to_string())
    );
    let row = layout.app_row(0);
    theme.scroll((row.x + 20) as f64, (row.y + 20) as f64, 15.);
    assert!(theme.actions().iter().any(|a| a.name == "scroll-taskbar"));
    theme.pointer((row.x + 20) as f64, (row.y + 20) as f64, "down");
    std::thread::sleep(std::time::Duration::from_millis(570));
    slint::platform::update_timers_and_animations();
    assert!(theme.actions().iter().any(|a| a.name == "menu"));
    theme.pointer((row.x + 20) as f64, (row.y + 20) as f64, "up");
    assert!(!theme.actions().iter().any(|a| a.name == "activate"));
    theme.pointer((row.x + 20) as f64, (row.y + 20) as f64, "down");
    theme.pointer((row.x + 20) as f64, (row.y + 65) as f64, "move");
    theme.pointer((row.x + 20) as f64, (row.y + 65) as f64, "up");
    let actions = theme.actions();
    assert!(actions.iter().any(|a| a.name == "scroll-taskbar"));
    assert!(
        !actions
            .iter()
            .any(|a| a.name == "activate" || a.name == "menu")
    );
    theme.pointer((row.x + 20) as f64, (row.y + 20) as f64, "down");
    theme.cancel_pointer();
    assert!(!theme.actions().iter().any(|a| a.name == "activate"));
    theme.sync(&panel, layout, Some(id), true).unwrap();
    theme.render(1920, 480);
    // The app viewport stays transparent; theme chrome is composited above it.
    assert_eq!(theme.pixels[240 * 1920 + 1000].alpha, 0);
}
#[test]
fn local_package_changes_real_layout_without_recompilation() {
    let source = include_str!("../../themes/basic/ui/shell.slint").replace("min(220,", "min(280,");
    let fixture = Fixture::new("wide", &source, 2);
    let theme = ThemeRuntime::load(Some(&fixture.0)).unwrap();
    let left = theme.layout(Layout::new(1920, 480)).unwrap();
    assert_eq!(left.content.x, 280);
    assert_eq!(left.content.width, 1640);
    let right = theme
        .layout(Layout::with_side(1920, 480, TaskbarSide::Right))
        .unwrap();
    assert_eq!(right.content.x, 0);
    assert_eq!(right.sidebar.x, 1640);
}
#[test]
fn incompatible_package_falls_back_to_bundled_basic() {
    let fixture = Fixture::new("incompatible", "not slint", 999);
    let theme = ThemeRuntime::load(Some(&fixture.0)).unwrap();
    assert_eq!(theme.layout(Layout::new(1920, 480)).unwrap().content.x, 220);
}
#[test]
fn missing_contract_falls_back_to_bundled_basic() {
    let fixture = Fixture::new(
        "contract",
        "export component ShellTheme inherits Window {}",
        2,
    );
    let theme = ThemeRuntime::load(Some(&fixture.0)).unwrap();
    assert_eq!(theme.layout(Layout::new(1920, 480)).unwrap().content.x, 220);
}

#[test]
fn ios_inspired_package_renders_wallpaper_and_preserves_app_viewport() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/ios-inspired");
    package::compile(&path).expect("iOS-inspired package must compile without fallback");
    let mut theme = ThemeRuntime::load(Some(&path)).unwrap();
    let layout = theme.layout(Layout::new(1920, 480)).unwrap();
    assert_eq!(layout.content.x, 144);
    let apps = ["Test app A", "Test app B"]
        .iter()
        .map(|name| AppStatus {
            id: AppId::new(),
            name: (*name).into(),
            state: AppState::Running,
            pid: Some(1),
            restarts: 0,
            last_exit: None,
        })
        .collect::<Vec<_>>();
    let active = Some(apps[0].id);
    let panel = Panel {
        apps,
        connected: true,
        ..Panel::default()
    };
    theme.sync(&panel, layout, active, false).unwrap();
    theme.render(1920, 480);
    assert_ne!(
        theme.pixels[240 * 1920 + 500].red,
        theme.pixels[240 * 1920 + 1500].red
    );
    if let Ok(path) = std::env::var("CAROS_IOS_PREVIEW") {
        let mut image = b"P6\n1920 480\n255\n".to_vec();
        for p in &theme.pixels {
            image.extend([p.red, p.green, p.blue]);
        }
        std::fs::write(path, image).unwrap();
    }
    let tile = layout.launcher_tile(0);
    theme.pointer((tile.x + 40) as f64, (tile.y + 40) as f64, "down");
    theme.pointer((tile.x + 40) as f64, (tile.y + 40) as f64, "up");
    assert!(theme.actions().iter().any(|a| a.name == "activate"));
    theme.sync(&panel, layout, active, true).unwrap();
    theme.render(1920, 480);
    assert_eq!(theme.pixels[240 * 1920 + 1000].alpha, 0);
    for side in [TaskbarSide::Left, TaskbarSide::Right] {
        theme.layout(Layout::with_side(640, 240, side)).unwrap();
    }
}

#[test]
fn pane_menu_routes_move_and_resize_actions() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/ios-inspired");
    let mut theme = ThemeRuntime::load(Some(&path)).unwrap();
    let layout = theme.layout(Layout::new(1920, 480)).unwrap();
    theme.sync(&Panel::default(), layout, None, true).unwrap();
    let pane = Value::Struct(
        [
            ("slot".into(), Value::Number(0.)),
            ("x".into(), Value::Number(144.)),
            ("y".into(), Value::Number(0.)),
            ("w".into(), Value::Number(884.)),
            ("h".into(), Value::Number(480.)),
            ("name".into(), Value::String("Microphone level".into())),
            ("selected".into(), Value::Bool(true)),
            ("occupied".into(), Value::Bool(true)),
        ]
        .into_iter()
        .collect(),
    );
    theme
        .set(
            "panes",
            Value::Model(std::rc::Rc::new(slint::VecModel::from(vec![pane])).into()),
        )
        .unwrap();
    theme.render(1920, 480);
    theme.pointer(997., 22., "down");
    theme.pointer(997., 22., "up");
    assert!(
        theme
            .actions()
            .iter()
            .any(|a| a.name == "pane-menu" && a.app == "0")
    );
    theme.set("split-active", Value::Bool(true)).unwrap();
    theme.set("window-menu", Value::Number(0.)).unwrap();
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(16));
        slint::platform::update_timers_and_animations();
    }
    theme.render(1920, 480);
    assert!(theme.pane_menu_visible());
    if let Ok(path) = std::env::var("CAROS_SPLIT_PREVIEW") {
        let mut image = b"P6\n1920 480\n255\n".to_vec();
        for p in &theme.pixels {
            image.extend([p.red, p.green, p.blue]);
        }
        std::fs::write(path, image).unwrap();
    }
    theme.pointer(750., 80., "down");
    theme.pointer(750., 80., "up");
    assert!(
        theme
            .actions()
            .iter()
            .any(|a| a.name == "pane-left" && a.app == "0")
    );
    theme.pointer(920., 128., "down");
    theme.pointer(920., 128., "up");
    assert!(theme.actions().iter().any(|a| a.name == "pane-grow"));
}

#[test]
fn floating_handle_overlays_full_height_app_viewport() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/blank");
    let mut theme =
        ThemeRuntime::create(package::compile(&path), platform::install().unwrap()).unwrap();
    let layout = theme.layout(Layout::new(1920, 480)).unwrap();
    assert_eq!(
        layout.content,
        crate::layout::Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 480
        }
    );
    theme.sync(&Panel::default(), layout, None, true).unwrap();
    theme.render(1920, 480);
    assert_eq!(theme.pixels[470 * 1920 + 100].alpha, 0);
    assert_eq!(theme.pixels[468 * 1920 + 960].alpha, 0);
    theme.pointer(960., 470., "down");
    std::thread::sleep(std::time::Duration::from_millis(220));
    theme.render(1920, 480);
    assert!(theme.pixels[468 * 1920 + 960].alpha > 200);
    let _snapshot = theme.snapshot(1920, 480);
    assert_eq!(theme.pixels[468 * 1920 + 960].alpha, 0);
    theme.render(1920, 480);
    assert!(theme.pixels[468 * 1920 + 960].alpha > 200);
}
