use super::*;
use crate::{layout::Layout, ui::Panel};

fn settle() {
    for _ in 0..90 {
        std::thread::sleep(std::time::Duration::from_millis(17));
        slint::platform::update_timers_and_animations();
    }
}

#[test]
fn stacked_switcher_scrolls_selects_dismisses_and_closes_outside() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/blank");
    let mut theme =
        ThemeRuntime::create(package::compile(&path), platform::install().unwrap()).unwrap();
    let layout = theme.layout(Layout::new(960, 480)).unwrap();
    theme.sync(&Panel::default(), layout, None, false).unwrap();
    let ids: Vec<_> = (0..12).map(|_| caros_sdk::AppId::new()).collect();
    let apps = ids
        .iter()
        .map(|id| {
            Value::Struct(
                [
                    ("id".into(), Value::String(id.to_string().into())),
                    ("name".into(), Value::String("Test".into())),
                    ("state".into(), Value::String("Running".into())),
                    ("preview".into(), Value::Bool(true)),
                ]
                .into_iter()
                .collect(),
            )
        })
        .collect();
    theme.set_switcher(true, apps);
    settle();
    theme.render(960, 480);
    let initial = theme.switcher_previews();
    assert_eq!(initial.len(), 12);
    let latest = initial.last().unwrap();
    assert_eq!(latest.rect.width, latest.rect.height);
    assert_eq!(latest.exposed_width, latest.rect.width);
    assert!(initial[10].rect.width < latest.rect.width);
    assert!(initial[9].rect.width < initial[10].rect.width);
    assert!(initial[8].rect.width < initial[9].rect.width);
    assert!(initial[9].rect.y > initial[10].rect.y);
    let center = |index: usize| initial[index].rect.x + initial[index].rect.width / 2;
    assert!(center(10) - center(9) < (center(11) - center(10)) * 2 / 3);
    // The farther card remains selectable in its narrower exposed strip.
    let rear = &initial[9];
    assert_eq!(
        theme.switcher_pointer_index(
            (rear.rect.x + rear.exposed_width / 2) as f64,
            (rear.rect.y + rear.rect.height / 2) as f64,
        ),
        9
    );
    assert!(initial[10].rect.y > latest.rect.y);
    assert!(initial[10].rect.y + initial[10].rect.height < latest.rect.y + latest.rect.height);
    assert!(initial[10].exposed_width < initial[10].rect.width);
    assert_eq!(latest.rect.x + latest.rect.width / 2, 480);
    // The whole app card is transparent chrome, leaving room for the preview.
    let center_x = (latest.rect.x + latest.rect.width / 2) as usize;
    assert_eq!(
        theme.pixels[(latest.rect.y + 20) as usize * 960 + center_x].alpha,
        0
    );
    let x = (latest.rect.x + latest.rect.width / 2) as f64;
    let y = (latest.rect.y + 60) as f64;
    theme.pointer(x, y, "down");
    theme.pointer(x, y, "up");
    let actions = theme.actions();
    assert_eq!(actions[0].name, "activate");
    assert_eq!(actions[0].app, ids[11].to_string());
    theme.pointer(x, y, "down");
    theme.pointer(x, y - 30., "move");
    theme.pointer(x, y - 30., "up");
    assert!(theme.actions().is_empty());
    // Pull toward the right to reveal older cards on the left.
    theme.pointer(x, y, "down");
    theme.pointer(x + 74., y, "move");
    let between = theme.switcher_previews();
    assert!(between[11].rect.width < latest.rect.width);
    assert!(between[11].rect.width > initial[10].rect.width);
    assert!(between[10].rect.width > initial[10].rect.width);
    theme.pointer(x + 180., y, "move");
    let release_x = theme.switcher_previews()[10].rect.x;
    theme.pointer(x + 180., y, "up");
    // Releasing starts a spring; it must not teleport to the snap position.
    assert_eq!(theme.switcher_previews()[10].rect.x, release_x);
    assert!(theme.actions().is_empty());
    settle();
    let scrolled = theme.switcher_previews();
    assert!(scrolled[0].rect.x > initial[0].rect.x);
    let centered = &scrolled[10];
    assert!((centered.rect.x + centered.rect.width / 2 - 480).abs() <= 1);
    assert_eq!(centered.exposed_width, centered.rect.width);
    let older = &scrolled[9];
    let x = (older.rect.x + older.exposed_offset + older.exposed_width / 2) as f64;
    theme.pointer(x, y, "down");
    theme.pointer(x, y - 100., "move");
    theme.pointer(x, y - 100., "up");
    std::thread::sleep(std::time::Duration::from_millis(210));
    slint::platform::update_timers_and_animations();
    let actions = theme.actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].name, "close");
    assert_eq!(actions[0].app, ids[9].to_string());
    theme.pointer(940., 20., "down");
    theme.pointer(940., 20., "up");
    let actions = theme.actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].name, "home");
}
