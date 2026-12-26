//! Commandes Tauri : plugins (liste, installation, désinstallation) et
//! bundles UI signés.

use serde::Serialize;
use tauri::State;

use crate::state::AppState;

fn data_dir() -> std::path::PathBuf {
    glm_core::data_dir()
}

fn load_all_plugins() -> Result<Vec<glm_plugins::LoadedPlugin>, String> {
    glm_plugins::load_plugins(&data_dir(), glm_plugins::default_examples_dir().as_deref())
        .map_err(|error| error.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginView {
    pub name: String,
    pub version: String,
    pub description: String,
    pub source: String,
    pub root: String,
    pub installed: bool,
    pub permissions: Vec<String>,
    pub skills: Vec<String>,
    pub mcp_servers: Vec<String>,
    pub ui_views: Vec<String>,
}

fn plugin_view(plugin: &glm_plugins::LoadedPlugin) -> PluginView {
    PluginView {
        name: plugin.manifest.name.clone(),
        version: plugin.manifest.version.clone(),
        description: plugin.manifest.description.clone(),
        source: plugin.source.as_str().to_string(),
        root: plugin.root.clone(),
        installed: matches!(plugin.source, glm_plugins::PluginSource::User),
        permissions: plugin.manifest.permissions.clone(),
        skills: plugin.skills.iter().map(|skill| skill.id.clone()).collect(),
        mcp_servers: plugin
            .manifest
            .mcp_servers
            .iter()
            .map(|server| server.id.clone())
            .collect(),
        ui_views: plugin.ui_views().into_iter().map(|view| view.id).collect(),
    }
}

#[tauri::command(async)]
pub fn plugin_ui_views() -> Result<Vec<glm_plugins::PluginUiViewInfo>, String> {
    let plugins = load_all_plugins()?;
    Ok(plugins
        .iter()
        .flat_map(|plugin| plugin.ui_views())
        .collect())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginUiBundle {
    pub js: String,
    pub css: Option<String>,
    /// Permissions déclarées par le manifeste du plugin (allowlist de
    /// commandes côté hôte pour le sandbox iframe).
    pub permissions: Vec<String>,
}

#[tauri::command(async)]
pub fn plugin_ui_bundle(plugin: String, view: String) -> Result<PluginUiBundle, String> {
    let plugins = load_all_plugins()?;
    let loaded = plugins
        .into_iter()
        .find(|entry| entry.manifest.name == plugin)
        .ok_or_else(|| format!("Plugin introuvable : {plugin}"))?;
    let (js, css) = loaded
        .read_ui_bundle(&view)
        .map_err(|error| error.to_string())?;
    Ok(PluginUiBundle {
        js,
        css,
        permissions: loaded.manifest.permissions.clone(),
    })
}

#[tauri::command(async)]
pub fn plugins_list() -> Result<Vec<PluginView>, String> {
    let mut plugins: Vec<PluginView> = load_all_plugins()?.iter().map(plugin_view).collect();
    plugins.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(plugins)
}

#[tauri::command(async)]
pub fn plugin_install(state: State<'_, AppState>, path: String) -> Result<PluginView, String> {
    let source = std::path::Path::new(path.trim());
    if path.trim().is_empty() {
        return Err("Chemin du plugin vide.".into());
    }
    let installed = glm_plugins::install_plugin(source, &data_dir(), &state.db)
        .map_err(|error| error.to_string())?;
    Ok(plugin_view(&installed))
}

#[tauri::command(async)]
pub fn plugin_update(state: State<'_, AppState>, path: String) -> Result<PluginView, String> {
    let source = std::path::Path::new(path.trim());
    if path.trim().is_empty() {
        return Err("Chemin du plugin vide.".into());
    }
    let updated = glm_plugins::update_plugin(source, &data_dir(), &state.db)
        .map_err(|error| error.to_string())?;
    Ok(plugin_view(&updated))
}

#[tauri::command(async)]
pub fn plugin_remove(state: State<'_, AppState>, name: String) -> Result<(), String> {
    glm_plugins::remove_plugin(&name, &data_dir(), &state.db).map_err(|error| error.to_string())
}
