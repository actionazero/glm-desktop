//! Commandes Tauri : chargement des bundles UI fournis par les plugins.

use serde::Serialize;

fn load_all_plugins() -> Result<Vec<glm_plugins::LoadedPlugin>, String> {
    let data_dir = glm_core::data_dir();
    glm_plugins::load_plugins(&data_dir, glm_plugins::default_examples_dir().as_deref())
        .map_err(|error| error.to_string())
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
    Ok(PluginUiBundle { js, css })
}
