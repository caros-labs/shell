//! Shared geometry for drawing, input routing and app placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
impl Rect {
    pub fn contains(self, x: f64, y: f64) -> bool {
        x >= self.x as f64
            && y >= self.y as f64
            && x < (self.x + self.width) as f64
            && y < (self.y + self.height) as f64
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskbarSide {
    #[default]
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    pub sidebar: Rect,
    pub content: Rect,
    pub side: TaskbarSide,
    pub geometry: Option<crate::theme_geometry::ThemeGeometry>,
}
impl Layout {
    pub fn new(width: i32, height: i32) -> Self {
        Self::with_side(width, height, TaskbarSide::Left)
    }
    pub fn with_side(width: i32, height: i32, side: TaskbarSide) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let rail = 220.min(width / 3).max(1);
        Self {
            width,
            height,
            side,
            geometry: None,
            sidebar: Rect {
                x: if side == TaskbarSide::Left {
                    0
                } else {
                    width - rail
                },
                y: 0,
                width: rail,
                height,
            },
            content: Rect {
                x: if side == TaskbarSide::Left { rail } else { 0 },
                y: 0,
                width: (width - rail).max(1),
                height,
            },
        }
    }
    pub fn resized(self, width: i32, height: i32) -> Self {
        Self::with_side(width, height, self.side)
    }
    pub fn home(self) -> Rect {
        if let Some(g) = self.geometry {
            return g.home;
        }
        let size = 80.min(self.sidebar.width - 16).max(1);
        Rect {
            x: self.sidebar.x + (self.sidebar.width - size) / 2,
            y: (self.height - size - 8).max(0),
            width: size,
            height: size,
        }
    }
    pub fn app_row(self, index: usize) -> Rect {
        if let Some(g) = self.geometry {
            return Rect {
                y: g.row.y + index as i32 * g.row_step,
                ..g.row
            };
        }
        Rect {
            x: self.sidebar.x + 8,
            y: 32 + index as i32 * 52,
            width: (self.sidebar.width - 16).max(1),
            height: 44,
        }
    }
    pub fn visible_rows(self) -> usize {
        if let Some(g) = self.geometry {
            return g.row_count;
        }
        ((self.home().y - 40).max(0) / 52) as usize
    }
    pub fn grid_columns(self) -> usize {
        if let Some(g) = self.geometry {
            return g.columns;
        }
        ((self.content.width - 32) / 200).max(1) as usize
    }
    pub fn grid_capacity(self) -> usize {
        if let Some(g) = self.geometry {
            return g.columns * g.rows;
        }
        self.grid_columns() * ((self.height - 96) / 80).max(1) as usize
    }
    pub fn launcher_tile(self, index: usize) -> Rect {
        if let Some(g) = self.geometry {
            return Rect {
                x: g.tile.x + (index % g.columns) as i32 * g.tile_step_x,
                y: g.tile.y + (index / g.columns) as i32 * g.tile_step_y,
                ..g.tile
            };
        }
        let cols = self.grid_columns();
        let width = (self.content.width - 32).max(1) / cols as i32;
        Rect {
            x: self.content.x + 16 + (index % cols) as i32 * width,
            y: 72 + (index / cols) as i32 * 80,
            width: (width - 12).max(1),
            height: 64,
        }
    }
    pub fn menu_action(self, index: usize) -> Rect {
        if let Some(g) = self.geometry {
            return Rect {
                y: g.menu.y + index as i32 * g.menu_step,
                ..g.menu
            };
        }
        Rect {
            x: self.content.x + 16,
            y: 24 + index as i32 * 52,
            width: 200.min(self.content.width - 32).max(1),
            height: 44,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn left_is_default_and_home_is_square() {
        let l = Layout::new(1920, 480);
        assert_eq!(l.content.x, 220);
        assert_eq!(l.content.width, 1700);
        assert_eq!(l.home().width, l.home().height);
        assert_eq!(l.home().y + l.home().height, 472);
    }
    #[test]
    fn resizing_preserves_side_and_separates_scrolling_from_home() {
        for side in [TaskbarSide::Left, TaskbarSide::Right] {
            for (w, h) in [(640, 240), (960, 480), (1920, 480)] {
                let l = Layout::with_side(1920, 480, side).resized(w, h);
                assert_eq!(l.side, side);
                assert_eq!(l.content.width + l.sidebar.width, w);
                assert!(!l.content.contains(l.sidebar.x as f64, 10.));
                for i in 0..l.visible_rows() {
                    assert!(l.app_row(i).y + 44 < l.home().y);
                }
                for i in 0..l.grid_capacity() {
                    let tile = l.launcher_tile(i);
                    assert!(tile.x + tile.width <= l.content.x + l.content.width);
                    assert!(tile.y + tile.height <= h);
                }
            }
        }
    }
}
