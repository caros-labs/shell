//! Opt-in diagnostics: CAROS_PROFILE=1; optional scripted launches via CAROS_PROFILE_SCENARIO=1.
use std::{
    collections::HashSet,
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(feature = "preview")]
use std::{collections::BTreeMap, time::Instant};

pub fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("CAROS_PROFILE").is_some())
}
pub fn event(name: &str, detail: impl std::fmt::Display) {
    if enabled() {
        eprintln!(
            "PROFILE_EVENT {} {name} {detail}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_micros()
        );
    }
}
pub fn once(name: &str, key: String) {
    if !enabled() {
        return;
    }
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    if SEEN
        .get_or_init(Default::default)
        .lock()
        .unwrap()
        .insert(format!("{name}:{key}"))
    {
        event(name, key);
    }
}
#[cfg(feature = "preview")]
#[derive(Default)]
pub struct Frames {
    samples: BTreeMap<String, Vec<f64>>,
    previous: Option<Instant>,
    mark: Option<Instant>,
    report: Option<Instant>,
    scenario_step: usize,
}
#[cfg(feature = "preview")]
impl Frames {
    pub fn begin(&mut self, home: bool) {
        if !enabled() {
            return;
        }
        let now = Instant::now();
        if let Some(previous) = self.previous.replace(now) {
            self.samples
                .entry(format!(
                    "{}.frame_interval",
                    if home { "home" } else { "app" }
                ))
                .or_default()
                .push(now.duration_since(previous).as_secs_f64() * 1000.);
        }
        self.mark = Some(now);
    }
    pub fn stage(&mut self, name: &str, home: bool) {
        if !enabled() {
            return;
        }
        let now = Instant::now();
        if let Some(mark) = self.mark.replace(now) {
            self.samples
                .entry(format!("{}.{name}", if home { "home" } else { "app" }))
                .or_default()
                .push(now.duration_since(mark).as_secs_f64() * 1000.);
        }
        let report = self.report.get_or_insert(now);
        if report.elapsed().as_secs() >= 2 {
            for (stage, samples) in &mut self.samples {
                if samples.is_empty() {
                    continue;
                }
                samples.sort_by(f64::total_cmp);
                eprintln!(
                    "PROFILE_STAGE {stage} n={} mean_ms={:.3} p50_ms={:.3} p95_ms={:.3} max_ms={:.3}",
                    samples.len(),
                    samples.iter().sum::<f64>() / samples.len() as f64,
                    samples[samples.len() / 2],
                    samples[(samples.len() - 1) * 95 / 100],
                    samples.last().unwrap()
                );
                samples.clear();
            }
            *report = now;
        }
    }
    pub fn scenario(&mut self, shell: &mut crate::Shell) {
        if std::env::var_os("CAROS_PROFILE_SCENARIO").is_none() || shell.panel.apps.len() < 3 {
            return;
        }
        let times = [3, 8, 10, 15, 17, 22, 24, 29];
        if self.scenario_step >= times.len()
            || shell.start_time.elapsed().as_secs() < times[self.scenario_step]
        {
            return;
        }
        if self.scenario_step.is_multiple_of(2) {
            let index = (self.scenario_step / 2) % 3;
            shell.activate_app(shell.panel.apps[index].id);
        } else {
            event("home", "scenario");
            shell.show_window(None);
        }
        self.scenario_step += 1;
    }
}
