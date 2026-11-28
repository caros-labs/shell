//! Real Core + SDK + Wayland protocol integration, without a host graphics backend.
//! Run after building Core and `cargo build --example test_app`:
//! cargo test --bin caros-shell -- --ignored --test-threads=1
use super::*;
use caros_sdk::{AppState, ManagementClient};
use std::{
    process::{Child, Command},
    time::{Duration, Instant},
};
struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn click(state: &mut Shell, x: f64, y: f64) {
    state.update_theme().unwrap();
    state.begin_press(x, y, false);
    state.end_press(x, y);
    state.update_theme().unwrap();
}
#[track_caller]
fn pump(event_loop: &mut EventLoop<Shell>, state: &mut Shell, until: impl Fn(&Shell) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        event_loop
            .dispatch(Duration::from_millis(10), state)
            .unwrap();
        if let Some(output) = state.space.outputs().next().cloned() {
            for window in &state.windows {
                window.send_frame(
                    &output,
                    state.start_time.elapsed(),
                    Some(Duration::ZERO),
                    |_, _| Some(output.clone()),
                );
            }
        }
        state.refresh_apps();
        state.update_theme().unwrap();
        state.display_handle.flush_clients().unwrap();
        if until(state) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "client failed to reach expected Wayland state"
        );
    }
}
#[test]
#[ignore = "requires built Core and test_app binaries, and permission to bind Unix sockets"]
fn core_apps_are_hosted_resized_hidden_and_stopped_independently() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let directory = std::env::temp_dir().join(format!("caros-hosting-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
    let socket = directory.join("core.sock");
    let display_name = format!("caros-test-{}", std::process::id());
    let ids = [
        "bb0c8c97-8616-4235-a837-f48dbe391948",
        "0a212d3d-a7ac-4b27-977c-24dc2ae2bb64",
    ];
    let manifest = serde_json::json!({"apps":ids.iter().map(|id|serde_json::json!({
        "id":id,"name":id,"executable":root.join("target/debug/examples/test_app"),
        "environment":{"WAYLAND_DISPLAY":display_name,"WINIT_UNIX_BACKEND":"wayland","SLINT_BACKEND":"winit-software","CAROS_APP_ID":if *id == ids[0] { "dev.f-io.livi" } else { id }}
    })).collect::<Vec<_>>()});
    let path = directory.join("apps.json");
    std::fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    let mut event_loop = EventLoop::try_new().unwrap();
    let mut state = Shell::new(&mut event_loop, Display::new().unwrap(), &display_name);
    state
        .window_app_ids
        .insert("dev.f-io.livi".into(), ids[0].parse().unwrap());
    state.panel.theme = Some(crate::theme::ThemeRuntime::load(None).unwrap());
    let output = smithay::output::Output::new(
        "test".into(),
        smithay::output::PhysicalProperties {
            size: (0, 0).into(),
            subpixel: smithay::output::Subpixel::Unknown,
            make: "CarOS".into(),
            model: "Test".into(),
            serial_number: "test".into(),
        },
    );
    output.create_global::<Shell>(&state.display_handle);
    let mode = smithay::output::Mode {
        size: (1920, 480).into(),
        refresh: 60_000,
    };
    output.change_current_state(
        Some(mode),
        Some(smithay::utils::Transform::Normal),
        None,
        Some((0, 0).into()),
    );
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));
    let _core = Process(
        Command::new(root.join("../core/target/debug/caros-core-api"))
            .args([
                "--socket",
                socket.to_str().unwrap(),
                "--manifest",
                path.to_str().unwrap(),
            ])
            .spawn()
            .unwrap(),
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let client = runtime.block_on(async {
        for _ in 0..100 {
            if let Ok(client) = ManagementClient::connect(&socket).await {
                return client;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("Core did not start");
    });
    state.bridge = crate::bridge::Bridge::connect(socket.clone());
    state.panel.apps = runtime.block_on(client.apps().list()).unwrap();
    state.panel.connected = true;
    assert_eq!(state.panel.running().count(), 0);
    for index in 0..2 {
        state.show_window(None);
        let tile = state.layout.launcher_tile(index);
        click(&mut state, (tile.x + 1) as f64, (tile.y + 1) as f64);
        pump(&mut event_loop, &mut state, |s| {
            s.windows.len() == index + 1
        });
    }
    pump(&mut event_loop, &mut state, |s| {
        s.windows.len() == 2 && s.windows.iter().all(|w| s.window_app_id(w).is_some())
    });
    pump(&mut event_loop, &mut state, |s| {
        s.windows.iter().all(|window| {
            window.toplevel().unwrap().with_committed_state(|state| state.is_some_and(|state| {
                state.size == Some((1700, 436).into()) && state.states.contains(
                    smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Maximized)
            })) && window.geometry().size == (1700, 436).into()
        })
    });
    assert_eq!(state.space.elements().count(), 1);
    // Two real Wayland clients receive independent content rectangles.
    state.workspace_action("pane-left", 0);
    assert!(state.workspace.split);
    assert_eq!(state.space.elements().count(), 2);
    pump(&mut event_loop, &mut state, |s| {
        s.pane_rects().iter().all(|(i, r)| {
            let body = caros_shell::workspace::Workspace::<smithay::desktop::Window>::body(*r);
            s.workspace.panes[*i]
                .as_ref()
                .unwrap()
                .toplevel()
                .unwrap()
                .with_committed_state(|st| st.and_then(|st| st.size))
                == Some((body.width, body.height).into())
        })
    });
    let left = state.workspace.panes[0].clone().unwrap();
    let right = state.workspace.panes[1].clone().unwrap();
    let panes = state.pane_rects();
    assert_eq!(
        state.pane_body_at((panes[0].1.x + 10) as f64, 60.0),
        Some(0)
    );
    assert_eq!(
        state.pane_body_at((panes[1].1.x + 10) as f64, 60.0),
        Some(1)
    );
    assert!(state.owns_input((panes[0].1.x + 10) as f64, 20.0));
    state.workspace_action("pane-grow", 0);
    assert_eq!(state.workspace.ratio, 60);
    state.workspace_action("pane-right", 0);
    assert_eq!(
        state.workspace.panes,
        [Some(right.clone()), Some(left.clone())]
    );
    state.workspace_action("pane-expand", 1);
    assert_eq!(state.space.elements().count(), 1);
    state.workspace_action("pane-restore", 0);
    assert_eq!(state.space.elements().count(), 2);
    state.show_window(None);
    assert!(state.workspace.split);
    state.activate_app(state.window_app_id(&left).unwrap());
    assert_eq!(state.space.elements().count(), 2);
    state.workspace_action("pane-expand", state.workspace.focused);

    let first = state.windows[0].clone();
    state.panel.apps = runtime.block_on(client.apps().list()).unwrap();
    state.panel.connected = true;
    let home = state.layout.home();
    click(&mut state, (home.x + 1) as f64, (home.y + 1) as f64);
    assert_eq!(state.space.elements().count(), 0);
    assert!(
        runtime
            .block_on(client.apps().list())
            .unwrap()
            .iter()
            .all(|a| a.state == AppState::Running)
    );
    let index = state
        .panel
        .apps
        .iter()
        .position(|app| Some(app.id) == state.window_app_id(&first))
        .unwrap();
    let row = state.layout.app_row(index);
    click(&mut state, (row.x + 1) as f64, (row.y + 1) as f64);
    assert_eq!(state.space.elements().count(), 1);
    state.layout = layout::Layout::new(960, 360);
    state.resize_windows();
    pump(&mut event_loop, &mut state, |_| {
        first
            .toplevel()
            .unwrap()
            .with_committed_state(|s| s.and_then(|s| s.size))
            == Some((740, 316).into())
    });
    let id = state.window_app_id(&first).unwrap();
    state.panel.menu = Some(id);
    let maximize = state.layout.menu_action(0);
    click(&mut state, (maximize.x + 1) as f64, (maximize.y + 1) as f64);
    assert_eq!(state.space.element_location(&first).unwrap().x, 220);
    state.panel.menu = Some(id);
    let stop = state.layout.menu_action(1);
    click(&mut state, (stop.x + 1) as f64, (stop.y + 1) as f64);
    pump(&mut event_loop, &mut state, |_| {
        !first.toplevel().unwrap().alive()
    });
    let other = ids
        .iter()
        .map(|id| id.parse().unwrap())
        .find(|other| *other != id)
        .unwrap();
    assert_eq!(
        runtime.block_on(client.apps().status(other)).unwrap().state,
        AppState::Running
    );
    // Real client transitions preserve app size, survive reversal, and clean up on exit.
    let theme_path = root.join("themes/blank");
    state.panel.theme = Some(crate::theme::ThemeRuntime::load(Some(&theme_path)).unwrap());
    state.panel.previous.clear();
    state.show_window(None);
    state.update_theme().unwrap();
    state.activate_app(other);
    assert!(state.transition.as_ref().is_some_and(|t| !t.closing));
    assert!(state.owns_input(400., 200.));
    state.advance_transition();
    let motion = state.transition.as_mut().unwrap();
    assert!(motion.tick(Instant::now() + Duration::from_millis(600)));
    state.show_window(None);
    state.update_theme().unwrap();
    assert!(state.transition.as_ref().is_some_and(|t| t.closing));
    assert!(state.workspace.home);
    state.activate_app(other);
    assert!(state.transition.as_ref().is_some_and(|t| !t.closing));
    // Bring back the first app, then dismiss only the other app via the overview.
    runtime.block_on(client.apps().start(id)).unwrap();
    pump(&mut event_loop, &mut state, |s| s.windows.len() == 2);
    state.panel.apps = runtime.block_on(client.apps().list()).unwrap();
    // Sideways bar gesture pins the active app and leaves an explicit picker.
    state.transition = None;
    state.layout = layout::Layout::new(1920, 480);
    state.panel.previous.clear();
    state.update_theme().unwrap();
    state.panel.theme.as_mut().unwrap().render(1920, 480);
    let pinned = state.workspace.panes[state.workspace.focused]
        .clone()
        .unwrap();
    state.begin_press(960., 460., false);
    state.drag_chrome(870., 460.);
    state.end_press(870., 460.);
    state.update_theme().unwrap();
    assert!(state.workspace.split);
    assert_eq!(state.workspace.panes[0], Some(pinned.clone()));
    assert!(state.workspace.panes[1].is_none());
    assert_eq!(state.workspace.focused, 1);
    let second_id = if state.window_app_id(&pinned) == Some(id) {
        other
    } else {
        id
    };
    // Picking the empty side must work even after focusing the pinned app.
    state.focus_pane(0);
    state.update_theme().unwrap();
    state.panel.theme.as_mut().unwrap().render(1920, 480);
    let picker = state.pane_rects()[1].1;
    let app_index = state
        .panel
        .apps
        .iter()
        .position(|app| app.id == second_id)
        .unwrap();
    click(
        &mut state,
        picker.x as f64 + (app_index as f64 + 0.5) * picker.width as f64 / 3.,
        100.,
    );
    assert_eq!(state.workspace.focused, 1);
    pump(&mut event_loop, &mut state, |s| {
        s.pane_rects().iter().all(|(i, rect)| {
            let body = s.app_body(*rect);
            s.workspace.panes[*i]
                .as_ref()
                .is_some_and(|w| w.geometry().size == (body.width, body.height).into())
        })
    });
    let sizes: Vec<_> = state.windows.iter().map(|w| w.geometry().size).collect();
    let divider = state.divider_rect().unwrap();
    let divider_x = (divider.x + divider.width / 2) as f64;
    assert!(state.owns_input(divider_x, 200.));
    state.begin_press(divider_x, 200., false);
    state.drag_chrome(1200., 200.);
    assert!(state.divider_drag.is_some());
    assert_eq!(state.workspace.ratio, 50);
    assert!(state.pane_rects()[0].1.width > sizes[0].w);
    // Dispatch real client traffic during preview: app sizes must stay unchanged.
    for _ in 0..5 {
        pump(&mut event_loop, &mut state, |_| true);
        assert_eq!(
            state
                .windows
                .iter()
                .map(|w| w.geometry().size)
                .collect::<Vec<_>>(),
            sizes
        );
    }
    state.end_press(1200., 200.);
    assert!(state.divider_drag.is_none());
    assert!(state.workspace.ratio > 50);
    pump(&mut event_loop, &mut state, |s| {
        s.pane_rects().iter().all(|(i, rect)| {
            let body = s.app_body(*rect);
            s.workspace.panes[*i]
                .as_ref()
                .is_some_and(|w| w.geometry().size == (body.width, body.height).into())
        })
    });
    let ratio = state.workspace.ratio;
    let divider = state.divider_rect().unwrap();
    state.begin_press((divider.x + divider.width / 2) as f64, 200., false);
    state.drag_chrome(700., 200.);
    state.finish_divider(false);
    assert_eq!(state.workspace.ratio, ratio);
    // Restore the fixture's viewport before continuing switcher coverage.
    state.workspace.expand(state.workspace.focused);
    state.layout = layout::Layout::new(960, 360);
    state.panel.previous.clear();
    state.update_theme().unwrap();
    state.resize_windows();
    state.open_switcher();
    state.update_theme().unwrap();
    assert!(state.switcher.active());
    let previews = state.panel.theme.as_ref().unwrap().switcher_previews();
    assert_eq!(previews.len(), 2);
    let preview = previews.iter().find(|p| p.id == other).unwrap();
    let card = &preview.rect;
    state.scroll_chrome(
        480.,
        180.,
        (card.x + preview.exposed_offset + preview.exposed_width / 2 - 480) as f64 / 3.,
    );
    let previews = state.panel.theme.as_ref().unwrap().switcher_previews();
    let preview = previews.iter().find(|p| p.id == other).unwrap();
    let card = &preview.rect;
    let (x, y) = (
        (card.x + preview.exposed_offset + preview.exposed_width / 2) as f64,
        (card.y + card.height / 2) as f64,
    );
    state.begin_press(x, y, false);
    state.drag_chrome(x, y - 100.);
    state.end_press(x, y - 100.);
    pump(&mut event_loop, &mut state, |s| {
        !s.windows.iter().any(|w| s.window_app_id(w) == Some(other))
    });
    assert_eq!(
        runtime.block_on(client.apps().status(other)).unwrap().state,
        AppState::Stopped
    );
    assert_eq!(
        runtime.block_on(client.apps().status(id)).unwrap().state,
        AppState::Running
    );
    runtime.block_on(client.apps().stop(id)).unwrap();
    pump(&mut event_loop, &mut state, |s| s.windows.is_empty());
    state.advance_transition();
    assert!(state.transition.is_none());
    drop(_core);
    let _ = std::fs::remove_dir_all(directory);
}
