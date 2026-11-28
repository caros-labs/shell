# Running-app switcher

In the Blank theme, pull up at least 24 pixels from the gesture bar and hold above that threshold for 300 ms to open the overview. A quick upward swipe/release of at least 18 pixels goes Home, even when released outside the handle’s horizontal hit area; tapping the bar also goes Home. Holding the swipe does not also fire Home on release.

- Cards form a centered square carousel, ordered oldest to most recently used from left to right. The most recent app starts centered and fully exposed. Neighboring cards tuck behind it. Drag horizontally or use the mouse wheel/trackpad to browse; the selected card settles into the center with a damped spring. Card scale changes continuously with distance from the center, to 80% for the immediate neighbors, about 67% two positions away, and progressively smaller farther back. Entry uses a short spring lift.
- Tap a visible card or exposed card strip to activate its existing window, retaining application state and moving it to the most-recent end.
- Drag a card upward at least 60 pixels and release to dismiss it. After its 180 ms departure animation, Shell sends Core's stop command for that app. This actually stops its process; it is not merely hidden.
- Short vertical drags return the card to position. Horizontal drags never close apps.
- Tap outside the cards or use the gesture bar to return Home. There are no extra header, instruction, or Done controls. An empty overview says “No open apps”.

The model includes all active Core apps independently of the sidebar's visible-row count. Cards use existing Wayland surfaces scaled proportionally to fill each preview, then cropped to the card frame by the GPU without resizing clients; apps without a ready window show a placeholder. The switcher captures pointer input and clears app keyboard focus. Home and the overview do not stop apps unless a card is dismissed.

Soft ambient and contact shadows are generated once and cached as a compositor texture; the software theme renderer does not implement box shadows. Cards and their shadows are composed front to back by distance from the center.

The wallpaper/dim layer is captured once on entry. Only visible card geometry is composed; existing app buffers remain the preview source. Resizing or reloading the theme dismisses the overview. Errors from Core are displayed and restore a dismissed card when stopping fails.

Tests cover hold versus quick swipe, cancellation, scrolling, tapping, dismissal thresholds, and real Core-backed dismissal of one app while another stays running.

The gesture handle starts hidden as soon as an app opens. After being revealed, it fades out again after 1.6 seconds of idle time. Its bottom-center 24-pixel edge target remains active. Pressing reveals it; an upward swipe continues directly to Home or hold-for-overview. A tap while hidden only reveals the handle. Home and the overview keep it visible. The overlay never changes application geometry or requests client resizing.
