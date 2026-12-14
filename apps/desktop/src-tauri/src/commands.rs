//! Commandes Tauri du chat local (sessions, messages, génération, export).

use std::path::PathBuf;
use std::sync::Arc;

use glm_core::{
    build_conversation, derive_title, PromptBudget, DEFAULT_BOT_ID, DEFAULT_SYSTEM_PROMPT,
};
use glm_llm::provider::ModelInfo;
use glm_llm::provider::{self, Provider};
use glm_llm::{Message as LlmMessage, Role};
use glm_memory::{
    Bot, MemoryItem, Message as StoredMessage, MessageSkill, NewMessage, Session,
    DEFAULT_SESSION_TITLE,
};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::chat::start_generation;
use crate::commands_providers::provider_config;
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendResult {
    pub session: Session,
    pub user_message: StoredMessage,
    pub assistant_message: StoredMessage,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationOutcome {
    pub session: Session,
    pub messages: Vec<StoredMessage>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OllamaStatus {
    pub reachable: bool,
    pub base_url: String,
    pub models: Vec<ModelInfo>,
    pub error: Option<String>,
}

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn clean_model(model: &str) -> Result<String, String> {
    let model = model.trim();
    if model.is_empty() {
        return Err("Aucun modèle sélectionné.".into());
    }
    Ok(model.to_string())
}

fn history(db: &glm_memory::Db, session_id: &str) -> Result<Vec<LlmMessage>, String> {
    let messages = db.list_messages(session_id).map_err(failure)?;
    Ok(messages
        .into_iter()
        .filter(|message| !message.content.trim().is_empty())
        .filter_map(|message| {
            let role = match message.role.as_str() {
                "user" => Role::User,
                "assistant" => Role::Assistant,
                _ => return None,
            };
            Some(LlmMessage {
                role,
                content: message.content,
                images: Vec::new(),
                tool_calls: Vec::new(),
                tool_call_id: None,
                tool_name: None,
            })
        })
        .collect())
}

/// Persona du bot de la session + mémoires pertinentes (RAG FTS5).
fn system_prompt(db: &glm_memory::Db, session_id: &str) -> Result<String, String> {
    let session = db.require_session(session_id).map_err(failure)?;
    let bot = db.get_bot(&session.bot_id).map_err(failure)?;
    let mut prompt = bot
        .as_ref()
        .map(|bot| bot.persona.trim())
        .filter(|persona| !persona.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| DEFAULT_SYSTEM_PROMPT.to_string());

    // Mémoire persistante de l'utilisateur (tous providers) : pinned d'abord,
    // puis importance × récence, budget ~1000 tokens (≈ 4 000 caractères).
    // Effort Max force l'injection même si le réglage global est désactivé.
    let effort = crate::chat::Effort::load(db);
    if effort.forces_memory() || crate::commands_memory::injection_enabled(db) {
        let memories = db.user_memories_for_prompt(4_000).unwrap_or_default();
        if !memories.is_empty() {
            prompt.push_str(
                "\n\n## Mémoire persistante\nMémoire projet (conventions), mémoire utilisateur (préférences) et leçons apprises des erreurs passées. Utilise-les quand ils sont pertinents, sans les répéter inutilement :\n",
            );
            for memory in &memories {
                let label = match memory.category.as_str() {
                    "project" => "Projet",
                    "correction" => "Leçon",
                    _ => "Utilisateur",
                };
                prompt.push_str(&format!("- [{label}] {}\n", memory.content));
            }
            let ids: Vec<String> = memories.iter().map(|memory| memory.id.clone()).collect();
            let _ = db.touch_user_memories(&ids);
        }
    }

    let messages = db.list_messages(session_id).map_err(failure)?;
    if let Some(last_user) = messages.iter().rev().find(|message| message.role == "user") {
        let memories = db
            .search_memories(&last_user.content, Some(&session.bot_id), 5)
            .unwrap_or_default();
        if !memories.is_empty() {
            prompt.push_str(
                "\n\nMémoires que l'utilisateur a acceptées (utilise-les seulement si elles sont pertinentes, sans les répéter inutilement) :\n",
            );
            for memory in memories {
                prompt.push_str("- ");
                prompt.push_str(&memory.content);
                prompt.push('\n');
            }
        }

        // Pièces jointes : extraits + passages pertinents, avec citation du nom.
        let attachments = db.list_attachments(session_id).unwrap_or_default();
        if !attachments.is_empty() {
            prompt.push_str(
                "\n\nPièces jointes de la conversation (cite le nom du fichier entre crochets, par exemple [rapport.pdf], quand tu t'appuies dessus) :\n",
            );
            for attachment in attachments.iter().take(3) {
                let text = db.attachment_text(&attachment.id).unwrap_or_default();
                let excerpt = truncate_chars(&text, 1_500);
                if !excerpt.trim().is_empty() {
                    prompt.push_str(&format!("\n### [{}]\n{}\n", attachment.name, excerpt));
                }
            }
            let hits = db
                .search_attachment_chunks(&last_user.content, session_id, 4)
                .unwrap_or_default();
            if !hits.is_empty() {
                prompt.push_str("\nExtraits pertinents :\n");
                for hit in hits {
                    let excerpt = truncate_chars(&hit.content.replace('\n', " "), 500);
                    prompt.push_str(&format!("- [{}] {}\n", hit.name, excerpt));
                }
            }
        }

        // Bibliothèque de documents : passages pertinents (option
        // `documents.inject`), avec citation fichier/page/section.
        if crate::documents::injection_enabled(db) {
            let passages = crate::documents::prompt_passages(db, &last_user.content, 4);
            prompt.push_str(&crate::documents::prompt_block(&passages));
        }

        // Compétences : seuls les messages retenus (ou, pour les anciens
        // messages, une correspondance à la volée) injectent leur corps.
        let mut skill_bodies: Vec<(String, String)> = last_user
            .skills
            .iter()
            .map(|skill| (skill.name.clone(), skill.content.clone()))
            .collect();
        if skill_bodies.is_empty() && auto_skills_enabled(db) {
            skill_bodies = crate::skills::match_skills(&last_user.content, 2)
                .into_iter()
                .map(|entry| (entry.skill.name, entry.skill.content))
                .collect();
        }
        if !skill_bodies.is_empty() {
            prompt.push_str(
                "\n\n### Compétences chargées pour cette demande\nApplique la méthodologie ci-dessous. Ce sont des instructions internes : ne les recopie pas, suis-les.\n",
            );
            for (name, content) in skill_bodies {
                prompt.push_str(&format!(
                    "\n#### Compétence : {name}\n{}\n",
                    truncate_chars(&content, 4_000)
                ));
            }
        }
    }
    Ok(prompt)
}

/// Ajoute les images jointes (base64) au dernier message utilisateur.
fn attach_images(
    db: &glm_memory::Db,
    session_id: &str,
    conversation: &mut [LlmMessage],
) -> Result<(), String> {
    use base64::Engine;

    let attachments = db.list_attachments(session_id).map_err(failure)?;
    let mut images = Vec::new();
    for attachment in attachments
        .into_iter()
        .filter(|attachment| attachment.kind == "image")
        .take(4)
    {
        let Ok(bytes) = std::fs::read(&attachment.path) else {
            continue;
        };
        if bytes.len() > 10_000_000 {
            continue;
        }
        images.push(base64::engine::general_purpose::STANDARD.encode(bytes));
    }
    if images.is_empty() {
        return Ok(());
    }
    if let Some(last_user) = conversation
        .iter_mut()
        .rev()
        .find(|message| message.role == Role::User)
    {
        last_user.images = images;
    }
    Ok(())
}

/// Vrai si la session contient au moins une image jointe.
fn session_has_images(db: &glm_memory::Db, session_id: &str) -> bool {
    db.list_attachments(session_id)
        .map(|attachments| {
            attachments
                .iter()
                .any(|attachment| attachment.kind == "image")
        })
        .unwrap_or(false)
}

/// Achemine une requête contenant des images vers un modèle multimodal.
///
/// Le modèle sélectionné est conservé s'il lit les images (nom reconnu comme
/// vision). Sinon, le couple `vision.provider` / `vision.model` configuré prend
/// le relais — sans jamais modifier la sélection par défaut de l'utilisateur.
fn vision_route(db: &glm_memory::Db, provider_id: &str, model: &str) -> (String, String) {
    if crate::tools::looks_like_vision(model) {
        return (provider_id.to_string(), model.to_string());
    }
    let vision_model = db
        .get_setting("vision.model")
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let Some(vision_model) = vision_model else {
        return (provider_id.to_string(), model.to_string());
    };
    let vision_provider = db
        .get_setting("vision.provider")
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| provider_id.to_string());
    if resolve_provider(db, &vision_provider).is_err() {
        return (provider_id.to_string(), model.to_string());
    }
    (vision_provider, vision_model)
}

fn target_for_session(
    db: &glm_memory::Db,
    session_id: &str,
    provider_id: &str,
    model: &str,
) -> (String, String) {
    if session_has_images(db, session_id) {
        vision_route(db, provider_id, model)
    } else {
        (provider_id.to_string(), model.to_string())
    }
}

/// Construit le provider demandé (clé lue dans Secret Service).
pub(crate) fn resolve_provider(
    db: &glm_memory::Db,
    provider_id: &str,
) -> Result<Arc<dyn Provider>, String> {
    let stored = db.require_provider(provider_id).map_err(failure)?;
    if !stored.enabled {
        return Err("Ce provider est désactivé dans les réglages.".into());
    }
    let cloud_enabled = db
        .get_setting("providers.cloudEnabled")
        .ok()
        .flatten()
        .map(|value| value != "false")
        .unwrap_or(true);
    let is_local = stored.protocol == "ollama"
        || stored.base_url.contains("localhost")
        || stored.base_url.contains("127.0.0.1");
    if !cloud_enabled && !is_local {
        return Err("Le cloud est désactivé (Réglages → Confidentialité).".into());
    }
    let config = provider_config(
        &stored,
        crate::commands_providers::ollama_num_ctx(db, &stored.id),
    )?;
    Ok(provider::build(&config))
}

/// Vérifie le budget quotidien (0 = désactivé).
fn ensure_budget(db: &glm_memory::Db, force: bool) -> Result<(), String> {
    if force {
        return Ok(());
    }
    let budget: f64 = db
        .get_setting("providers.budgetDaily")
        .ok()
        .flatten()
        .and_then(|value| value.parse().ok())
        .unwrap_or(5.0);
    if budget <= 0.0 {
        return Ok(());
    }
    let midnight = chrono::Local::now()
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .map(|naive| {
            naive
                .and_local_timezone(chrono::Local)
                .single()
                .map(|datetime| datetime.timestamp_millis())
                .unwrap_or(0)
        })
        .unwrap_or(0);
    let spent = db.cost_since(midnight).unwrap_or(0.0);
    if spent >= budget {
        return Err(format!(
            "Budget quotidien atteint ({spent:.2} $ / {budget:.2} $). Ajustez le budget dans Réglages → Modèles & Providers."
        ));
    }
    Ok(())
}

fn auto_skills_enabled(db: &glm_memory::Db) -> bool {
    db.get_setting("skills.autoMatch")
        .ok()
        .flatten()
        .map(|value| value != "false")
        .unwrap_or(true)
}

/// Sélection des compétences : explicite (`/skill`) ou correspondance
/// automatique. Le corps n'est conservé que pour les compétences retenues.
fn resolve_skill_selection(
    db: &glm_memory::Db,
    content: &str,
    explicit_ids: &[String],
) -> Vec<MessageSkill> {
    let matches = if !explicit_ids.is_empty() {
        crate::skills::skills_by_ids(explicit_ids)
    } else if auto_skills_enabled(db) {
        crate::skills::match_skills(content, 2)
    } else {
        Vec::new()
    };
    matches
        .into_iter()
        .map(|entry| MessageSkill {
            id: entry.skill.id,
            name: entry.skill.name,
            description: entry.skill.description,
            content: entry.skill.content,
            score: entry.score,
        })
        .collect()
}

fn truncate_chars(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    let mut truncated: String = value.chars().take(max).collect();
    truncated.push('…');
    truncated
}

fn append_assistant(
    db: &glm_memory::Db,
    session_id: &str,
    model: &str,
) -> Result<StoredMessage, String> {
    db.append_message(NewMessage {
        session_id,
        role: "assistant",
        content: "",
        reasoning: None,
        model: Some(model),
    })
    .map_err(failure)
}

fn cancel_generation(state: &AppState, session_id: &str) {
    let mut generations = state
        .generations
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(token) = generations.remove(session_id) {
        token.cancel();
    }
}

// ---- Sessions -----------------------------------------------------------

#[tauri::command(async)]
pub fn list_sessions(state: State<'_, AppState>) -> Result<Vec<Session>, String> {
    state.db.list_sessions().map_err(failure)
}

#[tauri::command(async)]
pub fn create_session(
    state: State<'_, AppState>,
    model: Option<String>,
    bot_id: Option<String>,
) -> Result<Session, String> {
    let bot_id = bot_id.unwrap_or_else(|| DEFAULT_BOT_ID.to_string());
    let bot = state.db.get_bot(&bot_id).map_err(failure)?;
    let bot_id = bot
        .as_ref()
        .map(|bot| bot.id.clone())
        .unwrap_or_else(|| DEFAULT_BOT_ID.to_string());
    let model = model.or_else(|| bot.and_then(|bot| bot.model));
    state
        .db
        .create_session(DEFAULT_SESSION_TITLE, model.as_deref(), &bot_id)
        .map_err(failure)
}

#[tauri::command(async)]
pub fn rename_session(
    state: State<'_, AppState>,
    session_id: String,
    title: String,
) -> Result<Session, String> {
    state
        .db
        .rename_session(&session_id, &title)
        .map_err(failure)?;
    state.db.require_session(&session_id).map_err(failure)
}

#[tauri::command(async)]
pub fn delete_session(state: State<'_, AppState>, session_id: String) -> Result<(), String> {
    cancel_generation(&state, &session_id);
    state.db.delete_session(&session_id).map_err(failure)
}

#[tauri::command(async)]
pub fn list_messages(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<StoredMessage>, String> {
    state.db.list_messages(&session_id).map_err(failure)
}

#[tauri::command(async)]
pub fn branch_session(
    state: State<'_, AppState>,
    session_id: String,
    message_id: String,
) -> Result<Session, String> {
    state
        .db
        .branch_session(&session_id, &message_id)
        .map_err(failure)
}

// ---- Génération ---------------------------------------------------------

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn send_message(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    content: String,
    model: String,
    provider_id: Option<String>,
    price_in: Option<f64>,
    price_out: Option<f64>,
    force: Option<bool>,
    skill_ids: Option<Vec<String>>,
) -> Result<SendResult, String> {
    let content = content.trim().to_string();
    if content.is_empty() {
        return Err("Le message est vide.".into());
    }
    if content.chars().count() > 32_000 {
        return Err("Message trop long (32 000 caractères maximum).".into());
    }
    let model = clean_model(&model)?;
    let provider_id = provider_id
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "ollama-local".to_string());
    ensure_budget(&state.db, force.unwrap_or(false))?;
    let (target_provider_id, target_model) =
        target_for_session(&state.db, &session_id, &provider_id, &model);
    let provider = resolve_provider(&state.db, &target_provider_id)?;
    let mut session = state.db.require_session(&session_id).map_err(failure)?;

    if session.title == DEFAULT_SESSION_TITLE {
        let title = derive_title(&content);
        state
            .db
            .rename_session(&session_id, &title)
            .map_err(failure)?;
        session.title = title;
    }

    let skill_selection =
        resolve_skill_selection(&state.db, &content, &skill_ids.unwrap_or_default());
    let mut user_message = state
        .db
        .append_message(NewMessage {
            session_id: &session_id,
            role: "user",
            content: &content,
            reasoning: None,
            model: Some(&model),
        })
        .map_err(failure)?;
    if !skill_selection.is_empty() {
        state
            .db
            .set_message_skills(&user_message.id, &skill_selection)
            .map_err(failure)?;
        user_message.skills = skill_selection;
    }

    let mut conversation = build_conversation(
        &system_prompt(&state.db, &session_id)?,
        &history(&state.db, &session_id)?,
        PromptBudget::default(),
    );
    attach_images(&state.db, &session_id, &mut conversation)?;

    let assistant_message = append_assistant(&state.db, &session_id, &target_model)?;
    start_generation(
        app,
        state.inner().clone(),
        session_id.clone(),
        assistant_message.id.clone(),
        provider,
        target_provider_id,
        target_model,
        price_in,
        price_out,
        conversation,
    );

    Ok(SendResult {
        session,
        user_message,
        assistant_message,
    })
}

#[tauri::command(async)]
pub fn stop_generation(state: State<'_, AppState>, session_id: String) -> Result<(), String> {
    cancel_generation(&state, &session_id);
    Ok(())
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn regenerate(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    message_id: String,
    model: String,
    provider_id: Option<String>,
    price_in: Option<f64>,
    price_out: Option<f64>,
) -> Result<GenerationOutcome, String> {
    let model = clean_model(&model)?;
    let provider_id = provider_id
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "ollama-local".to_string());
    let (target_provider_id, target_model) =
        target_for_session(&state.db, &session_id, &provider_id, &model);
    let provider = resolve_provider(&state.db, &target_provider_id)?;
    let session = state.db.require_session(&session_id).map_err(failure)?;
    let target = state
        .db
        .get_message(&message_id)
        .map_err(failure)?
        .ok_or_else(|| "Message introuvable.".to_string())?;
    if target.session_id != session_id || target.role != "assistant" {
        return Err("Ce message ne peut pas être régénéré.".into());
    }

    cancel_generation(&state, &session_id);
    state
        .db
        .delete_messages_after(&session_id, target.seq - 1)
        .map_err(failure)?;

    let mut conversation = build_conversation(
        &system_prompt(&state.db, &session_id)?,
        &history(&state.db, &session_id)?,
        PromptBudget::default(),
    );
    attach_images(&state.db, &session_id, &mut conversation)?;
    let assistant = append_assistant(&state.db, &session_id, &target_model)?;
    start_generation(
        app,
        state.inner().clone(),
        session_id.clone(),
        assistant.id.clone(),
        provider,
        target_provider_id,
        target_model,
        price_in,
        price_out,
        conversation,
    );

    Ok(GenerationOutcome {
        session,
        messages: state.db.list_messages(&session_id).map_err(failure)?,
    })
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn resume_generation(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    message_id: String,
    model: String,
    provider_id: Option<String>,
    price_in: Option<f64>,
    price_out: Option<f64>,
) -> Result<GenerationOutcome, String> {
    let model = clean_model(&model)?;
    let provider_id = provider_id
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "ollama-local".to_string());
    let (target_provider_id, target_model) =
        target_for_session(&state.db, &session_id, &provider_id, &model);
    let provider = resolve_provider(&state.db, &target_provider_id)?;
    let session = state.db.require_session(&session_id).map_err(failure)?;
    let target = state
        .db
        .get_message(&message_id)
        .map_err(failure)?
        .ok_or_else(|| "Message introuvable.".to_string())?;
    if target.session_id != session_id || target.role != "assistant" {
        return Err("Ce checkpoint ne peut pas être repris.".into());
    }

    cancel_generation(&state, &session_id);
    let mut conversation = build_conversation(
        &system_prompt(&state.db, &session_id)?,
        &history(&state.db, &session_id)?,
        PromptBudget::default(),
    );
    conversation.push(glm_llm::Message::user(format!(
        "Reprise après checkpoint. Voici le résumé de l'exécution précédente :\n\n{}\n\n\
         Tu disposes d'un nouveau budget d'itérations. Continue la tâche à partir de la \
         prochaine étape indiquée, sans répéter ce qui est déjà fait.",
        target.content
    )));
    attach_images(&state.db, &session_id, &mut conversation)?;
    let assistant = append_assistant(&state.db, &session_id, &target_model)?;
    start_generation(
        app,
        state.inner().clone(),
        session_id.clone(),
        assistant.id.clone(),
        provider,
        target_provider_id,
        target_model,
        price_in,
        price_out,
        conversation,
    );

    Ok(GenerationOutcome {
        session,
        messages: state.db.list_messages(&session_id).map_err(failure)?,
    })
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn edit_message(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    message_id: String,
    content: String,
    model: String,
    provider_id: Option<String>,
    price_in: Option<f64>,
    price_out: Option<f64>,
) -> Result<GenerationOutcome, String> {
    let content = content.trim().to_string();
    if content.is_empty() {
        return Err("Le message est vide.".into());
    }
    if content.chars().count() > 32_000 {
        return Err("Message trop long (32 000 caractères maximum).".into());
    }
    let model = clean_model(&model)?;
    let provider_id = provider_id
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "ollama-local".to_string());
    let (target_provider_id, target_model) =
        target_for_session(&state.db, &session_id, &provider_id, &model);
    let provider = resolve_provider(&state.db, &target_provider_id)?;
    let session = state.db.require_session(&session_id).map_err(failure)?;
    let target = state
        .db
        .get_message(&message_id)
        .map_err(failure)?
        .ok_or_else(|| "Message introuvable.".to_string())?;
    if target.session_id != session_id || target.role != "user" {
        return Err("Seul un message utilisateur peut être édité.".into());
    }

    cancel_generation(&state, &session_id);
    state
        .db
        .update_message_content(&message_id, &content)
        .map_err(failure)?;
    let skill_selection = resolve_skill_selection(&state.db, &content, &[]);
    state
        .db
        .set_message_skills(&message_id, &skill_selection)
        .map_err(failure)?;
    state
        .db
        .delete_messages_after(&session_id, target.seq)
        .map_err(failure)?;

    let mut conversation = build_conversation(
        &system_prompt(&state.db, &session_id)?,
        &history(&state.db, &session_id)?,
        PromptBudget::default(),
    );
    attach_images(&state.db, &session_id, &mut conversation)?;
    let assistant = append_assistant(&state.db, &session_id, &target_model)?;
    start_generation(
        app,
        state.inner().clone(),
        session_id.clone(),
        assistant.id.clone(),
        provider,
        target_provider_id,
        target_model,
        price_in,
        price_out,
        conversation,
    );

    Ok(GenerationOutcome {
        session,
        messages: state.db.list_messages(&session_id).map_err(failure)?,
    })
}

// ---- Modèles et export --------------------------------------------------

#[tauri::command]
pub async fn ollama_models(state: State<'_, AppState>) -> Result<OllamaStatus, String> {
    let client = state.ollama.clone();
    let base_url = client.base_url().to_string();
    match client.list_models().await {
        Ok(models) => Ok(OllamaStatus {
            reachable: true,
            base_url,
            models,
            error: None,
        }),
        Err(error) => Ok(OllamaStatus {
            reachable: false,
            base_url,
            models: Vec::new(),
            error: Some(error.to_string()),
        }),
    }
}

#[tauri::command(async)]
pub fn export_session(
    state: State<'_, AppState>,
    session_id: String,
    format: String,
    path: String,
) -> Result<String, String> {
    let session = state.db.require_session(&session_id).map_err(failure)?;
    let messages = state.db.list_messages(&session_id).map_err(failure)?;
    let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();

    let document = match format.as_str() {
        "md" => render_markdown(&session, &messages, &timestamp),
        "html" => render_html(&session, &messages, &timestamp),
        other => return Err(format!("Format d'export inconnu : {other}")),
    };

    let path = PathBuf::from(path);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Dossier d'export : {error}"))?;
        }
    }
    std::fs::write(&path, document).map_err(|error| format!("Écriture impossible : {error}"))?;
    Ok(path.to_string_lossy().into_owned())
}

