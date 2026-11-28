//! Backend selection; native Linux hardware support lives in ../platform.
#[cfg(feature = "drm")]
mod direct;
#[cfg(feature = "drm")]
mod input;

pub fn start(
    event_loop: &mut smithay::reexports::calloop::EventLoop<'static, crate::Shell>,
    state: &mut crate::Shell,
) -> Result<(), Box<dyn std::error::Error>> {
    let backend = std::env::var("CAROS_BACKEND").unwrap_or_else(|_| {
        if cfg!(feature = "drm") {
            "drm".into()
        } else {
            "preview".into()
        }
    });
    match backend.as_str() {
        #[cfg(feature = "drm")]
        "drm" => direct::start(event_loop, state),
        #[cfg(feature = "preview")]
        "preview" => crate::winit::init_winit(event_loop, state),
        _ => Err(format!(
            "Backend {backend:?} is unavailable in this build; enable drm or preview explicitly"
        )
        .into()),
    }
}

/// Capability query used by deployment before it changes the boot configuration.
pub fn command() -> Result<bool, Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return Ok(false);
    }
    if args == ["--backend-info"] {
        println!(
            "{}",
            serde_json::json!({"drm": cfg!(feature="drm"), "preview": cfg!(feature="preview")})
        );
        return Ok(true);
    }
    Err("Usage: caros-shell [--backend-info]; select the runtime backend with CAROS_BACKEND".into())
}
