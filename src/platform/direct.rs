use crate::{Shell, pane_render::PaneElement};
use caros_platform::{DisplayClient, DisplayConfig, DisplayInfo, Error, Rotation};
use smithay::{
    backend::{
        input::InputEvent,
        libinput::LibinputInputBackend,
        renderer::{
            element::{Kind, memory::MemoryRenderBufferRenderElement},
            gles::GlesRenderer,
        },
    },
    output::Output,
    reexports::calloop::EventLoop,
};
use std::time::Duration;

pub(super) fn start(
    event_loop: &mut EventLoop<'static, Shell>,
    shell: &mut Shell,
) -> Result<(), Error> {
    let theme_path = std::env::var_os("CAROS_THEME_PATH")
        .map(std::path::PathBuf::from)
        .or(crate::settings::Settings::load().theme_path);
    shell.panel.theme = Some(crate::theme::ThemeRuntime::load(theme_path.as_deref())?);
    let config = DisplayConfig {
        connector: std::env::var("CAROS_CONNECTOR")
            .ok()
            .filter(|s| !s.is_empty()),
        rotation: Rotation::parse(
            &std::env::var("CAROS_ROTATION").unwrap_or_else(|_| "normal".into()),
        )?,
        profile: crate::timing::enabled(),
        allow_software_renderer: std::env::var("CAROS_ALLOW_SOFTWARE_RENDERER").as_deref()
            == Ok("1"),
        ..Default::default()
    };
    let frames = caros_platform::install(event_loop, shell, config)?;
    shell.frame_wakeup = Some(frames.wakeup());
    shell.bridge.set_wakeup(frames.wakeup());
    Ok(())
}

impl DisplayClient for Shell {
    type Element = PaneElement;
    fn configure(
        &mut self,
        info: &DisplayInfo,
        output: &Output,
        renderer: &mut GlesRenderer,
    ) -> Result<(), Error> {
        output.create_global::<Shell>(&self.display_handle);
        self.space.map_output(output, (0, 0));
        let size = info.logical_size();
        self.layout = self.layout.resized(size.w, size.h);
        eprintln!(
            "CarOS direct display: {} {}x{} @ {:.3} Hz ({:?})",
            info.connector,
            size.w,
            size.h,
            info.refresh_millihz as f64 / 1000.,
            info.rotation
        );
        self.advertise_gpu_buffers(renderer);
        self.resize_windows();
        Ok(())
    }
    fn render(&mut self, renderer: &mut GlesRenderer) -> Result<Vec<Self::Element>, Error> {
        slint::platform::update_timers_and_animations();
        self.refresh_apps();
        self.advance_transition();
        if let Err(error) = self.update_theme() {
            tracing::warn!(%error, "Invalid theme layout; restoring Basic");
            self.panel.theme = Some(
                self.panel
                    .theme
                    .take()
                    .ok_or("No shell theme")?
                    .fallback()?,
            );
            self.panel.previous.clear();
            self.update_theme()?;
        }
        self.import_gpu_buffers(renderer);
        // Do not delay configure/import replies until the next physical flip.
        let _ = self.display_handle.flush_clients();
        let panel = self
            .panel
            .theme
            .as_mut()
            .ok_or("No shell theme")?
            .render(self.layout.width, self.layout.height);
        let overlay = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            (0., 0.),
            panel,
            None,
            None,
            None,
            Kind::Unspecified,
        )?;
        Ok(self.scene_elements(renderer, overlay))
    }
    fn frame_finished(&mut self, output: &Output, presented: bool) {
        if presented && !self.first_presented {
            self.first_presented = true;
            // One write per process, after physical page-flip completion.
            if let Some(path) = std::env::var_os("CAROS_READY_FILE")
                && let Err(error) = std::fs::write(path, std::process::id().to_string())
            {
                self.failed(error.into());
                return;
            }
        }
        for window in self.space.elements() {
            window.send_frame(
                output,
                self.start_time.elapsed(),
                Some(Duration::ZERO),
                |_, _| Some(output.clone()),
            );
        }
        if let Some(motion) = &self.transition {
            motion.window.send_frame(
                output,
                self.start_time.elapsed(),
                Some(Duration::ZERO),
                |_, _| Some(output.clone()),
            );
        }
        if self.switcher.active() {
            for window in &self.windows {
                window.send_frame(
                    output,
                    self.start_time.elapsed(),
                    Some(Duration::from_millis(33)),
                    |_, _| Some(output.clone()),
                );
            }
        }
        self.space.refresh();
        self.popups.cleanup();
        let _ = self.display_handle.flush_clients();
    }
    fn animating(&self) -> bool {
        self.transition.is_some()
            || self
                .panel
                .theme
                .as_ref()
                .is_some_and(|theme| theme.animating())
    }
    fn next_wakeup(&self) -> Option<Duration> {
        slint::platform::duration_until_next_timer_update()
    }
    fn input(
        &mut self,
        event: InputEvent<LibinputInputBackend>,
        info: &DisplayInfo,
    ) -> Option<i32> {
        let action = super::input::dispatch(self, event, info);
        let _ = self.display_handle.flush_clients();
        action
    }
    fn suspended(&mut self) {
        if let Some(slot) = self.touch_slot {
            self.touch_up(slot, smithay::backend::input::InputTime::now(), true);
        }
        self.pointer_captured = false;
        self.finish_divider(false);
        let keyboard = self.seat.get_keyboard().unwrap();
        for key in keyboard.pressed_keys() {
            keyboard.input::<(), _>(
                self,
                key,
                smithay::backend::input::KeyState::Released,
                smithay::utils::SERIAL_COUNTER.next_serial(),
                smithay::backend::input::InputTime::now(),
                |_, _, _| smithay::input::keyboard::FilterResult::Forward,
            );
        }
        let _ = self.display_handle.flush_clients();
        if let Some(theme) = &self.panel.theme {
            theme.cancel_pointer();
        }
    }
    fn failed(&mut self, error: Error) {
        tracing::error!(%error, "Direct display failed");
        self.platform_error = Some(error.to_string());
        self.loop_signal.stop();
    }
}
