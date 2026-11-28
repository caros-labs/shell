use std::time::Duration;

use smithay::{
    backend::{
        renderer::{
            damage::OutputDamageTracker,
            element::{Kind, memory::MemoryRenderBufferRenderElement},
            gles::GlesRenderer,
        },
        winit::{self, WinitEvent},
    },
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::calloop::EventLoop,
    utils::{Rectangle, Transform},
};

use crate::Shell;

pub fn init_winit(
    event_loop: &mut EventLoop<Shell>,
    state: &mut Shell,
) -> Result<(), Box<dyn std::error::Error>> {
    let theme_path = std::env::var_os("CAROS_THEME_PATH")
        .map(std::path::PathBuf::from)
        .or(crate::settings::Settings::load().theme_path);
    state.panel.theme = Some(crate::theme::ThemeRuntime::load(theme_path.as_deref())?);
    let mut theme_watcher =
        crate::theme::ThemeWatcher::new(theme_path.unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/basic")
        }));
    let attributes = smithay::reexports::winit::window::WindowAttributes::default()
        .with_title("CarOS Shell")
        .with_decorations(
            std::env::var("CAROS_SHELL_DECORATIONS")
                .ok()
                .is_none_or(|value| value != "0"),
        )
        .with_surface_size(smithay::reexports::winit::dpi::PhysicalSize::new(1920, 480))
        .with_min_surface_size(smithay::reexports::winit::dpi::PhysicalSize::new(640, 240));
    let (mut backend, winit) = winit::init_from_attributes_with_gl_attr::<GlesRenderer>(
        attributes,
        smithay::backend::egl::context::GlAttributes {
            version: (3, 0),
            profile: None,
            debug: cfg!(debug_assertions),
            vsync: true,
        },
    )?;
    state.advertise_gpu_buffers(backend.renderer());
    state.layout = state
        .layout
        .resized(backend.window_size().w, backend.window_size().h);

    let mode = Mode {
        size: backend.window_size(),
        refresh: 60_000,
    };

    let output = Output::new(
        "winit".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Smithay".into(),
            model: "Winit".into(),
            serial_number: "Unknown".into(),
        },
    );
    let _global = output.create_global::<Shell>(&state.display_handle);
    output.change_current_state(
        Some(mode),
        Some(Transform::Flipped180),
        None,
        Some((0, 0).into()),
    );
    output.set_preferred(mode);

    state.space.map_output(&output, (0, 0));

    let mut readiness_path = std::env::var_os("CAROS_READY_FILE");
    let mut timings = crate::timing::Frames::default();
    let mut damage_tracker = OutputDamageTracker::from_output(&output);

    event_loop
        .handle()
        .insert_source(winit, move |event, _, state| {
            match event {
                WinitEvent::Resized { size, .. } => {
                    state.finish_divider(false);
                    state.switcher.close();
                    state.transition = None;
                    state.panel.previous.clear();
                    state.layout = state.layout.resized(size.w, size.h);
                    state.resize_windows();
                    output.change_current_state(
                        Some(Mode {
                            size,
                            refresh: 60_000,
                        }),
                        None,
                        None,
                        None,
                    );
                }
                WinitEvent::Input(event) => state.process_input_event(event),
                WinitEvent::Redraw => {
                    timings.begin(state.workspace.home);
                    state.refresh_apps();
                    state.advance_transition();
                    timings.scenario(state);
                    timings.stage("refresh", state.workspace.home);
                    theme_watcher.poll(state);
                    timings.stage("watcher", state.workspace.home);
                    if let Err(error) = state.update_theme() {
                        tracing::warn!(%error,"Invalid theme layout; restoring Basic");
                        let result = state.panel.theme.take().unwrap().fallback();
                        match result {
                            Ok(theme) => {
                                state.panel.theme = Some(theme);
                                state.panel.previous.clear();
                                if state.update_theme().is_err() {
                                    state.loop_signal.stop();
                                    return;
                                }
                            }
                            Err(error) => {
                                tracing::error!(%error,"Cannot restore Basic theme");
                                state.loop_signal.stop();
                                return;
                            }
                        }
                    }
                    timings.stage("theme_sync", state.workspace.home);
                    let size = backend.window_size();
                    let damage = Rectangle::from_size(size);

                    {
                        let (renderer, mut framebuffer) = backend.bind().unwrap();
                        state.import_gpu_buffers(renderer);
                        timings.stage("bind_import", state.workspace.home);
                        let panel = state.panel.theme.as_mut().unwrap().render(size.w, size.h);
                        timings.stage("theme_render", state.workspace.home);
                        let overlay = MemoryRenderBufferRenderElement::from_buffer(
                            renderer,
                            (0.0, 0.0),
                            panel,
                            None,
                            None,
                            None,
                            Kind::Unspecified,
                        )
                        .unwrap();
                        let elements = state.scene_elements(renderer, overlay);
                        timings.stage("elements", state.workspace.home);
                        damage_tracker
                            .render_output(
                                renderer,
                                &mut framebuffer,
                                0,
                                &elements,
                                [0.06, 0.08, 0.12, 1.0],
                            )
                            .unwrap();
                    }
                    timings.stage("compose", state.workspace.home);
                    backend.submit(Some(&[damage])).unwrap();
                    // Deployment readiness is emitted once, after the first successful submit.
                    if let Some(path) = readiness_path.take()
                        && let Err(error) = std::fs::write(path, std::process::id().to_string())
                    {
                        tracing::error!(%error, "Cannot publish Shell readiness");
                        state.loop_signal.stop();
                    }
                    timings.stage("submit", state.workspace.home);
                    for window in state.space.elements() {
                        if crate::timing::enabled() && window.geometry().size.w > 0 {
                            crate::timing::once(
                                "first_submit",
                                format!("{:?}", window.toplevel().unwrap().wl_surface()),
                            );
                        }
                    }

                    state.space.elements().for_each(|window| {
                        window.send_frame(
                            &output,
                            state.start_time.elapsed(),
                            Some(Duration::ZERO),
                            |_, _| Some(output.clone()),
                        )
                    });

                    if let Some(motion) = &state.transition {
                        motion.window.send_frame(
                            &output,
                            state.start_time.elapsed(),
                            Some(Duration::ZERO),
                            |_, _| Some(output.clone()),
                        );
                    }
                    if state.switcher.active() {
                        for window in &state.windows {
                            window.send_frame(
                                &output,
                                state.start_time.elapsed(),
                                Some(Duration::from_millis(33)),
                                |_, _| Some(output.clone()),
                            );
                        }
                    }
                    state.space.refresh();
                    state.popups.cleanup();
                    let _ = state.display_handle.flush_clients();

                    timings.stage("callbacks_flush", state.workspace.home);
                    // Ask for redraw to schedule new frame.
                    backend.window().request_redraw();
                }
                WinitEvent::CloseRequested => {
                    state.loop_signal.stop();
                }
                _ => (),
            };
        })?;

    Ok(())
}
