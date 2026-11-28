# App transitions

The Blank theme opts into icon-origin motion by exposing `launch-icon-size`. App opening expands a real Wayland surface from its launcher icon to the app viewport. Returning Home reverses the motion. Both use a 480 ms analytical damped spring with restrained overshoot and a short opacity ramp.

Animation runs in the compositor: the client receives its final size once, while the GPU scales and blends its surface over a cached Home texture. The gesture handle remains in the top chrome layer. Cold launches wait for the first nonempty app commit before starting the spring. Pointer input is withheld from moving app surfaces; the Home gesture remains available.

Navigation during motion preserves the current rectangle when reversing the same app. Resize, theme reload, and app exit cancel active motion safely. Split workspaces retain their existing behavior. Process termination itself is not animated: the close-style transition is returning Home while keeping the app alive.

The curve and lifecycle live in `src/animation.rs`; GPU element transforms live in `src/pane_render.rs`. Regression coverage includes the spring endpoints/settling, real-client opening/closing/reversal, input isolation, and exit cleanup.
