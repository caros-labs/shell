#!/usr/bin/env bash
# Regenerate the runtime PNG from the editable SVG using Slint's renderer.
set -euo pipefail
shell_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
assets="$shell_root/themes/blank/assets"
temporary="$(mktemp -d)"
trap 'rm -rf -- "$temporary"' EXIT
cargo run --quiet --locked --offline --manifest-path "$shell_root/Cargo.toml" --example rasterize_image -- "$assets/wallpaper.svg" "$temporary/wallpaper.pam"
convert "$temporary/wallpaper.pam" -depth 8 "$temporary/wallpaper.png"
mv -- "$temporary/wallpaper.png" "$assets/wallpaper.png"
