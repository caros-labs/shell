use crate::layout::Rect;
use crate::switcher::Preview;
use slint::{Model, VecModel};
use slint_interpreter::Value;
use smithay::backend::renderer::element::memory::MemoryRenderBuffer;
use std::rc::Rc;

impl super::ThemeRuntime {
    pub fn supports_switcher(&self) -> bool {
        self.instance.get_property("switcher-open").is_ok()
    }
    pub fn set_switcher(&self, active: bool, apps: Vec<Value>) {
        let _ = self.set("switcher-open", Value::Bool(active));
        let _ = self.set(
            "running-apps",
            Value::Model(Rc::new(VecModel::from(apps)).into()),
        );
    }
    pub fn switcher_background(&mut self, width: i32, height: i32) -> MemoryRenderBuffer {
        let _ = self.set("switcher-background-mode", Value::Bool(true));
        let buffer = self.snapshot(width, height);
        let _ = self.set("switcher-background-mode", Value::Bool(false));
        buffer
    }
    pub fn switcher_pointer_index(&self, x: f64, y: f64) -> i32 {
        if !matches!(
            self.instance.get_property("switcher-open"),
            Ok(Value::Bool(true))
        ) {
            return -1;
        }
        self.switcher_previews()
            .iter()
            .enumerate()
            .filter(|(_, preview)| {
                Rect {
                    x: preview.rect.x + preview.exposed_offset,
                    y: preview.rect.y,
                    width: preview.exposed_width,
                    height: preview.rect.height,
                }
                .contains(x, y)
            })
            .min_by(|(_, a), (_, b)| a.depth.total_cmp(&b.depth))
            .map_or(-1, |(index, _)| index as i32)
    }
    pub fn switcher_previews(&self) -> Vec<Preview> {
        let number = |name| match self.instance.get_property(name) {
            Ok(Value::Number(n)) => n,
            _ => 0.,
        };
        let text = |name| match self.instance.get_property(name) {
            Ok(Value::String(s)) => s.to_string(),
            _ => String::new(),
        };
        let Ok(Value::Model(apps)) = self.instance.get_property("running-apps") else {
            return Vec::new();
        };
        let drag = text("switcher-drag-id");
        (0..apps.row_count())
            .filter_map(|i| {
                let Value::Struct(app) = apps.row_data(i)? else {
                    return None;
                };
                let Value::String(id) = app.get_field("id")? else {
                    return None;
                };
                let focused = number("switcher-focused") as usize;
                let base_width = number("switcher-card-width");
                let step = number("switcher-step");
                let position = number("switcher-scroll") / step;
                let scale_for = |index: usize| {
                    1. / (1.
                        + (1. / number("switcher-side-scale") - 1.)
                            * (index as f64 - position).abs())
                };
                let inset_for = |index| base_width * (1. - scale_for(index)) / 2.;
                let x_for = |index: usize| {
                    let distance = index as f64 - position;
                    number("switcher-first-x")
                        + step * distance * 1.55 / (1. + 0.55 * distance.abs())
                        + inset_for(index)
                };
                let width = base_width * scale_for(i);
                let height = number("switcher-card-height") * scale_for(i);
                let exposed_offset = if i > focused {
                    (x_for(i - 1) + base_width * scale_for(i - 1) - x_for(i)).max(0.)
                } else {
                    0.
                };
                let exposed_width = if i == focused {
                    width
                } else if i < focused {
                    (x_for(i + 1) - x_for(i)).clamp(0., width)
                } else {
                    width - exposed_offset
                };
                let y = number("switcher-card-y")
                    + number("switcher-entry-lift")
                    + (number("switcher-card-height") - height) / 2.
                    + if id.as_str() == drag {
                        number("switcher-drag-y")
                    } else {
                        0.
                    };
                Some(Preview {
                    id: id.as_str().parse().ok()?,
                    depth: (i as f64 - position).abs(),
                    exposed_offset: exposed_offset as i32,
                    exposed_width: exposed_width as i32,
                    rect: Rect {
                        x: x_for(i) as i32,
                        y: y as i32,
                        width: width as i32,
                        height: (height as i32).max(1),
                    },
                })
            })
            .collect()
    }
}
