//! Render an SVG using the same image decoder as the shell, emitting an RGBA PAM.
//! Usage: cargo run --example rasterize_image -- source.svg output.pam
use std::{io::Write, path::Path};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("usage: rasterize_image SOURCE OUTPUT.pam".into());
    }
    let image = slint::Image::load_from_path(Path::new(&args[0]))?;
    let pixels = image.to_rgba8().ok_or("Cannot rasterize image")?;
    let mut output = std::fs::File::create(&args[1])?;
    write!(
        output,
        "P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n",
        pixels.width(),
        pixels.height()
    )?;
    output.write_all(pixels.as_bytes())?;
    Ok(())
}
