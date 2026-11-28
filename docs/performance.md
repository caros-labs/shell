# Local preview timings — 2026-11-23

Measured the current unoptimized debug build at 1920 × 480, with the Blank theme and six placeholder apps. Three scripted cold launches used the same activation method as the launcher; these timings exclude physical input delivery and monitor scanout. First submit means submission to the host compositor, not confirmed physical presentation.

| Stage (ms) | Launch 1 | Launch 2 | Launch 3 |
| --- | ---: | ---: | ---: |
| Activation to bridge command | 38.38 | 34.77 | 13.33 |
| Core start RPC | 1.54 | 1.09 | 1.12 |
| RPC completion to Wayland toplevel | 1416.17 | 779.41 | 827.83 |
| Toplevel to first nonempty commit | 82.31 | 89.07 | 86.33 |
| Commit to first shell submit | 6.42 | 8.56 | 8.22 |
| Total | 1544.81 | 912.91 | 936.84 |

The shell's main thread spends 653–1281 ms rasterizing the home theme during these launches. App backend initialization overlaps that stall: it requires communication with the shell's Wayland server. These are overlapping times, not independent costs to add together. Runtime app-status updates cause theme model updates while Home is still visible, triggering expensive redraws.

Routine app frame intervals are about 8.3 ms (host cadence, not measured app animation rate). Theme synchronization is roughly 0.15–0.4 ms, composition roughly 0.3–0.8 ms, and submit roughly 0.07–0.2 ms. Theme directory polling is normally microseconds, with sampled scan peaks around 0.5–1.8 ms. Pixel copying on redraw costs about 6 ms, with some ~21 ms samples.

## Controlled software redraw comparison

Three Home/app cycles per variant, same debug renderer at 1920 × 480. Variants were temporary copies; the live design remains unchanged.

| Variant | Median Home redraw |
| --- | ---: |
| Original | 639.74 ms |
| No shadows | 625.96 ms |
| Flat icon fills | 644.61 ms |
| No wallpaper | 34.72 ms |

Correction: the initial ImageMagick SVG-to-PNG conversion produced a solid image, so its previously reported 33 ms timing was not a valid comparison of the same wallpaper. That result is withdrawn. Removing the wallpaper still identified its rendering path as the dominant cost; shadows were not the principal bottleneck.

## Applied wallpaper fix

The theme now loads `themes/blank/assets/wallpaper.png`. The editable SVG remains alongside it. The PNG is generated through Slint's own SVG decoder, then losslessly encoded, preserving the actual gradient artwork. The generated image was visually inspected.

A fresh sequential comparison using the same debug benchmark:

| Format | First Home draw | Repeated Home draws |
| --- | ---: | ---: |
| SVG | 1011.05 ms | 771.18 / 753.12 ms |
| Correct PNG | 139.25 ms | 55.64 / 55.58 ms |

Repeated redraws are about 14× faster in this comparison. The first PNG draw still includes decoding/setup. These are software redraw measurements, not end-to-end app launch timings. Debug-build numbers should not be treated as release or target-hardware measurements.

After editing the SVG, run `./scripts/render-wallpaper.sh` from the shell directory (requires ImageMagick's `convert`, plus the existing Rust dependencies). This uses the `rasterize_image` example to produce pixels with Slint, so ImageMagick only encodes pixels and does not interpret the SVG. The generated PNG is used directly during normal launches; conversion is not a startup step.

## Reproduce

- `CAROS_PROFILE=1 CAROS_PROFILE_SCENARIO=1 ./scripts/run-blank.sh 2> /tmp/caros-profile.log` from the shell directory: opt-in stage summaries and three cold launches plus one warm switch, ending on Home.
- `cargo test --locked --offline profile_theme_redraws -- --ignored --nocapture`: manual software redraw benchmark.
- Set `CAROS_PROFILE_THEME=/absolute/theme/path` for a benchmark variant.

Runtime launch events use epoch microseconds for cross-process correlation. Frame stages use monotonic clocks. Diagnostics are disabled by default. The scenario flag deliberately operates the preview; omit it for manual interaction profiling.

## Further local-preview optimization

- The IPC worker now waits on its command channel with a status-poll timeout. Start/stop commands wake it immediately instead of waiting for a 150 ms polling sleep. Offline-backoff commands are discarded.
- The software theme renderer reuses its pixel buffer and copies/uploads only dirty rectangles. Small interactions no longer require full-screen repaint and upload.
- Development builds optimize `i-slint-core`, `i-slint-renderer-software`, and the shell's own hot loops; debug symbols and theme hot reload remain available.

Measured with the PNG wallpaper at 1920 × 480:

| Measurement | Result |
| --- | ---: |
| Repeated full Home redraw | 17–22 ms (previously ~56 ms) |
| Icon hover redraw | 1.7–2.1 ms |
| Activation to worker dispatch, three launches | 0.130 / 0.119 / 0.156 ms |
| Cold activation to first submit, three launches | 237.36 / 227.67 / 245.52 ms |

Cold-launch times are scripted activation-to-host-submission timings, not physical tap-to-photon measurements. No app preloading was used. The changes pass the existing tests, real Core/Wayland hosting integration, and a pixel comparison of partial versus full redraws through hover, hiding, restoring Home, and resizing.

## Direct-display integration — desktop check, 2026-11-26

The Pi build now links the sibling `caros-platform` library and uses DRM/KMS,
GBM/EGL/GLES and page-flip pacing directly. The deployment build excludes the
windowed preview backend. Identical Core status snapshots are deduplicated before
waking the compositor; native display requests are coalesced while a flip is
pending. There is no native theme-directory polling or unconditional idle redraw
loop. Software UI rasterization remains in the theme renderer.

The headless Core/SDK/Wayland hosting integration passed with the `drm` feature.
The existing software theme benchmark was then run with the same native-feature
test binary at 1920 × 480 on the development desktop, with optimized development
pixel loops (not a release build):

| Measurement | Result |
| --- | --- |
| Initial Home raster | 69.669 ms |
| Repeated full Home raster | 13.509 / 13.391 ms |
| App-visible chrome raster | 3.888–3.925 ms |
| Icon hover/unhover raster | 1.378–1.613 ms |

These numbers describe software theme rendering only, not native DRM performance,
GPU time, physical presentation or Pi frame times. They are a cross-check, not a
controlled before/after comparison. Native launch latency, idle/active CPU,
memory, thermal behavior and frame pacing cannot be validated without the target
Pi/display; they remain outstanding. `CAROS_PROFILE=1` on the direct backend now
reports CPU frame preparation and submit-to-page-flip latency percentiles to help
with that measurement. A 60 Hz mode is not proof of sustained 60 FPS.
