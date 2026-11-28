use super::*;
use crate::{layout::Layout, ui::Panel};
use caros_sdk::{AppId, AppState, AppStatus};
use slint::platform::software_renderer::RepaintBufferType;

#[test]
fn partial_redraw_matches_full_render_after_hover_hide_and_resize() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/blank");
    let mut theme =
        ThemeRuntime::create(package::compile(&path), platform::install().unwrap()).unwrap();
    let panel = Panel {
        connected: true,
        apps: vec![AppStatus {
            id: AppId::new(),
            name: "Maps".into(),
            state: AppState::Stopped,
            pid: None,
            restarts: 0,
            last_exit: None,
        }],
        ..Panel::default()
    };
    for (width, height, visible, hover) in [
        (1920, 480, false, false),
        (1920, 480, false, true),
        (1920, 480, true, false),
        (1920, 480, false, false),
        (960, 360, false, false),
    ] {
        let layout = theme.layout(Layout::new(width, height)).unwrap();
        theme.sync(&panel, layout, None, visible).unwrap();
        let tile = layout.launcher_tile(0);
        theme.pointer(
            if hover {
                (tile.x + tile.width / 2) as f64
            } else {
                0.
            },
            if hover { (tile.y + 20) as f64 } else { 0. },
            "move",
        );
        theme.render(width, height);
        let partial: Vec<_> = theme
            .pixels
            .iter()
            .map(|p| [p.red, p.green, p.blue, p.alpha])
            .collect();
        theme.window.request_redraw();
        theme.window.draw_if_needed(|renderer| {
            renderer.set_repaint_buffer_type(RepaintBufferType::NewBuffer);
            renderer.render(&mut theme.pixels, width as usize);
            renderer.set_repaint_buffer_type(RepaintBufferType::ReusedBuffer);
        });
        let full: Vec<_> = theme
            .pixels
            .iter()
            .map(|p| [p.red, p.green, p.blue, p.alpha])
            .collect();
        assert_eq!(
            partial.iter().zip(&full).filter(|(a, b)| a != b).count(),
            0,
            "{width}x{height}, visible={visible}, hover={hover}"
        );
    }
}
