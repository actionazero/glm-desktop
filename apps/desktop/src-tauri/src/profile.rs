//! Profil portable `.glmprofile` : réglages non sensibles, bots personnalisés,
//! prompts et rôles de sous-agents (sans secrets ni conversations).

use std::collections::BTreeMap;

use glm_memory::{BotInput, Db, PromptInput, SubagentTemplateInput};
use serde::{Deserialize, Serialize};

pub const PROFILE_FORMAT: &str = "glm-desktop-profile";
pub const PROFILE_VERSION: u32 = 1;

const SETTING_PREFIXES: &[&str] = &[
    "general.",
    "appearance.",
    "agent.",
    "chat.",
    "documents.",
    "images.",
    "voice.",
    "memory.",
    "integrations.",
    "fleet.",
    "missions.",
    "ollama.",
    "providers.budget",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileBundle {
    pub format: String,
    pub version: u32,
    pub app_version: String,
    pub exported_at: i64,
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
    #[serde(default)]
    pub bots: Vec<BotInput>,
    #[serde(default)]
    pub prompts: Vec<PromptInput>,
    #[serde(default)]
    pub subagent_templates: Vec<SubagentTemplateInput>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileImportResult {
    pub settings: usize,
    pub bots: usize,
    pub prompts: usize,
    pub subagent_templates: usize,
}

fn exportable_setting(key: &str) -> bool {
    let lowered = key.to_lowercase();
    if lowered.contains("token") || lowered.contains("secret") || lowered.contains("password") {
        return false;
    }
    SETTING_PREFIXES
        .iter()
        .any(|prefix| key.starts_with(prefix))
}

pub fn build_profile(db: &Db) -> Result<ProfileBundle, String> {
    let settings = db
        .all_settings()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|(key, _)| exportable_setting(key))
        .collect();
    let bots = db
        .list_bots()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|bot| !bot.is_preset)
        .map(|bot| BotInput {
            id: Some(bot.id),
            name: bot.name,
            persona: bot.persona,
            avatar_seed: Some(bot.avatar_seed),
            model: bot.model,
            provider_id: bot.provider_id,
            tools: bot.tools,
            skills: bot.skills,
            memory_enabled: bot.memory_enabled,
            temperature: bot.temperature,
            max_tokens: bot.max_tokens,
            top_p: bot.top_p,
            voice_id: bot.voice_id,
        })
        .collect();
    let prompts = db
        .list_prompts()
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|prompt| PromptInput {
            id: Some(prompt.id),
            title: prompt.title,
            content: prompt.content,
            tags: prompt.tags,
            category: prompt.category,
            favorite: prompt.favorite,
        })
        .collect();
    let subagent_templates = db
        .list_subagent_templates()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|template| !template.is_preset)
        .map(|template| SubagentTemplateInput {
            id: Some(template.id),
            name: template.name,
            description: template.description,
            system_prompt: template.system_prompt,
            tools: template.tools,
            max_iterations: template.max_iterations,
            default_model: template.default_model,
            icon: template.icon,
            sort_order: template.sort_order,
        })
        .collect();
    Ok(ProfileBundle {
        format: PROFILE_FORMAT.to_string(),
        version: PROFILE_VERSION,
        app_version: glm_core::APP_VERSION.to_string(),
        exported_at: glm_memory::now_ms(),
        settings,
        bots,
        prompts,
        subagent_templates,
    })
}

pub fn parse_profile(raw: &str) -> Result<ProfileBundle, String> {
    let profile: ProfileBundle =
        serde_json::from_str(raw).map_err(|error| format!("Profil JSON invalide : {error}"))?;
    if profile.format != PROFILE_FORMAT {
        return Err(format!("Format de profil inconnu : {}", profile.format));
    }
    if profile.version > PROFILE_VERSION {
        return Err(format!(
            "Profil créé par une version plus récente (v{}).",
            profile.version
        ));
    }
    Ok(profile)
}

