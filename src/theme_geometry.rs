//! Geometry exported by a theme; shared by rendering and window placement.
use crate::layout::Rect;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeGeometry {
    pub content: Rect,
    pub taskbar: Rect,
    pub home: Rect,
    pub row: Rect,
    pub row_step: i32,
    pub row_count: usize,
    pub tile: Rect,
    pub columns: usize,
    pub rows: usize,
    pub tile_step_x: i32,
    pub tile_step_y: i32,
    pub menu: Rect,
    pub menu_step: i32,
}
