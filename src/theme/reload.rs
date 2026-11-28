//! Poll package contents and wait for a stable snapshot before recompiling.
use super::{ThemeRuntime, package, platform};
use crate::Shell;
use std::path::Path;
#[cfg(feature = "preview")]
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    path::PathBuf,
    time::{Duration, Instant},
};

#[cfg(feature = "preview")]
pub struct ThemeWatcher {
    path: PathBuf,
    observed: u64,
    attempted: u64,
    next_poll: Instant,
}
#[cfg(feature = "preview")]
impl ThemeWatcher {
    pub fn new(path: PathBuf) -> Self {
        let observed = fingerprint(&path);
        Self {
            path,
            observed,
            attempted: observed,
            next_poll: Instant::now(),
        }
    }
    pub fn poll(&mut self, shell: &mut Shell) {
        let now = Instant::now();
        if now < self.next_poll {
            return;
        }
        self.next_poll = now + Duration::from_millis(300);
        let current = fingerprint(&self.path);
        if current != self.observed {
            self.observed = current;
            return;
        }
        if current == self.attempted {
            return;
        }
        self.attempted = current;
        match shell.reload_theme(&self.path) {
            Ok(()) => eprintln!("Theme reloaded: {}", self.path.display()),
            Err(error) => eprintln!("Theme reload rejected; keeping previous theme: {error}"),
        }
    }
}
#[cfg(feature = "preview")]
fn fingerprint(path: &Path) -> u64 {
    fn visit(path: &Path, hash: &mut DefaultHasher) {
        path.hash(hash);
        if path.is_dir() {
            if let Ok(entries) = std::fs::read_dir(path) {
                let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
                paths.sort();
                for path in paths {
                    // Do not follow directory symlinks into cycles or unrelated trees.
                    if !path.is_symlink() {
                        visit(&path, hash);
                    }
                }
            }
        } else {
            std::fs::read(path).ok().hash(hash);
        }
    }
    let mut hash = DefaultHasher::new();
    visit(path, &mut hash);
    hash.finish()
}
impl Shell {
    pub fn reload_theme(&mut self, path: &Path) -> Result<(), String> {
        let candidate = ThemeRuntime::create(package::compile(path), platform::install()?)?;
        let layout = candidate.layout(self.layout)?;
        let active = if self.workspace.home {
            None
        } else {
            self.workspace.panes[self.workspace.focused]
                .as_ref()
                .and_then(|w| self.window_app_id(w))
        };
        candidate.sync(&self.panel, layout, active, !self.workspace.home)?;
        candidate.sync_workspace(self)?;
        self.finish_divider(false);
        self.switcher.close();
        self.transition = None;
        self.panel.theme = Some(candidate);
        self.panel.previous.clear();
        self.update_theme()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reload_updates_layout_and_keeps_last_good_theme_on_error() {
        let source = include_str!("../../themes/basic/ui/shell.slint");
        let fixture = super::super::tests::Fixture::new("reload", source, 2);
        let mut event_loop = smithay::reexports::calloop::EventLoop::try_new().unwrap();
        let display = smithay::reexports::wayland_server::Display::new().unwrap();
        let mut shell = Shell::new(
            &mut event_loop,
            display,
            &format!("caros-reload-{}", std::process::id()),
        );
        shell.reload_theme(&fixture.0).unwrap();
        assert_eq!(shell.layout.content.x, 220);
        std::fs::write(
            fixture.0.join("shell.slint"),
            source.replace("min(220,", "min(280,"),
        )
        .unwrap();
        shell.reload_theme(&fixture.0).unwrap();
        assert_eq!(shell.layout.content.x, 280);
        std::fs::write(fixture.0.join("shell.slint"), "invalid slint").unwrap();
        assert!(shell.reload_theme(&fixture.0).is_err());
        shell.update_theme().unwrap();
        assert_eq!(shell.layout.content.x, 280);
        std::fs::write(fixture.0.join("shell.slint"), source).unwrap();
        shell.reload_theme(&fixture.0).unwrap();
        assert_eq!(shell.layout.content.x, 220);
    }
}
