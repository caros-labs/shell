mod bridge;
mod geometry;
mod package;
mod platform;
#[cfg(any(feature = "preview", test))]
mod reload;
mod switcher;
#[cfg(feature = "preview")]
pub use reload::ThemeWatcher;
#[cfg(test)]
mod gesture_tests;
#[cfg(test)]
mod profile_tests;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod switcher_tests;
#[cfg(test)]
mod tests;
use slint::{
    ComponentHandle,
    platform::{
        PointerEventButton, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor},
    },
};
use slint_interpreter::{ComponentInstance, Value};
use smithay::{
    backend::{allocator::Fourcc, renderer::element::memory::MemoryRenderBuffer},
    utils::{Rectangle, Transform},
};
use std::{cell::RefCell, path::Path, rc::Rc};
#[derive(Debug)]
pub struct Action {
    pub name: String,
    pub app: String,
}
pub struct ThemeRuntime {
    instance: ComponentInstance,
    window: Rc<MinimalSoftwareWindow>,
    actions: Rc<RefCell<Vec<Action>>>,
    pixels: Vec<PremultipliedRgbaColor>,
    buffer: MemoryRenderBuffer,
    size: (i32, i32),
}
impl ThemeRuntime {
    pub fn load(path: Option<&Path>) -> Result<Self, String> {
        let window = platform::install()?;
        let default = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/basic");
        match Self::create(package::compile(path.unwrap_or(&default)), window.clone()) {
            Ok(theme) => Ok(theme),
            Err(error) => {
                tracing::warn!(%error,"Theme rejected; using bundled Basic");
                Self::create(package::bundled(), window)
            }
        }
    }
    pub fn fallback(self) -> Result<Self, String> {
        let window = self.window.clone();
        drop(self);
        Self::create(package::bundled(), window)
    }
    fn create(
        definition: Result<slint_interpreter::ComponentDefinition, String>,
        window: Rc<MinimalSoftwareWindow>,
    ) -> Result<Self, String> {
        let instance = definition?.create().map_err(|e| e.to_string())?;
        let actions = Rc::new(RefCell::new(Vec::new()));
        let queue = actions.clone();
        instance
            .set_callback("request", move |args| {
                if let [Value::String(name), Value::String(app)] = args {
                    queue.borrow_mut().push(Action {
                        name: name.to_string(),
                        app: app.to_string(),
                    });
                }
                Value::Void
            })
            .map_err(|e| e.to_string())?;
        let theme = Self {
            instance,
            window,
            actions,
            pixels: Vec::new(),
            buffer: MemoryRenderBuffer::new(Fourcc::Abgr8888, (1, 1), 1, Transform::Normal, None),
            size: (0, 0),
        };
        for (name, value) in [
            ("app-visible", Value::Bool(false)),
            ("connected", Value::Bool(false)),
            ("message", Value::String("".into())),
            ("menu-app", Value::String("".into())),
            ("apps", Value::Model(Default::default())),
            ("tasks", Value::Model(Default::default())),
            ("panes", Value::Model(Default::default())),
            ("window-menu", Value::Number(-1.0)),
            ("split-active", Value::Bool(false)),
            ("restore-available", Value::Bool(false)),
        ] {
            theme.set(name, value)?;
        }
        for side in [
            crate::layout::TaskbarSide::Left,
            crate::layout::TaskbarSide::Right,
        ] {
            for (w, h) in [(640, 240), (1920, 480)] {
                theme.layout(crate::layout::Layout::with_side(w, h, side))?;
            }
        }
        theme.instance.show().map_err(|e| e.to_string())?;
        Ok(theme)
    }
    fn set(&self, key: &str, value: Value) -> Result<(), String> {
        self.instance
            .set_property(key, value)
            .map_err(|e| format!("Theme contract {key}: {e}"))
    }
    #[cfg(feature = "drm")]
    pub fn animating(&self) -> bool {
        self.window.has_active_animations()
    }
    pub fn launch_icon_size(&self) -> Option<i32> {
        match self.instance.get_property("launch-icon-size") {
            Ok(Value::Number(n)) if (1.0..=512.0).contains(&n) => Some(n.round() as i32),
            _ => None,
        }
    }
    pub fn snapshot(&mut self, width: i32, height: i32) -> MemoryRenderBuffer {
        // Keep the live gesture handle out of cached Home imagery to avoid ghosts.
        let snapshot_mode = self.set("snapshot-mode", Value::Bool(true)).is_ok();
        self.render(width, height);
        let bytes: Vec<_> = self
            .pixels
            .iter()
            .flat_map(|p| [p.red, p.green, p.blue, p.alpha])
            .collect();
        if snapshot_mode {
            let _ = self.set("snapshot-mode", Value::Bool(false));
        }
        MemoryRenderBuffer::from_slice(
            &bytes,
            Fourcc::Abgr8888,
            (width, height),
            1,
            Transform::Normal,
            None,
        )
    }
    pub fn pane_menu_visible(&self) -> bool {
        matches!(self.instance.get_property("menu-progress"), Ok(Value::Number(n)) if n > 0.001)
    }
    pub fn pointer(&self, x: f64, y: f64, kind: &str) {
        if kind == "down" {
            let _ = self.set(
                "switcher-pointer-index",
                Value::Number(self.switcher_pointer_index(x, y) as f64),
            );
        }
        let position = slint::LogicalPosition::new(x as f32, y as f32);
        let event = match kind {
            "down" => WindowEvent::PointerPressed {
                position,
                button: PointerEventButton::Left,
            },
            "up" => WindowEvent::PointerReleased {
                position,
                button: PointerEventButton::Left,
            },
            _ => WindowEvent::PointerMoved { position },
        };
        self.window.dispatch_event(event);
    }
    pub fn scroll(&self, x: f64, y: f64, delta: f64) {
        self.window.dispatch_event(WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(x as f32, y as f32),
            delta_x: 0.,
            delta_y: -delta as f32,
        });
    }
    pub fn cancel_pointer(&self) {
        self.window.dispatch_event(WindowEvent::PointerExited);
        self.pointer(-1.0, -1.0, "up");
    }
    pub fn actions(&self) -> Vec<Action> {
        std::mem::take(&mut *self.actions.borrow_mut())
    }
    pub fn render(&mut self, width: i32, height: i32) -> &MemoryRenderBuffer {
        slint::platform::update_timers_and_animations();
        if self.size != (width, height) {
            self.size = (width, height);
            self.pixels = vec![Default::default(); (width * height) as usize];
            self.buffer = MemoryRenderBuffer::new(
                Fourcc::Abgr8888,
                (width, height),
                1,
                Transform::Normal,
                None,
            );
            self.window.request_redraw();
        }
        let raster_start = std::time::Instant::now();
        let mut damage = Vec::new();
        if self.window.draw_if_needed(|renderer| {
            damage = renderer
                .render(&mut self.pixels, width as usize)
                .iter()
                .map(|(origin, size)| {
                    Rectangle::new(
                        (origin.x, origin.y).into(),
                        (size.width as i32, size.height as i32).into(),
                    )
                })
                .collect();
        }) {
            let raster_ms = raster_start.elapsed().as_secs_f64() * 1000.;
            let copy_start = std::time::Instant::now();
            self.buffer
                .render()
                .draw(|bytes| {
                    for rect in &damage {
                        for y in rect.loc.y..rect.loc.y + rect.size.h {
                            let start = y as usize * width as usize + rect.loc.x as usize;
                            let end = start + rect.size.w as usize;
                            for (pixel, target) in self.pixels[start..end]
                                .iter()
                                .zip(bytes[start * 4..end * 4].as_chunks_mut::<4>().0.iter_mut())
                            {
                                target.copy_from_slice(&[
                                    pixel.red,
                                    pixel.green,
                                    pixel.blue,
                                    pixel.alpha,
                                ]);
                            }
                        }
                    }
                    Ok::<_, std::convert::Infallible>(damage)
                })
                .unwrap();
            if crate::timing::enabled() {
                crate::timing::event(
                    "theme_raster",
                    format!(
                        "raster_ms={raster_ms:.3} copy_ms={:.3}",
                        copy_start.elapsed().as_secs_f64() * 1000.
                    ),
                );
            }
        }
        &self.buffer
    }
}
