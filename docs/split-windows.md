# Split windows

Each occupied pane has a three-dot menu in its header. Move left/right creates a split with another open app, or an empty pane with a Choose an app button. In an existing split these actions swap sides. Sidebar selection replaces the focused pane, or focuses an app already visible.

Smaller/Larger changes the selected pane between 40%, 50%, and 60%. Expand temporarily shows one app; Restore split returns to the saved pair. Home preserves the arrangement. Below 968 pixels of content width only the focused pane is displayed; widening restores the split.

Shell owns placement, focus, clipping and input routing. Theme API v2 renders headers and actions, with a damped spring for the menu. App resize configurations use immediate preset sizes; live resize animation and drag dividers are not implemented. Core and SDK are unchanged.

Run `python3 apps/microphone-tests/scripts/shell_demo.py --split` from the CarOS root for two audio test apps. The opt-in CAROS_START_SPLIT=1 environment flag splits the first two windows. CarPlay resizing has not been verified.
