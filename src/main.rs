mod animation;
mod bridge;
mod handlers;
mod input;
mod interaction;
mod pane_render;
mod platform;
mod settings;
mod split_view;
mod state;
mod switcher;
mod switcher_render;
mod switcher_shadow;
mod theme;
mod timing;
mod touch;
mod ui;
mod windows;
#[cfg(feature = "preview")]
mod winit;
mod workspace_shell;
use caros_shell::layout;
use smithay::reexports::{calloop::EventLoop, wayland_server::Display};
use state::Shell;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if platform::command()? {
        return Ok(());
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .init();
    let mut event_loop = EventLoop::try_new()?;
    let mut state = Shell::new(
        &mut event_loop,
        Display::new()?,
        &std::env::var("CAROS_WAYLAND_DISPLAY").unwrap_or_else(|_| "caros-wayland-0".into()),
    );
    platform::start(&mut event_loop, &mut state)?;
    eprintln!(
        "CarOS Shell: WAYLAND_DISPLAY={}",
        state.socket_name.to_string_lossy()
    );
    event_loop.run(None, &mut state, |_| {})?;
    match state.platform_error.take() {
        Some(error) => Err(error.into()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod hosting_tests;
