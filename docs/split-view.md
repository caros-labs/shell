# Gesture split view

With an app visible, drag the bottom gesture bar horizontally at least 48 pixels and release. Left pins the focused app to the left; right pins it to the right. A new split leaves the other half empty with an app picker. Picking an app launches or resumes it in that half. Sideways gestures on Home or in the switcher do nothing.

With two panes already present, the same gesture moves the focused app to the requested side, swapping panes when necessary. Tap an app to focus it. The regular upward Home and hold-for-switcher gestures remain available.

Drag the middle divider to preview a new ratio. The compositor scales existing buffers with a dim overlay while dragging; it does not send intermediate client size configures. On release the final ratio is committed and both apps are configured at their final sizes. The existing buffers remain scaled until the new content arrives. Touch cancellation, navigation, theme reload and output resize discard the preview.

The divider has a 36-pixel hit area, excluding the bottom 24 pixels so it cannot steal the Home bar gesture. Ratios are limited to 25–75%, with a minimum 240-pixel width per pane. Split view requires at least 488 pixels of content width.

Tests exercise sideways gestures with and without an open app, real client placement, unchanged client geometry during dragging, final resize, and cancellation.