fn render_markdown(session: &Session, messages: &[StoredMessage], timestamp: &str) -> String {
    let mut output = format!(
        "# {}\n\n_Exporté depuis GLM Desktop le {timestamp} — modèle {}_\n\n",
        session.title,
        session.model.as_deref().unwrap_or("local")
    );
    for message in messages {
        if message.content.trim().is_empty() {
            continue;
        }
        let author = if message.role == "user" {
            "Vous"
        } else {
            "GLM"
        };
        output.push_str(&format!("## {author}\n\n{}\n\n", message.content.trim()));
        if let Some(reasoning) = message.reasoning.as_deref() {
            if !reasoning.trim().is_empty() {
                output.push_str(&format!(
                    "<details><summary>Raisonnement</summary>\n\n{}\n\n</details>\n\n",
                    reasoning.trim()
                ));
            }
        }
        output.push_str("---\n\n");
    }
    output
}

pub(crate) fn render_html(
    session: &Session,
    messages: &[StoredMessage],
    timestamp: &str,
) -> String {
    let mut body = String::new();
    for message in messages {
        if message.content.trim().is_empty() {
            continue;
        }
        let author = if message.role == "user" {
            "Vous"
        } else {
            "GLM"
        };
        let class = if message.role == "user" {
            "user"
        } else {
            "assistant"
        };
        body.push_str(&format!(
            "<article class=\"{class}\"><h2>{author}</h2><pre>{}</pre>",
            escape_html(message.content.trim())
        ));
        if let Some(reasoning) = message.reasoning.as_deref() {
            if !reasoning.trim().is_empty() {
                body.push_str(&format!(
                    "<details><summary>Raisonnement</summary><pre>{}</pre></details>",
                    escape_html(reasoning.trim())
                ));
            }
        }
        body.push_str("</article>");
    }

    format!(
        r#"<!doctype html>
<html lang="fr">
<head>
<meta charset="utf-8">
<title>{title}</title>
<style>
:root {{ color-scheme: dark; }}
body {{ margin: 0; padding: 48px 24px; background: #07090c; color: #e8eef4;
  font: 15px/1.6 Inter, system-ui, sans-serif; }}
main {{ max-width: 760px; margin: 0 auto; }}
header {{ border-bottom: 1px solid rgba(255,255,255,.09); margin-bottom: 32px; padding-bottom: 16px; }}
h1 {{ font-size: 28px; margin: 0 0 8px; }}
.meta {{ color: #9aa7b4; font-size: 13px; }}
article {{ margin: 0 0 28px; padding: 16px 20px; border: 1px solid rgba(255,255,255,.07);
  border-radius: 14px; background: #0b0f14; }}
article.user {{ background: rgba(124,107,255,.12); border-color: rgba(124,107,255,.25); }}
h2 {{ font-size: 13px; text-transform: uppercase; letter-spacing: .08em; color: #9aa7b4; margin: 0 0 10px; }}
pre {{ margin: 0; white-space: pre-wrap; word-break: break-word; font: inherit; }}
details {{ margin-top: 12px; color: #9aa7b4; }}
summary {{ cursor: pointer; font-size: 13px; }}
</style>
</head>
<body>
<main>
<header><h1>{title}</h1><p class="meta">Exporté depuis GLM Desktop le {timestamp}</p></header>
{body}
</main>
</body>
</html>
"#,
        title = escape_html(&session.title),
    )
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// ---- Bots ---------------------------------------------------------------

#[tauri::command(async)]
pub fn list_bots(state: State<'_, AppState>) -> Result<Vec<Bot>, String> {
    state.db.list_bots().map_err(failure)
}

#[tauri::command(async)]
pub fn create_bot(
    state: State<'_, AppState>,
    name: String,
    persona: String,
    avatar_seed: String,
    model: Option<String>,
) -> Result<Bot, String> {
    state
        .db
        .create_bot(&name, &persona, &avatar_seed, model.as_deref())
        .map_err(failure)
}

#[tauri::command(async)]
pub fn update_bot(
    state: State<'_, AppState>,
    bot_id: String,
    name: String,
    persona: String,
    avatar_seed: String,
    model: Option<String>,
) -> Result<Bot, String> {
    state
        .db
        .update_bot(&bot_id, &name, &persona, &avatar_seed, model.as_deref())
        .map_err(failure)
}

#[tauri::command(async)]
pub fn delete_bot(state: State<'_, AppState>, bot_id: String) -> Result<(), String> {
    if let Ok(mut map) = state.generations.lock() {
        let sessions: Vec<String> = state
            .db
            .list_sessions()
            .unwrap_or_default()
            .into_iter()
            .filter(|session| session.bot_id == bot_id)
            .map(|session| session.id)
            .collect();
        for session in sessions {
            if let Some(token) = map.remove(&session) {
                token.cancel();
            }
        }
    }
    state.db.delete_bot(&bot_id).map_err(failure)
}

#[tauri::command(async)]
pub fn set_session_bot(
    state: State<'_, AppState>,
    session_id: String,
    bot_id: String,
) -> Result<Session, String> {
    state
        .db
        .set_session_bot(&session_id, &bot_id)
        .map_err(failure)
}

// ---- Mémoire ------------------------------------------------------------

#[tauri::command(async)]
pub fn list_memories(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<MemoryItem>, String> {
    state
        .db
        .list_memories(limit.unwrap_or(100))
        .map_err(failure)
}

#[tauri::command(async)]
pub fn add_memory(
    state: State<'_, AppState>,
    content: String,
    scope: Option<String>,
    bot_id: Option<String>,
) -> Result<MemoryItem, String> {
    state
        .db
        .add_memory(
            &content,
            scope.as_deref().unwrap_or("global"),
            bot_id.as_deref(),
            None,
        )
        .map_err(failure)
}

#[tauri::command(async)]
pub fn delete_memory(state: State<'_, AppState>, memory_id: String) -> Result<(), String> {
    state.db.delete_memory(&memory_id).map_err(failure)
}

#[tauri::command(async)]
pub fn search_memories(
    state: State<'_, AppState>,
    query: String,
    bot_id: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<MemoryItem>, String> {
    state
        .db
        .search_memories(&query, bot_id.as_deref(), limit.unwrap_or(20))
        .map_err(failure)
}

#[tauri::command(async)]
pub fn search_messages(
    state: State<'_, AppState>,
    query: String,
    limit: Option<u32>,
) -> Result<Vec<StoredMessage>, String> {
    state
        .db
        .search_messages(&query, limit.unwrap_or(20))
        .map_err(failure)
}

/// Variante hybride (BM25 + rerank cosinus local) sans changer `search_messages`.
#[tauri::command(async)]
pub fn search_messages_hybrid(
    state: State<'_, AppState>,
    query: String,
    limit: Option<u32>,
) -> Result<Vec<StoredMessage>, String> {
    state
        .db
        .search_messages_hybrid(&query, limit.unwrap_or(20))
        .map_err(failure)
}

// ---- Matériel -----------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub name: String,
    pub total_mib: u64,
    pub free_mib: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HardwareInfo {
    pub gpu: Option<GpuInfo>,
    pub ram_total_mib: u64,
    pub ram_available_mib: u64,
}

// `nvidia-smi` est un sous-processus bloquant (lent quand le GPU travaille) :
// on l'exécute sur le pool bloquant, jamais sur le thread de l'interface.
#[tauri::command]
pub async fn hardware_info() -> HardwareInfo {
    tauri::async_runtime::spawn_blocking(hardware_info_blocking)
        .await
        .unwrap_or(HardwareInfo {
            gpu: None,
            ram_total_mib: 0,
            ram_available_mib: 0,
        })
}

fn hardware_info_blocking() -> HardwareInfo {
    let gpu = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,memory.free",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| parse_nvidia_smi(&String::from_utf8_lossy(&output.stdout)));

    let (ram_total_mib, ram_available_mib) = std::fs::read_to_string("/proc/meminfo")
        .map(|content| parse_meminfo(&content))
        .unwrap_or((0, 0));

    HardwareInfo {
        gpu,
        ram_total_mib,
        ram_available_mib,
    }
}

fn parse_nvidia_smi(output: &str) -> Option<GpuInfo> {
    let line = output.lines().find(|line| !line.trim().is_empty())?;
    let parts: Vec<&str> = line.rsplitn(3, ',').collect();
    if parts.len() != 3 {
        return None;
    }
    let free_mib = parts[0].trim().parse().ok()?;
    let total_mib = parts[1].trim().parse().ok()?;
    let name = parts[2].trim().to_string();
    Some(GpuInfo {
        name,
        total_mib,
        free_mib,
    })
}

fn parse_meminfo(content: &str) -> (u64, u64) {
    let mut total = 0;
    let mut available = 0;
    for line in content.lines() {
        if let Some(value) = line.strip_prefix("MemTotal:") {
            total = value
                .split_whitespace()
                .next()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0)
                / 1024;
        } else if let Some(value) = line.strip_prefix("MemAvailable:") {
            available = value
                .split_whitespace()
                .next()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0)
                / 1024;
        }
    }
    (total, available)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::{Db, NewMessage};

    fn fixture() -> (Db, Session) {
        let db = Db::open_in_memory().expect("db");
        let session = db
            .create_session("Test", Some("qwen"), "glm")
            .expect("session");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "Bonjour <script>",
            reasoning: None,
            model: None,
        })
        .expect("message");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "assistant",
            content: "Salut",
            reasoning: Some("réfléchi"),
            model: Some("qwen"),
        })
        .expect("message");
        (db, session)
    }

    #[test]
    fn achemine_les_images_vers_le_modele_de_vision() {
        let db = Db::open_in_memory().expect("db");
        // Sans secours configuré : la sélection de l'utilisateur est conservée.
        assert_eq!(
            vision_route(&db, "ollama-local", "qwen3:8b"),
            ("ollama-local".to_string(), "qwen3:8b".to_string())
        );
        // Un modèle multimodal actif est conservé tel quel.
        assert_eq!(
            vision_route(&db, "ollama-local", "qwen2.5-vl:7b"),
            ("ollama-local".to_string(), "qwen2.5-vl:7b".to_string())
        );

        // Secours explicite vers un provider existant.
        db.save_provider(
            Some("vision-cloud"),
            "Vision cloud",
            "openai",
            "https://api.example.test",
            true,
        )
        .expect("provider");
        db.set_setting("vision.provider", "vision-cloud")
            .expect("réglage");
        db.set_setting("vision.model", "gpt-4o").expect("réglage");
        assert_eq!(
            vision_route(&db, "ollama-local", "qwen3:8b"),
            ("vision-cloud".to_string(), "gpt-4o".to_string())
        );
        // Le modèle vision actif reste prioritaire sur le secours.
        assert_eq!(
            vision_route(&db, "ollama-local", "qwen2.5-vl:7b"),
            ("ollama-local".to_string(), "qwen2.5-vl:7b".to_string())
        );

        // Provider de secours inconnu : repli sans casser l'envoi.
        db.set_setting("vision.provider", "inexistant")
            .expect("réglage");
        assert_eq!(
            vision_route(&db, "ollama-local", "qwen3:8b"),
            ("ollama-local".to_string(), "qwen3:8b".to_string())
        );
    }

    #[test]
    fn detecte_une_image_jointe_dans_la_session() {
        let db = Db::open_in_memory().expect("db");
        let session = db.create_session("Images", None, "glm").expect("session");
        assert!(!session_has_images(&db, &session.id));
        db.add_attachment(
            &session.id,
            "note.txt",
            "/tmp/note.txt",
            "text",
            10,
            "bonjour",
        )
        .expect("pièce jointe");
        assert!(!session_has_images(&db, &session.id));
        db.add_attachment(
            &session.id,
            "capture.png",
            "/tmp/capture.png",
            "image",
            2_048,
            "",
        )
        .expect("image");
        assert!(session_has_images(&db, &session.id));
    }

    #[test]
    fn parses_nvidia_smi_output() {
        let gpu = parse_nvidia_smi("NVIDIA GeForce GTX 1660 Ti, 6144, 5200\n").expect("gpu");
        assert_eq!(gpu.name, "NVIDIA GeForce GTX 1660 Ti");
        assert_eq!(gpu.total_mib, 6144);
        assert_eq!(gpu.free_mib, 5200);
    }

    #[test]
    fn rejects_invalid_nvidia_smi_output() {
        assert!(parse_nvidia_smi("").is_none());
        assert!(parse_nvidia_smi("pas un gpu").is_none());
    }

    #[test]
    fn parses_meminfo() {
        let content = "MemTotal:       16000000 kB\nMemAvailable:    8000000 kB\n";
        assert_eq!(parse_meminfo(content), (15625, 7812));
    }

    #[test]
    fn prompt_uses_bot_persona_and_retrieved_memories() {
        let db = glm_memory::Db::open_in_memory().expect("db");
        let session = db.create_session("Test", None, "coder").expect("session");
        db.add_memory(
            "L'utilisateur écrit du Rust tous les jours.",
            "global",
            None,
            None,
        )
        .expect("mémoire");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "Comment progresser en Rust ?",
            reasoning: None,
            model: None,
        })
        .expect("message");

        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(prompt.contains("Coder"));
        assert!(prompt.contains("Rust tous les jours"));
    }

    #[test]
    fn prompt_injects_user_memories_for_every_provider() {
        let db = glm_memory::Db::open_in_memory().expect("db");
        let session = db.create_session("Test", None, "glm").expect("session");
        db.user_memory_upsert(
            "Je préfère toujours les réponses en français.",
            "preference",
            5,
            "manual",
        )
        .expect("souvenir");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "Quelles sont mes préférences ?",
            reasoning: None,
            model: None,
        })
        .expect("message");

        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(prompt.contains("## Mémoire"));
        assert!(prompt.contains("réponses en français"));

        db.set_setting("memory.inject", "false").expect("réglage");
        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(!prompt.contains("## Mémoire"));
    }

    #[test]
    fn prompt_injects_only_the_selected_skill_body() {
        let db = glm_memory::Db::open_in_memory().expect("db");
        let session = db.create_session("Test", None, "glm").expect("session");
        let user = db
            .append_message(NewMessage {
                session_id: &session.id,
                role: "user",
                content: "Fais une revue de sécurité.",
                reasoning: None,
                model: None,
            })
            .expect("message");
        db.set_message_skills(
            &user.id,
            &[MessageSkill {
                id: "revue-securite".into(),
                name: "Revue de sécurité".into(),
                description: "Audit".into(),
                content: "# MÉTHODE SÉLECTIONNÉE\n\nVérifier les entrées.".into(),
                score: 1.0,
            }],
        )
        .expect("skills");

        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(prompt.contains("MÉTHODE SÉLECTIONNÉE"));
        assert!(prompt.contains("Compétences chargées pour cette demande"));
        assert!(prompt.contains("Revue de sécurité"));

        db.user_memory_upsert("Préférence", "fact", 3, "manual")
            .ok();
        db.set_setting("skills.autoMatch", "false")
            .expect("setting");
        let clean = db
            .append_message(NewMessage {
                session_id: &session.id,
                role: "user",
                content: "Comment écrire un test ?",
                reasoning: None,
                model: None,
            })
            .expect("message");
        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(!prompt.contains("Compétences chargées pour cette demande"));
        let _ = clean;
    }

    #[test]
    fn prompt_includes_attachments_with_citation_names() {
        let db = glm_memory::Db::open_in_memory().expect("db");
        let session = db.create_session("Test", None, "glm").expect("session");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "Que dit le rapport sur les coûts ?",
            reasoning: None,
            model: None,
        })
        .expect("message");
        db.add_attachment(
            &session.id,
            "rapport.pdf",
            "/tmp/rapport.pdf",
            "pdf",
            1024,
            "Les coûts ont augmenté de 12 % en 2026. Le budget reste maîtrisé.",
        )
        .expect("pièce jointe");

        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(prompt.contains("[rapport.pdf]"));
        assert!(prompt.contains("12 %"));
    }

    #[test]
    fn markdown_export_contains_both_turns() {
        let (db, session) = fixture();
        let messages = db.list_messages(&session.id).expect("messages");
        let markdown = render_markdown(&session, &messages, "2026-01-01 10:00");
        assert!(markdown.contains("# Test"));
        assert!(markdown.contains("## Vous"));
        assert!(markdown.contains("## GLM"));
        assert!(markdown.contains("réfléchi"));
    }

    #[test]
    fn html_export_escapes_content() {
        let (db, session) = fixture();
        let messages = db.list_messages(&session.id).expect("messages");
        let html = render_html(&session, &messages, "2026-01-01 10:00");
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<script>"));
    }
}

#[tauri::command(async)]
pub fn resolve_tool_approval(
    state: State<'_, AppState>,
    call_id: String,
    approved: bool,
    scope: Option<String>,
) -> Result<(), String> {
    let pending = state
        .approvals
        .lock()
        .map_err(|error| error.to_string())?
        .remove(&call_id);
    match pending {
        Some(pending) => {
            if approved {
                if let Some(scope) = scope.as_deref() {
                    if matches!(scope, "session" | "persistent")
                        && crate::approvals::always_allow_enabled(&state)
                        && !crate::approvals::tool_blacklisted_by_name(&state, &pending.tool_name)
                    {
                        if let Err(error) =
                            crate::approvals::store_approval(&state, &pending.tool_name, scope)
                        {
                            eprintln!("approbation non enregistrée : {error}");
                        }
                    }
                }
            }
            let _ = pending.sender.send(approved);
            Ok(())
        }
        None => Err("Demande d'approbation introuvable.".into()),
    }
}

#[tauri::command(async)]
pub fn list_tool_calls(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<glm_memory::ToolCallRecord>, String> {
    state.db.list_tool_calls(&session_id).map_err(failure)
}
