//! Profil portable `.glmprofile` : réglages non sensibles, bots personnalisés,
//! prompts, rôles de sous-agents, compétences personnalisées, modèles de
//! missions et automatisations (sans secrets ni conversations).

use std::collections::BTreeMap;

use glm_memory::{AutomationInput, BotInput, Db, PromptInput, SubagentTemplateInput};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROFILE_FORMAT: &str = "glm-desktop-profile";
pub const PROFILE_VERSION: u32 = 2;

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

fn default_category() -> String {
    "other".to_string()
}

fn default_version() -> String {
    "1.0".to_string()
}

fn default_action_kind() -> String {
    "prompt".to_string()
}

/// Compétence personnalisée embarquée dans le profil.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSkill {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub content: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub requires: Vec<String>,
}

/// Modèle de plan de mission embarqué dans le profil.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMissionTemplate {
    pub name: String,
    pub goal: String,
    #[serde(default)]
    pub acceptance: String,
    #[serde(default)]
    pub requires_verification: bool,
    pub plan_json: String,
    #[serde(default)]
    pub critique_json: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Automatisation portable (sans curseur, historique ni secret).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileAutomation {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub profile_id: Option<String>,
    pub trigger_kind: String,
    #[serde(default)]
    pub trigger_config: Value,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_action_kind")]
    pub action_kind: String,
    #[serde(default)]
    pub action_config: Value,
}

fn default_enabled() -> bool {
    true
}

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
    #[serde(default)]
    pub skills: Vec<ProfileSkill>,
    #[serde(default)]
    pub mission_templates: Vec<ProfileMissionTemplate>,
    #[serde(default)]
    pub automations: Vec<ProfileAutomation>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileImportResult {
    pub settings: usize,
    pub bots: usize,
    pub prompts: usize,
    pub subagent_templates: usize,
    pub skills: usize,
    pub mission_templates: usize,
    pub automations: usize,
}

/// Aperçu détaillé avant import d'un profil.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfilePreview {
    pub file: String,
    pub version: u32,
    pub app_version: String,
    pub exported_at: i64,
    pub settings: usize,
    pub bots: usize,
    pub prompts: usize,
    pub subagent_templates: usize,
    pub skills: usize,
    pub mission_templates: usize,
    pub automations: usize,
}

/// Mode d'import : fusion additive ou remplacement des collections exportées.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileImportMode {
    Merge,
    Replace,
}

impl ProfileImportMode {
    pub fn parse(value: Option<&str>) -> Result<Self, String> {
        match value
            .unwrap_or("merge")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "" | "merge" | "fusion" => Ok(Self::Merge),
            "replace" | "remplacement" | "overwrite" => Ok(Self::Replace),
            other => Err(format!(
                "Mode d'import de profil inconnu : « {other} » (merge ou replace)."
            )),
        }
    }
}

fn exportable_setting(key: &str) -> bool {
    let lowered = key.to_lowercase();
    if lowered.contains("token")
        || lowered.contains("secret")
        || lowered.contains("password")
        || lowered.contains("apikey")
        || lowered.contains("api_key")
        || lowered.contains("credential")
    {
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
    let skills = crate::skills::list_skills()?
        .into_iter()
        .filter(|skill| !skill.builtin && skill.plugin.is_none())
        .map(|skill| ProfileSkill {
            id: skill.id,
            name: skill.name,
            description: skill.description,
            content: skill.content,
            keywords: skill.keywords,
            category: skill.category,
            version: skill.version,
            requires: skill.requires,
        })
        .collect();
    let mission_templates = db
        .list_mission_templates()
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|template| ProfileMissionTemplate {
            name: template.name,
            goal: template.goal,
            acceptance: template.acceptance,
            requires_verification: template.requires_verification,
            plan_json: template.plan_json,
            critique_json: template.critique_json,
            tags: template.tags,
        })
        .collect();
    let automations = db
        .list_automations()
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|automation| ProfileAutomation {
            id: Some(automation.id),
            name: automation.name,
            description: automation.description,
            prompt: automation.prompt,
            profile_id: automation.profile_id,
            trigger_kind: automation.trigger_kind,
            trigger_config: sanitize_json(&automation.trigger_config),
            enabled: automation.enabled,
            action_kind: automation.action_kind,
            action_config: sanitize_json(&automation.action_config),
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
        skills,
        mission_templates,
        automations,
    })
}

fn sanitize_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut output = serde_json::Map::new();
            for (key, entry) in map {
                let lowered = key.to_lowercase();
                if lowered.contains("secret")
                    || lowered.contains("password")
                    || lowered.contains("token")
                    || lowered.contains("apikey")
                    || lowered.contains("api_key")
                    || lowered.contains("credential")
                {
                    continue;
                }
                output.insert(key.clone(), sanitize_json(entry));
            }
            Value::Object(output)
        }
        Value::Array(items) => Value::Array(items.iter().map(sanitize_json).collect()),
        other => other.clone(),
    }
}