pub fn apply_profile(db: &Db, profile: &ProfileBundle) -> Result<ProfileImportResult, String> {
    let mut settings = 0usize;
    for (key, value) in &profile.settings {
        if !exportable_setting(key) {
            continue;
        }
        db.set_setting(key, value)
            .map_err(|error| error.to_string())?;
        settings += 1;
    }
    let mut bots = 0usize;
    for bot in &profile.bots {
        db.save_bot(bot).map_err(|error| error.to_string())?;
        bots += 1;
    }
    let mut prompts = 0usize;
    for prompt in &profile.prompts {
        db.save_prompt(prompt).map_err(|error| error.to_string())?;
        prompts += 1;
    }
    let mut subagent_templates = 0usize;
    for template in &profile.subagent_templates {
        db.save_subagent_template(template)
            .map_err(|error| error.to_string())?;
        subagent_templates += 1;
    }
    Ok(ProfileImportResult {
        settings,
        bots,
        prompts,
        subagent_templates,
    })
}

#[tauri::command(async)]
pub fn profile_export(
    state: tauri::State<'_, crate::state::AppState>,
    path: String,
) -> Result<String, String> {
    let target = std::path::Path::new(path.trim());
    if target.as_os_str().is_empty() {
        return Err("Chemin d'export vide.".into());
    }
    let profile = build_profile(&state.db)?;
    let json = serde_json::to_string_pretty(&profile).map_err(|error| error.to_string())?;
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
    }
    std::fs::write(target, json).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn profile_import(
    state: tauri::State<'_, crate::state::AppState>,
    path: String,
) -> Result<ProfileImportResult, String> {
    let raw = std::fs::read_to_string(path.trim())
        .map_err(|error| format!("Profil illisible : {error}"))?;
    let profile = parse_profile(&raw)?;
    apply_profile(&state.db, &profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_roundtrip_exports_non_sensitive_data() {
        let dir = tempfile::tempdir().expect("dir");
        let source = Db::open(dir.path().join("source.db")).expect("source");
        let target = Db::open(dir.path().join("target.db")).expect("target");
        source
            .set_setting("general.enterToSend", "false")
            .expect("setting");
        source
            .set_setting("providers.apiToken", "ne-doit-pas-sortir")
            .expect("secret setting");
        source
            .set_setting("backup.syncDirectory", "/secret/path")
            .expect("excluded setting");
        let prompt = source
            .save_prompt(&PromptInput {
                id: None,
                title: "Profil prompt".into(),
                content: "Contenu".into(),
                tags: vec!["test".into()],
                category: "general".into(),
                favorite: true,
            })
            .expect("prompt");
        source
            .save_subagent_template(&SubagentTemplateInput {
                id: None,
                name: "Rôle perso".into(),
                description: "Test".into(),
                system_prompt: "Tu es un test.".into(),
                tools: vec![],
                max_iterations: 3,
                default_model: None,
                icon: "bot".into(),
                sort_order: 99,
            })
            .expect("template");
        let profile = build_profile(&source).expect("profile");
        assert!(!profile.settings.contains_key("providers.apiToken"));
        assert!(!profile.settings.contains_key("backup.syncDirectory"));
        assert_eq!(profile.prompts.len(), 1);
        assert_eq!(profile.subagent_templates.len(), 1);
        let json = serde_json::to_string_pretty(&profile).expect("json");
        let parsed = parse_profile(&json).expect("parse");
        let result = apply_profile(&target, &parsed).expect("apply");
        assert_eq!(result.prompts, 1);
        assert_eq!(
            target
                .get_setting("general.enterToSend")
                .expect("setting")
                .as_deref(),
            Some("false")
        );
        let prompts = target.list_prompts().expect("prompts");
        assert_eq!(prompts[0].id, prompt.id);
        assert!(parse_profile("{}").is_err());
    }
}
