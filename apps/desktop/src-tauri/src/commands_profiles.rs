//! Commandes Tauri : profils de sous-agents configurables (M13).

use serde::Serialize;
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCatalogEntry {
    pub name: String,
    pub description: String,
    pub requires_approval: bool,
}

#[tauri::command(async)]
pub fn subagent_profiles_list(
    state: State<'_, AppState>,
) -> Result<Vec<glm_memory::SubagentProfile>, String> {
    state
        .db
        .list_subagent_profiles()
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn subagent_profile_save(
    state: State<'_, AppState>,
    mut profile: glm_memory::SubagentProfileInput,
) -> Result<glm_memory::SubagentProfile, String> {
    if profile
        .provider_id
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        profile.provider_id = None;
    }
    if profile
        .model
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        profile.model = None;
    }
    let known: Vec<String> = crate::tools::cached_definitions(&state)
        .iter()
        .map(|spec| spec.definition.name.clone())
        .collect();
    let unknown = unknown_tools(&known, &profile.tools);
    if let Some(tool) = unknown.first() {
        return Err(format!("Outil inconnu : « {tool} »."));
    }
    if let Some(provider_id) = profile.provider_id.as_deref() {
        if !provider_id.trim().is_empty() {
            state
                .db
                .require_provider(provider_id)
                .map_err(|_| format!("Provider inconnu : « {provider_id} »."))?;
        }
    }
    state
        .db
        .save_subagent_profile(&profile)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn subagent_profile_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state
        .db
        .delete_subagent_profile(&id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn tools_catalog(state: State<'_, AppState>) -> Vec<ToolCatalogEntry> {
    crate::tools::cached_definitions(&state)
        .iter()
        .map(|spec| ToolCatalogEntry {
            name: spec.definition.name.clone(),
            description: spec.definition.description.clone(),
            requires_approval: spec.requires_approval,
        })
        .collect()
}

/// Outils demandés qui ne figurent pas dans le registre (validation CRUD).
fn unknown_tools(known: &[String], requested: &[String]) -> Vec<String> {
    requested
        .iter()
        .filter(|tool| !known.iter().any(|name| name == *tool))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_tools_outside_the_registry() {
        let known = vec!["read_file".to_string(), "write_file".to_string()];
        assert!(unknown_tools(&known, &["read_file".into()]).is_empty());
        assert_eq!(
            unknown_tools(&known, &["read_file".into(), "rm_rf".into()]),
            vec!["rm_rf".to_string()]
        );
    }
}
