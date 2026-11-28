//! Two-pane navigation policy, independent of compositor surfaces and theme widgets.
use crate::layout::Rect;
pub const HEADER: i32 = 44;
const GAP: i32 = 8;
const MIN_PANE: i32 = 240;

#[derive(Clone, Debug)]
pub struct Workspace<T> {
    pub panes: [Option<T>; 2],
    pub focused: usize,
    pub split: bool,
    pub home: bool,
    pub ratio: u8,
    saved: Option<([Option<T>; 2], u8)>,
}
impl<T> Default for Workspace<T> {
    fn default() -> Self {
        Self {
            panes: [None, None],
            focused: 0,
            split: false,
            home: true,
            ratio: 50,
            saved: None,
        }
    }
}
impl<T: Clone + PartialEq> Workspace<T> {
    pub fn select(&mut self, item: T) {
        if let Some(index) = self.panes.iter().position(|p| p.as_ref() == Some(&item)) {
            self.focused = index;
        } else {
            self.panes[self.focused] = Some(item);
        }
        self.home = false;
    }
    pub fn move_to(&mut self, index: usize, side: usize, other: Option<T>) {
        if index > 1 || side > 1 {
            return;
        }
        let Some(item) = self.panes[index].clone() else {
            return;
        };
        if self.split {
            if index != side {
                self.panes.swap(0, 1);
                self.ratio = 100 - self.ratio;
            }
        } else {
            self.panes = [None, None];
            self.panes[side] = Some(item.clone());
            self.panes[1 - side] = other.filter(|other| other != &item);
            self.ratio = 50;
        }
        self.split = true;
        self.focused = side;
        self.home = false;
        self.saved = None;
    }
    pub fn expand(&mut self, index: usize) {
        let Some(item) = self.panes.get(index).and_then(Clone::clone) else {
            return;
        };
        if self.split {
            self.saved = Some((self.panes.clone(), self.ratio));
        }
        self.panes = [Some(item), None];
        self.focused = 0;
        self.split = false;
        self.home = false;
    }
    pub fn restore(&mut self) {
        if let Some((panes, ratio)) = self.saved.take() {
            let active = self.panes[self.focused].clone();
            self.focused = panes.iter().position(|p| *p == active).unwrap_or(0);
            self.panes = panes;
            self.ratio = ratio;
            self.split = true;
            self.home = false;
        }
    }
    pub fn can_restore(&self) -> bool {
        self.saved.is_some()
    }
    pub fn resize(&mut self, index: usize, grow: bool) {
        if !self.split || index > 1 {
            return;
        }
        let left_grows = grow == (index == 0);
        self.ratio = if left_grows {
            (self.ratio + 10).min(60)
        } else {
            self.ratio.saturating_sub(10).max(40)
        };
    }
    pub fn retain(&mut self, alive: impl Fn(&T) -> bool) -> bool {
        let mut removed = false;
        for pane in &mut self.panes {
            if pane.as_ref().is_some_and(|item| !alive(item)) {
                *pane = None;
                removed = true;
            }
        }
        if self
            .saved
            .as_ref()
            .is_some_and(|(panes, _)| panes.iter().flatten().any(|item| !alive(item)))
        {
            self.saved = None;
        }
        if removed {
            if let Some(item) = self.panes.iter().flatten().next().cloned() {
                self.panes = [Some(item), None];
                self.focused = 0;
                self.split = false;
            } else {
                self.home = true;
                self.split = false;
                self.focused = 0;
            }
        }
        removed
    }
    pub fn rectangles(&self, content: Rect) -> Vec<(usize, Rect)> {
        if self.home {
            return vec![];
        }
        if !self.split || content.width < MIN_PANE * 2 + GAP {
            return vec![(self.focused, content)];
        }
        let width = content.width - GAP;
        let left = (width * self.ratio as i32 / 100).clamp(MIN_PANE, width - MIN_PANE);
        vec![
            (
                0,
                Rect {
                    width: left,
                    ..content
                },
            ),
            (
                1,
                Rect {
                    x: content.x + left + GAP,
                    width: width - left,
                    ..content
                },
            ),
        ]
    }
    pub fn body(rect: Rect) -> Rect {
        Rect {
            y: rect.y + HEADER.min(rect.height - 1),
            height: (rect.height - HEADER).max(1),
            ..rect
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn area(width: i32) -> Rect {
        Rect {
            x: 144,
            y: 0,
            width,
            height: 480,
        }
    }
    #[test]
    fn move_swap_focus_expand_restore_and_home_preserve_navigation() {
        let mut w = Workspace::default();
        w.select("map");
        w.move_to(0, 0, Some("music"));
        assert_eq!(w.panes, [Some("map"), Some("music")]);
        w.select("music");
        assert_eq!(w.focused, 1);
        w.resize(1, true);
        assert_eq!(w.ratio, 40);
        w.move_to(1, 0, None);
        assert_eq!(w.panes, [Some("music"), Some("map")]);
        assert_eq!(w.ratio, 60);
        w.expand(0);
        assert!(!w.split);
        w.restore();
        assert!(w.split);
        assert_eq!(w.ratio, 60);
        w.home = true;
        assert!(w.rectangles(area(1776)).is_empty());
        w.select("map");
        assert_eq!(w.panes, [Some("music"), Some("map")]);
        assert_eq!(w.focused, 1);
    }
    #[test]
    fn empty_slot_replacement_close_and_small_displays() {
        let mut w = Workspace::default();
        w.select("one");
        w.move_to(0, 1, None);
        w.focused = 0;
        w.select("two");
        assert_eq!(w.panes, [Some("two"), Some("one")]);
        w.select("three");
        assert_eq!(w.panes, [Some("three"), Some("one")]);
        for ratio in [40, 50, 60] {
            w.ratio = ratio;
            let rectangles = w.rectangles(area(1776));
            assert_eq!(rectangles[0].1.width + rectangles[1].1.width + GAP, 1776);
            assert_eq!(
                rectangles[0].1.x + rectangles[0].1.width + GAP,
                rectangles[1].1.x
            );
        }
        assert_eq!(w.rectangles(area(400)).len(), 1);
        assert!(w.split);
        assert!(w.retain(|item| *item != "three"));
        assert_eq!(w.panes, [Some("one"), None]);
        assert!(!w.split);
    }
}
