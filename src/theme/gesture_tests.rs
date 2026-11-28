use super::*;
use crate::{layout::Layout, ui::Panel};

#[test]
fn gesture_handle_supports_quick_home_hold_switcher_and_cancellation() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/blank");
    let mut theme =
        ThemeRuntime::create(package::compile(&path), platform::install().unwrap()).unwrap();
    let layout = theme.layout(Layout::new(1920, 480)).unwrap();
    theme.sync(&Panel::default(), layout, None, true).unwrap();
    theme.render(1920, 480);
    for (end_x, end_y, expected) in [
        (960., 460., false),
        (960., 436., true),
        (960., 442., true),
        (1170., 200., true),
        (750., 200., true),
        (960., 350., true),
        (960., 445., false),
        (960., 479., false),
    ] {
        theme.pointer(960., 460., "down");
        theme.pointer(end_x, end_y, "move");
        assert!(theme.actions().is_empty());
        theme.pointer(end_x, end_y, "up");
        let actions = theme.actions();
        assert_eq!(
            actions.len(),
            usize::from(expected),
            "release at ({end_x}, {end_y})"
        );
        assert!(actions.iter().all(|a| a.name == "home"));
    }
    theme.pointer(960., 460., "down");
    theme.pointer(960., 420., "up");
    let actions = theme.actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].name, "home");
    theme.pointer(960., 460., "down");
    theme.pointer(960., 430., "move");
    std::thread::sleep(std::time::Duration::from_millis(340));
    slint::platform::update_timers_and_animations();
    let actions = theme.actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].name, "switcher");
    theme.pointer(960., 430., "up");
    assert!(theme.actions().is_empty());
    theme.pointer(960., 460., "down");
    theme.pointer(960., 410., "move");
    theme.cancel_pointer();
    std::thread::sleep(std::time::Duration::from_millis(340));
    slint::platform::update_timers_and_animations();
    assert!(theme.actions().is_empty());
}

#[test]
fn sideways_gestures_only_split_visible_apps() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/blank");
    let mut theme =
        ThemeRuntime::create(package::compile(&path), platform::install().unwrap()).unwrap();
    let layout = theme.layout(Layout::new(1920, 480)).unwrap();
    for visible in [false, true] {
        theme
            .sync(&Panel::default(), layout, None, visible)
            .unwrap();
        theme.render(1920, 480);
        for (x, expected) in [(870., "split-left"), (1050., "split-right")] {
            theme.pointer(960., 460., "down");
            theme.pointer(x, 460., "move");
            theme.pointer(x, 460., "up");
            let actions = theme.actions();
            if visible {
                assert_eq!(actions.len(), 1);
                assert_eq!(actions[0].name, expected);
            } else {
                assert!(actions.is_empty());
            }
        }
    }
}

#[test]
fn hidden_handle_reveals_without_changing_app_geometry() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/blank");
    let mut theme =
        ThemeRuntime::create(package::compile(&path), platform::install().unwrap()).unwrap();
    let layout = theme.layout(Layout::new(1920, 480)).unwrap();
    theme.sync(&Panel::default(), layout, None, true).unwrap();
    theme.render(1920, 480);
    assert_eq!(
        theme.pixels[468 * 1920 + 960].alpha,
        0,
        "hidden on the first app frame"
    );
    assert!(!theme.overlay_contains(960., 440.));
    assert!(theme.overlay_contains(960., 470.));
    std::thread::sleep(std::time::Duration::from_millis(1650));
    slint::platform::update_timers_and_animations();
    std::thread::sleep(std::time::Duration::from_millis(220));
    theme.render(1920, 480);
    assert_eq!(theme.pixels[468 * 1920 + 960].alpha, 0);
    assert_eq!(theme.layout(layout).unwrap().content, layout.content);
    // A hidden handle's first tap only reveals it, avoiding accidental Home.
    theme.pointer(960., 470., "down");
    theme.pointer(960., 470., "up");
    assert!(theme.actions().is_empty());
    assert!(matches!(
        theme.instance.get_property("gesture-revealed"),
        Ok(Value::Bool(true))
    ));
    // A continuous edge swipe still goes Home with no second gesture required.
    theme.set("app-visible", Value::Bool(false)).unwrap();
    theme.set("app-visible", Value::Bool(true)).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1650));
    slint::platform::update_timers_and_animations();
    theme.pointer(960., 470., "down");
    theme.pointer(960., 410., "move");
    theme.pointer(960., 410., "up");
    assert_eq!(theme.actions()[0].name, "home");
    assert_eq!(theme.layout(layout).unwrap().content, layout.content);
}
