//! Shell preferences are data; a separate Settings app can edit this file later.
use caros_shell::layout::TaskbarSide;
#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub taskbar_side: TaskbarSide,
    /// Trusted mapping for external providers whose app IDs are not CarOS UUIDs.
    pub window_app_ids: std::collections::BTreeMap<String, caros_sdk::AppId>,
    pub theme_path: Option<std::path::PathBuf>,
}
impl Settings {
    pub fn load() -> Self {
        let path = std::env::var_os("CAROS_SHELL_CONFIG")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                let base = std::env::var_os("XDG_CONFIG_HOME")
                    .map(std::path::PathBuf::from)
                    .or_else(|| {
                        std::env::var_os("HOME")
                            .map(|h| std::path::PathBuf::from(h).join(".config"))
                    })?;
                Some(base.join("caros/shell.json"))
            });
        let Some(path) = path else {
            return Self::default();
        };
        match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<Self>(&bytes)
                .map(|mut settings| {
                    if let Some(theme) = &mut settings.theme_path
                        && theme.is_relative()
                    {
                        *theme = path
                            .parent()
                            .unwrap_or_else(|| std::path::Path::new("."))
                            .join(&*theme);
                    }
                    settings
                })
                .unwrap_or_else(|error| {
                    tracing::warn!(%error,"Invalid Shell preferences; using defaults");
                    Self::default()
                }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                tracing::warn!(%error,"Cannot read Shell preferences; using defaults");
                Self::default()
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_both_sides_and_rejects_typos() {
        for side in ["left", "right"] {
            assert!(
                serde_json::from_str::<Settings>(&format!(r#"{{"taskbar_side":"{side}"}}"#))
                    .is_ok()
            );
        }
        assert!(serde_json::from_str::<Settings>(r#"{"taskbar_side":"middle"}"#).is_err());
    }
}
