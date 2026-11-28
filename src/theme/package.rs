use slint_interpreter::{Compiler, ComponentDefinition};
use std::path::{Path, PathBuf};
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    pub entry: PathBuf,
}
pub fn compile(directory: &Path) -> Result<ComponentDefinition, String> {
    let manifest: Manifest = serde_json::from_slice(
        &std::fs::read(directory.join("theme.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if manifest.api_version != 2 {
        return Err(format!("Unsupported theme API {}", manifest.api_version));
    }
    if manifest.id.is_empty() || manifest.name.is_empty() || manifest.version.is_empty() {
        return Err("Theme identity is incomplete".into());
    }
    let root = directory.canonicalize().map_err(|e| e.to_string())?;
    let entry = root
        .join(&manifest.entry)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !entry.starts_with(&root) {
        return Err("Theme entry must be inside its package".into());
    }
    let result = pollster::block_on(Compiler::default().build_from_path(entry));
    result.component("ShellTheme").ok_or_else(|| {
        format!(
            "Theme compilation failed: {:?}",
            result.diagnostics().collect::<Vec<_>>()
        )
    })
}
pub fn bundled() -> Result<ComponentDefinition, String> {
    let result = pollster::block_on(Compiler::default().build_from_source(
        include_str!("../../themes/basic/ui/shell.slint").into(),
        "basic.slint".into(),
    ));
    result.component("ShellTheme").ok_or_else(|| {
        format!(
            "Bundled theme compilation failed: {:?}",
            result.diagnostics().collect::<Vec<_>>()
        )
    })
}
