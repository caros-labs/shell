//! Independent fixture app for exercising Shell hosting, input and resizing.
use slint::ComponentHandle;
slint::slint! {
    import { Button, VerticalBox } from "std-widgets.slint";
    export component TestApp inherits Window {
        title: "CarOS test application";
        no-frame: true;
        preferred-width: 900px;
        preferred-height: 480px;
        background: #f6f6f8;
        in property <string> app-name;
        property <int> count: 0;
        VerticalBox {
            padding: 32px;
            Text { text: root.app-name; font-size: 28px; color: #202026; }
            Text { text: "Independent application process"; color: #606068; }
            Button { text: "Clicks: " + root.count; clicked => { root.count += 1; } }
            Text { text: "Home hides this window. Selecting it again preserves the counter."; color: #606068; }
        }
    }
}
fn timing(stage: &str) {
    if std::env::var_os("CAROS_PROFILE").is_some() {
        eprintln!(
            "PROFILE_APP {} {} {stage}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_micros(),
            std::process::id()
        );
    }
}
fn main() -> Result<(), slint::PlatformError> {
    timing("main");
    let id = std::env::var("CAROS_APP_ID")
        .unwrap_or_else(|_| "bb0c8c97-8616-4235-a837-f48dbe391948".into());
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()?;
    timing("backend_ready");
    slint::set_xdg_app_id(id)?;
    let app = TestApp::new()?;
    timing("component_ready");
    app.set_app_name(
        std::env::var("CAROS_APP_NAME")
            .unwrap_or_else(|_| "Test application".into())
            .into(),
    );
    timing("run");
    app.run()
}
