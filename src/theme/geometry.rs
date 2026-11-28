use super::ThemeRuntime;
use crate::layout::{Layout, Rect, TaskbarSide};
use caros_shell::theme_geometry::ThemeGeometry;
use slint::Model;
use slint_interpreter::Value;
impl ThemeRuntime {
    pub fn app_header_height(&self) -> i32 {
        self.number("app-header-height").unwrap_or(44)
    }

    fn number(&self, key: &str) -> Result<i32, String> {
        match self.instance.get_property(key).map_err(|e| e.to_string())? {
            Value::Number(n) if n.is_finite() && (0.0..=16384.0).contains(&n) => {
                Ok(n.round() as i32)
            }
            _ => Err(format!("Invalid geometry: {key}")),
        }
    }
    fn rect(&self, key: &str) -> Result<Rect, String> {
        let Value::Model(model) = self.instance.get_property(key).map_err(|e| e.to_string())?
        else {
            return Err(format!("Missing rectangle: {key}"));
        };
        let mut values = [0; 4];
        for (i, value) in values.iter_mut().enumerate() {
            let Some(Value::Number(n)) = model.row_data(i) else {
                return Err(format!("Invalid rectangle: {key}"));
            };
            if !n.is_finite() || !(0.0..=16384.0).contains(&n) {
                return Err(format!("Invalid rectangle: {key}"));
            }
            *value = n.round() as i32;
        }
        Ok(Rect {
            x: values[0],
            y: values[1],
            width: values[2],
            height: values[3],
        })
    }
    pub fn overlay_contains(&self, x: f64, y: f64) -> bool {
        matches!(
            self.instance.get_property("taskbar-overlay"),
            Ok(Value::Bool(true))
        ) && self.rect("home-rect").is_ok_and(|rect| rect.contains(x, y))
    }
    pub fn layout(&self, base: Layout) -> Result<Layout, String> {
        let size = slint::PhysicalSize::new(base.width as u32, base.height as u32);
        if self.window.size() != size {
            self.window.set_size(size);
        }
        self.set(
            "right-taskbar",
            Value::Bool(base.side == TaskbarSide::Right),
        )?;
        let g = ThemeGeometry {
            content: self.rect("content-rect")?,
            taskbar: self.rect("taskbar-rect")?,
            home: self.rect("home-rect")?,
            row: self.rect("task-row")?,
            row_step: self.number("task-step")?,
            row_count: self.number("task-count")? as usize,
            tile: self.rect("grid-tile")?,
            columns: self.number("grid-columns")? as usize,
            rows: self.number("grid-rows")? as usize,
            tile_step_x: self.number("grid-step-x")?,
            tile_step_y: self.number("grid-step-y")?,
            menu: self.rect("menu-row")?,
            menu_step: self.number("menu-step")?,
        };
        if g.columns == 0
            || g.rows == 0
            || g.columns * g.rows > 512
            || g.row_count > 512
            || g.row_step < 1
            || g.menu_step < 1
            || g.tile_step_x < 1
            || g.tile_step_y < 1
        {
            return Err("Invalid theme item counts/spacing".into());
        }
        for r in [g.content, g.taskbar, g.home, g.row, g.tile, g.menu] {
            if r.width < 1
                || r.height < 1
                || r.x + r.width > base.width
                || r.y + r.height > base.height
            {
                return Err("Theme rectangle is outside the output".into());
            }
        }
        let a = g.content;
        let b = g.taskbar;
        // Optional opt-in for floating chrome; existing themes reserve their rail.
        let overlay = matches!(
            self.instance.get_property("taskbar-overlay"),
            Ok(Value::Bool(true))
        );
        if !overlay
            && a.x < b.x + b.width
            && b.x < a.x + a.width
            && a.y < b.y + b.height
            && b.y < a.y + a.height
        {
            return Err("Theme taskbar overlaps its app area".into());
        }
        Ok(Layout {
            content: g.content,
            sidebar: g.taskbar,
            geometry: Some(g),
            ..base
        })
    }
}
