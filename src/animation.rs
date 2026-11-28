//! Icon-origin compositor motion. Clients keep their final configured size.
use crate::{Shell, layout::Rect};
use smithay::{backend::renderer::element::memory::MemoryRenderBuffer, desktop::Window};
use std::time::{Duration, Instant};

const DURATION: Duration = Duration::from_millis(480);

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
impl From<Rect> for Pose {
    fn from(r: Rect) -> Self {
        Self {
            x: r.x as f64,
            y: r.y as f64,
            width: r.width as f64,
            height: r.height as f64,
        }
    }
}
impl Pose {
    fn blend(self, end: Self, progress: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * progress;
        Self {
            x: mix(self.x, end.x),
            y: mix(self.y, end.y),
            width: mix(self.width, end.width).max(1.),
            height: mix(self.height, end.height).max(1.),
        }
    }
}

// Analytic damped spring: independent of frame rate, with a restrained overshoot.
fn spring(seconds: f64) -> f64 {
    let damping = 16.;
    let frequency = 13.;
    1. - (-damping * seconds).exp()
        * ((frequency * seconds).cos() + damping / frequency * (frequency * seconds).sin())
}

pub struct Transition {
    pub window: Window,
    pub body: Rect,
    pub home: MemoryRenderBuffer,
    pub closing: bool,
    from: Pose,
    to: Pose,
    started: Option<Instant>,
    created: Instant,
}
impl Transition {
    pub fn new(
        window: Window,
        body: Rect,
        origin: Rect,
        home: MemoryRenderBuffer,
        closing: bool,
        previous: Option<Pose>,
    ) -> Self {
        let now = Instant::now();
        let (from, to) = if closing {
            (body.into(), origin.into())
        } else {
            (origin.into(), body.into())
        };
        Self {
            window,
            body,
            home,
            closing,
            from: previous.unwrap_or(from),
            to,
            started: closing.then_some(now),
            created: now,
        }
    }
    pub fn tick(&mut self, now: Instant) -> bool {
        if !self.window.toplevel().is_some_and(|s| s.alive()) {
            return true;
        }
        if self.started.is_none() && self.window.geometry().size.w > 0 {
            self.started = Some(now);
        }
        self.started.map_or_else(
            || now.duration_since(self.created) > Duration::from_secs(5),
            |start| now.duration_since(start) >= DURATION,
        )
    }
    pub fn pose(&self, now: Instant) -> Pose {
        let elapsed = self.started.map_or(0., |start| {
            now.saturating_duration_since(start).as_secs_f64()
        });
        self.from.blend(self.to, spring(elapsed))
    }
    pub fn alpha(&self, now: Instant) -> f32 {
        let elapsed = self.started.map_or(0., |start| {
            now.saturating_duration_since(start).as_secs_f64()
        });
        if self.closing {
            (1. - (elapsed / 0.30).powi(3)).clamp(0., 1.) as f32
        } else {
            (elapsed / 0.08).clamp(0., 1.) as f32
        }
    }
}

impl Shell {
    pub fn animation_origin(&self, window: &Window) -> Option<Rect> {
        let theme = self.panel.theme.as_ref()?;
        let size = theme.launch_icon_size()?;
        let id = self.window_app_id(window);
        let index = self
            .panel
            .apps
            .iter()
            .position(|a| Some(a.id) == id)
            .and_then(|i| i.checked_sub(self.panel.launcher_scroll))
            .filter(|i| *i < self.layout.grid_capacity());
        let tile = index
            .map(|i| self.layout.launcher_tile(i))
            .unwrap_or(self.layout.home());
        Some(Rect {
            x: tile.x + (tile.width - size) / 2,
            y: tile.y,
            width: size,
            height: size,
        })
    }
    pub fn advance_transition(&mut self) {
        if self
            .transition
            .as_mut()
            .is_some_and(|motion| motion.tick(Instant::now()))
        {
            self.transition = None;
            self.panel.previous.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spring_starts_at_icon_overshoots_and_settles() {
        assert_eq!(spring(0.), 0.);
        assert!(spring(0.15) > 0.8);
        assert!(spring(0.30) > 1.);
        assert!((spring(0.48) - 1.).abs() < 0.002);
        let start = Pose::from(Rect {
            x: 100,
            y: 50,
            width: 140,
            height: 140,
        });
        let end = Pose::from(Rect {
            x: 0,
            y: 44,
            width: 1920,
            height: 436,
        });
        let pose = start.blend(end, 1.);
        assert_eq!((pose.x, pose.width), (0., 1920.));
        assert!(end.blend(start, 1.03).width > 0.);
    }
}