pub fn preview_profile(path: &str, raw: &str) -> Result<ProfilePreview, String> {
    let profile = parse_profile(raw)?;
    Ok(ProfilePreview {
        file: path.to_string(),
        version: profile.version,
        app_version: profile.app_version.clone(),
        exported_at: profile.exported_at,
        settings: profile
            .settings
            .keys()
            .filter(|key| exportable_setting(key))
            .count(),
        bots: profile.bots.len(),
        prompts: profile.prompts.len(),
        subagent_templates: profile.subagent_templates.len(),
        skills: profile.skills.len(),
        mission_templates: profile.mission_templates.len(),
        automations: profile.automations.len(),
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

#[cfg(test)]
pub fn apply_profile(db: &Db, profile: &ProfileBundle) -> Result<ProfileImportResult, String> {
    apply_profile_mode(db, profile, ProfileImportMode::Merge)
}

fn import_skill(_db: &Db, skill: &ProfileSkill, overwrite: bool) -> Result<bool, String> {
    let name = skill.name.trim();
    let content = skill.content.trim();
    if name.is_empty() || content.is_empty() {
        return Err("Compétence de profil invalide : nom ou contenu vide.".into());
    }
    if overwrite {
        if let Some(existing) = crate::skills::list_skills()?
            .into_iter()
            .find(|entry| entry.id == skill.id && !entry.builtin && entry.plugin.is_none())
        {
            crate::skills::update_skill(
                &existing.id,
                name,
                &skill.description,
                content,
                &skill.keywords.join(", "),
                &skill.category,
                &skill.requires.join(", "),
            )?;
            return Ok(true);
        }
    } else if let Some(existing) = crate::skills::list_skills()?
        .into_iter()
        .find(|entry| entry.id == skill.id && !entry.builtin && entry.plugin.is_none())
    {
        // En fusion, une compétence du même identifiant est mise à jour.
        crate::skills::update_skill(
            &existing.id,
            name,
            &skill.description,
            content,
            &skill.keywords.join(", "),
            &skill.category,
            &skill.requires.join(", "),
        )?;
        return Ok(true);
    }
    let draft = crate::skills::SkillDraft {
        source_url: "profil:glmprofile".into(),
        id: skill.id.clone(),
        name: name.to_string(),
        description: skill.description.clone(),
        content: content.to_string(),
        keywords: skill.keywords.clone(),
        category: skill.category.clone(),
        version: skill.version.clone(),
        requires: skill.requires.clone(),
        manifest: true,
    };
    crate::skills::import_skill_draft(&draft)?;
    Ok(true)
}

fn import_automation(db: &Db, automation: &ProfileAutomation) -> Result<bool, String> {
    let profile_id = match automation.profile_id.as_deref() {
        Some(id) if !id.trim().is_empty() => db
            .get_subagent_profile(id)
            .map_err(|error| error.to_string())?
            .map(|_| id.to_string()),
        _ => None,
    };
    db.save_automation(&AutomationInput {
        id: automation.id.clone(),
        name: automation.name.clone(),
        description: automation.description.clone(),
        prompt: automation.prompt.clone(),
        profile_id,
        trigger_kind: automation.trigger_kind.clone(),
        trigger_config: sanitize_json(&automation.trigger_config),
        enabled: automation.enabled,
        next_run_at: None,
        action_kind: automation.action_kind.clone(),
        action_config: sanitize_json(&automation.action_config),
    })
    .map(|_| true)
    .map_err(|error| format!("Automatisation « {} » : {error}", automation.name))
}

pub fn apply_profile_mode(
    db: &Db,
    profile: &ProfileBundle,
    mode: ProfileImportMode,
) -> Result<ProfileImportResult, String> {
    if mode == ProfileImportMode::Replace {
        for bot in db.list_bots().map_err(|error| error.to_string())? {
            if !bot.is_preset {
                db.delete_bot(&bot.id).map_err(|error| error.to_string())?;
            }
        }
        for prompt in db.list_prompts().map_err(|error| error.to_string())? {
            db.delete_prompt(&prompt.id)
                .map_err(|error| error.to_string())?;
        }
        for template in db
            .list_subagent_templates()
            .map_err(|error| error.to_string())?
        {
            if !template.is_preset {
                db.delete_subagent_template(&template.id)
                    .map_err(|error| error.to_string())?;
            }
        }
        for skill in crate::skills::list_skills()? {
            if !skill.builtin && skill.plugin.is_none() {
                crate::skills::delete_skill(&skill.id)?;
            }
        }
        for template in db
            .list_mission_templates()
            .map_err(|error| error.to_string())?
        {
            db.delete_mission_template(&template.id)
                .map_err(|error| error.to_string())?;
        }
        for automation in db.list_automations().map_err(|error| error.to_string())? {
            db.delete_automation(&automation.id)
                .map_err(|error| error.to_string())?;
        }
    }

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
    let mut skills = 0usize;
    for skill in &profile.skills {
        if import_skill(db, skill, mode == ProfileImportMode::Replace)? {
            skills += 1;
        }
    }
    let existing_templates = db
        .list_mission_templates()
        .map_err(|error| error.to_string())?;
    let mut mission_templates = 0usize;
    for template in &profile.mission_templates {
        if mode == ProfileImportMode::Merge
            && existing_templates.iter().any(|existing| {
                existing
                    .name
                    .trim()
                    .eq_ignore_ascii_case(template.name.trim())
            })
        {
            continue;
        }
        db.save_mission_template(
            &template.name,
            &template.goal,
            &template.acceptance,
            template.requires_verification,
            &template.plan_json,
            template.critique_json.as_deref(),
            &template.tags,
        )
        .map_err(|error| error.to_string())?;
        mission_templates += 1;
    }
    let mut automations = 0usize;
    for automation in &profile.automations {
        if import_automation(db, automation)? {
            automations += 1;
        }
    }
    Ok(ProfileImportResult {
        settings,
        bots,
        prompts,
        subagent_templates,
        skills,
        mission_templates,
        automations,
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
pub fn profile_preview(
    state: tauri::State<'_, crate::state::AppState>,
    path: String,
) -> Result<ProfilePreview, String> {
    let _ = &state;
    let raw = std::fs::read_to_string(path.trim())
        .map_err(|error| format!("Profil illisible : {error}"))?;
    preview_profile(path.trim(), &raw)
}

#[tauri::command(async)]
pub fn profile_import(
    state: tauri::State<'_, crate::state::AppState>,
    path: String,
    mode: Option<String>,
) -> Result<ProfileImportResult, String> {
    let mode = ProfileImportMode::parse(mode.as_deref())?;
    let raw = std::fs::read_to_string(path.trim())
        .map_err(|error| format!("Profil illisible : {error}"))?;
    let profile = parse_profile(&raw)?;
    apply_profile_mode(&state.db, &profile, mode)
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
    #[test]
    fn profile_v2_exports_extended_data_and_replace_preserves_local_secrets() {
        let dir = tempfile::tempdir().expect("dir");
        let source = Db::open(dir.path().join("source.db")).expect("source");
        let target = Db::open(dir.path().join("target.db")).expect("target");
        source
            .set_setting("general.enterToSend", "false")
            .expect("setting");
        source
            .save_mission_template(
                "Mission export",
                "But",
                "OK",
                true,
                "{\"tasks\":[]}",
                None,
                &["tag".into()],
            )
            .expect("mission");
        source
            .save_automation(&AutomationInput {
                id: None,
                name: "Veille".into(),
                description: "Desc".into(),
                prompt: "Résume".into(),
                profile_id: None,
                trigger_kind: "cron".into(),
                trigger_config: serde_json::json!({ "expression": "*/30 * * * *" }),
                enabled: true,
                next_run_at: None,
                action_kind: "prompt".into(),
                action_config: serde_json::json!({ "apiToken": "NE_DOIT_PAS_SORTIR", "mode": "court" }),
            })
            .expect("automation");
        let profile = build_profile(&source).expect("profile");
        assert_eq!(profile.version, 2);
        assert_eq!(profile.mission_templates.len(), 1);
        assert_eq!(profile.automations.len(), 1);
        assert!(!profile.automations[0]
            .action_config
            .to_string()
            .contains("NE_DOIT_PAS_SORTIR"));
        assert_eq!(profile.automations[0].action_config["mode"], "court");
        let raw = serde_json::to_string(&profile).expect("json");
        let preview = preview_profile("profil.glmprofile", &raw).expect("preview");
        assert_eq!(preview.mission_templates, 1);
        assert_eq!(preview.automations, 1);
        assert_eq!(preview.version, 2);

        target
            .set_setting("providers.apiToken", "secret-local")
            .expect("secret local");
        target
            .save_prompt(&PromptInput {
                id: None,
                title: "À remplacer".into(),
                content: "x".into(),
                tags: vec![],
                category: "general".into(),
                favorite: false,
            })
            .expect("prompt local");
        let parsed = parse_profile(&raw).expect("parse");
        let result =
            apply_profile_mode(&target, &parsed, ProfileImportMode::Replace).expect("replace");
        assert_eq!(result.mission_templates, 1);
        assert_eq!(result.automations, 1);
        assert_eq!(
            target
                .get_setting("providers.apiToken")
                .expect("secret")
                .as_deref(),
            Some("secret-local")
        );
        assert_eq!(target.list_prompts().expect("prompts").len(), 0);
        assert_eq!(target.list_mission_templates().expect("missions").len(), 1);
        let automatons = target.list_automations().expect("automations");
        assert_eq!(automatons.len(), 1);
        assert_eq!(automatons[0].name, "Veille");
        assert!(ApplyProfileMode::parse_test());
    }

    struct ApplyProfileMode;
    impl ApplyProfileMode {
        fn parse_test() -> bool {
            ProfileImportMode::parse(Some("inconnu")).is_err()
                && ProfileImportMode::parse(None).expect("merge") == ProfileImportMode::Merge
        }
    }
}
