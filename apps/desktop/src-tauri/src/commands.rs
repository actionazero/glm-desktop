//! Commandes Tauri du chat local (sessions, messages, génération, export).

use std::path::PathBuf;
use std::sync::Arc;

use glm_core::{
    build_conversation_with_summary, derive_title, PromptBudget, DEFAULT_BOT_ID,
    DEFAULT_SYSTEM_PROMPT,
};
use glm_llm::provider::ModelInfo;
use glm_llm::provider::{self, Provider};
use glm_llm::{Message as LlmMessage, Role};
use glm_memory::{
    Bot, BotInput, BotStats, MemoryItem, Message as StoredMessage, MessageRagSource, MessageSkill,
    NewMessage, RagSource, Session, UserMemory, DEFAULT_SESSION_TITLE,
};
use serde::{Deserialize, Serialize};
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
    pub injected_memories: Vec<UserMemory>,
    pub rag_sources: Vec<RagSource>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationOutcome {
    pub session: Session,
    pub messages: Vec<StoredMessage>,
    pub injected_memories: Vec<UserMemory>,
    pub rag_sources: Vec<RagSource>,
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

async fn conversation_with_summary(
    state: &AppState,
    session_id: &str,
    context_length: Option<u32>,
) -> Result<(Vec<LlmMessage>, Vec<UserMemory>, Vec<RagSource>), String> {
    let db = state.db.as_ref();
    let (static_prompt, dynamic_context, injected, rag_sources) =
        system_prompt_parts_async(state, session_id).await?;
    let summary = db.get_session_summary(session_id).map_err(failure)?;
    let margin = db
        .get_setting("agent.contextMargin")
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<u8>().ok())
        .unwrap_or(15)
        .min(50);
    let budget = PromptBudget::for_context_window(context_length, margin);
    let mut conversation = build_conversation_with_summary(
        &static_prompt,
        summary.as_deref(),
        &history(db, session_id)?,
        budget,
    );
    // Le préfixe système reste strictement stable pour le prompt caching ;
    // le contexte dynamique (mémoires, RAG, pièces jointes, compétences) est
    // rattaché au dernier message utilisateur, sans être persisté en base.
    if !dynamic_context.trim().is_empty() {
        if let Some(last_user) = conversation
            .iter_mut()
            .rev()
            .find(|message| message.role == Role::User)
        {
            last_user
                .content
                .push_str("\n\n## Contexte pour cette demande\n\n");
            last_user.content.push_str(dynamic_context.trim());
        }
    }
    Ok((conversation, injected, rag_sources))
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

/// Persona du bot de la session + mémoires pertinentes (rappel sémantique +
/// FTS5 fusionnés en RRF). Ne fait aucun appel réseau : variante synchrone
/// utilisée par les tests et les chemins hors génération.
#[cfg(test)]
fn system_prompt(db: &glm_memory::Db, session_id: &str) -> Result<String, String> {
    let memories = if should_inject_user_memory(db) {
        let query = last_user_content(db, session_id);
        crate::memory::recall_user_memories_sync(db, &query, crate::memory::SEMANTIC_RECALL_LIMIT)
    } else {
        Vec::new()
    };
    build_system_prompt(db, session_id, &memories, None)
}

/// Construit le préfixe système statique (cacheable) et le contexte dynamique
/// de la demande (mémoires, RAG, pièces jointes, compétences). Les recherches
/// mémoire et auto-RAG sont lancées en parallèle pour ne pas retarder le
/// premier token.
async fn system_prompt_parts_async(
    state: &AppState,
    session_id: &str,
) -> Result<(String, String, Vec<UserMemory>, Vec<RagSource>), String> {
    const QUERY_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(15);
    let db = state.db.as_ref();
    let query = last_user_content(db, session_id);
    let recall = should_inject_user_memory(db);
    let auto_rag = crate::documents::auto_rag_enabled(db);

    // Cache court par requête : deux générations ou un rejeu sur la même
    // demande évitent un second rappel sémantique et une seconde recherche RAG.
    let mut recall_hit = false;
    let cached_memories = if recall && !query.trim().is_empty() {
        let hit = state.recall_cache.lock().ok().and_then(|cache| {
            cache.get(&query).and_then(|entry| {
                (entry.inserted.elapsed() <= QUERY_CACHE_TTL).then(|| entry.value.clone())
            })
        });
        recall_hit = hit.is_some();
        hit
    } else {
        None
    };
    if recall {
        if recall_hit {
            crate::state::CacheCounters::inc(&state.cache_counters.query_cache_hits);
        } else {
            crate::state::CacheCounters::inc(&state.cache_counters.query_cache_misses);
        }
    }
    let mut rag_hit = false;
    let cached_rag = if auto_rag && !query.trim().is_empty() {
        let hit = state.rag_cache.lock().ok().and_then(|cache| {
            cache.get(&query).and_then(|entry| {
                (entry.inserted.elapsed() <= QUERY_CACHE_TTL).then(|| entry.value.clone())
            })
        });
        rag_hit = hit.is_some();
        hit
    } else {
        None
    };
    if auto_rag {
        if rag_hit {
            crate::state::CacheCounters::inc(&state.cache_counters.query_cache_hits);
        } else {
            crate::state::CacheCounters::inc(&state.cache_counters.query_cache_misses);
        }
    }

    let memory_future = async {
        if !recall {
            return Vec::new();
        }
        if let Some(cached) = cached_memories {
            return cached;
        }
        let memories =
            crate::memory::recall_user_memories(db, &query, crate::memory::SEMANTIC_RECALL_LIMIT)
                .await;
        if let Ok(mut cache) = state.recall_cache.lock() {
            if cache.len() >= 128 {
                cache.clear();
            }
            cache.insert(
                query.clone(),
                crate::state::QueryCacheEntry {
                    inserted: std::time::Instant::now(),
                    value: memories.clone(),
                },
            );
        }
        memories
    };
    let rag_future = async {
        if !auto_rag {
            return (String::new(), Vec::new());
        }
        if let Some(cached) = cached_rag {
            return cached;
        }
        let (block, sources) = crate::documents::auto_rag_lookup(db, &query).await;
        if let Ok(mut cache) = state.rag_cache.lock() {
            if cache.len() >= 128 {
                cache.clear();
            }
            cache.insert(
                query.clone(),
                crate::state::QueryCacheEntry {
                    inserted: std::time::Instant::now(),
                    value: (block.clone(), sources.clone()),
                },
            );
        }
        (block, sources)
    };
    let (memories, (auto_rag_block, rag_sources)) = tokio::join!(memory_future, rag_future);
    let static_prompt = static_system_prompt_cached(state, session_id)?;
    let auto_rag_opt = (!auto_rag_block.is_empty()).then_some(auto_rag_block.as_str());
    let dynamic_context = build_dynamic_context(db, session_id, &memories, auto_rag_opt)?;
    Ok((static_prompt, dynamic_context, memories, rag_sources))
}

/// Vrai si la mémoire utilisateur doit être injectée : le réglage
/// `memory.semanticRecall` désactivé garantit zéro injection, même en effort
/// Max. `memory.inject` reste le commutateur global existant.
fn should_inject_user_memory(db: &glm_memory::Db) -> bool {
    if !crate::memory::semantic_recall_enabled(db) {
        return false;
    }
    let effort = crate::chat::Effort::load(db);
    effort.forces_memory() || crate::commands_memory::injection_enabled(db)
}

fn last_user_content(db: &glm_memory::Db, session_id: &str) -> String {
    db.list_messages(session_id)
        .ok()
        .and_then(|messages| {
            messages
                .into_iter()
                .rev()
                .find(|message| message.role == "user")
                .map(|message| message.content)
        })
        .unwrap_or_default()
}

/// Empreinte des entrées du prompt statique : bot(s), réglages d'effort et de
/// routage, dossier de travail et métadonnées des fichiers d'instructions du
/// projet (mtime + taille). Toute modification invalide le cache sans lecture
/// complète de `AGENTS.md`.
fn static_prompt_fingerprint(db: &glm_memory::Db, session_id: &str) -> Result<u64, String> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    "glm-static-prompt-v1".hash(&mut hasher);
    let session = db.require_session(session_id).map_err(failure)?;
    session.bot_id.hash(&mut hasher);
    if let Some(bot) = db.get_bot(&session.bot_id).map_err(failure)? {
        bot.id.hash(&mut hasher);
        bot.persona.hash(&mut hasher);
        bot.tools.hash(&mut hasher);
        bot.status.hash(&mut hasher);
        bot.updated_at.hash(&mut hasher);
    }
    let mut bots = db.list_bots().map_err(failure)?;
    bots.sort_by(|left, right| left.id.cmp(&right.id));
    for bot in bots {
        bot.id.hash(&mut hasher);
        bot.name.hash(&mut hasher);
        bot.status.hash(&mut hasher);
        bot.persona.hash(&mut hasher);
        bot.updated_at.hash(&mut hasher);
    }
    for key in [
        "agent.effort",
        crate::tool_router::SETTING_KEY,
        crate::tool_router::PRESELECT_KEY,
        crate::commands_settings::WORKING_DIR_KEY,
    ] {
        key.hash(&mut hasher);
        db.get_setting(key)
            .ok()
            .flatten()
            .unwrap_or_default()
            .hash(&mut hasher);
    }
    for variable in ["GLM_DISABLE_TOOL_ROUTER", "GLM_DISABLE_TOOL_PRESELECT"] {
        variable.hash(&mut hasher);
        std::env::var(variable)
            .unwrap_or_default()
            .hash(&mut hasher);
    }
    let cwd = db
        .get_setting(crate::commands_settings::WORKING_DIR_KEY)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    cwd.hash(&mut hasher);
    if let Some(directory) = cwd {
        for relative in [
            crate::project_instructions::GLM_RELATIVE_PATH,
            crate::project_instructions::ROOT_RELATIVE_PATH,
        ] {
            let path = std::path::Path::new(&directory).join(relative);
            relative.hash(&mut hasher);
            match std::fs::metadata(&path) {
                Ok(metadata) => {
                    metadata.len().hash(&mut hasher);
                    let modified = metadata
                        .modified()
                        .ok()
                        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|duration| duration.as_nanos() as i128)
                        .unwrap_or(0);
                    modified.hash(&mut hasher);
                }
                Err(_) => 0u64.hash(&mut hasher),
            }
        }
    }
    Ok(hasher.finish())
}

/// Prompt statique mis en cache par session et validé par empreinte.
fn static_system_prompt_cached(state: &AppState, session_id: &str) -> Result<String, String> {
    let fingerprint = static_prompt_fingerprint(&state.db, session_id)?;
    if let Ok(cache) = state.static_prompt_cache.lock() {
        if let Some((cached, prompt)) = cache.get(session_id) {
            if *cached == fingerprint {
                crate::state::CacheCounters::inc(&state.cache_counters.prompt_hits);
                return Ok((**prompt).clone());
            }
        }
    }
    crate::state::CacheCounters::inc(&state.cache_counters.prompt_misses);
    let prompt = build_static_system_prompt(&state.db, session_id)?;
    if let Ok(mut cache) = state.static_prompt_cache.lock() {
        if cache.len() >= 128 && !cache.contains_key(session_id) {
            cache.clear();
        }
        cache.insert(
            session_id.to_string(),
            (fingerprint, Arc::new(prompt.clone())),
        );
    }
    Ok(prompt)
}

/// Précharge le prompt statique d'une session dans le cache (démarrage).
pub(crate) fn prewarm_static_prompt(state: &AppState, session_id: &str) {
    let _ = static_system_prompt_cached(state, session_id);
}

/// Préfixe système stable : persona, consignes agentiques, instructions du
/// projet et rôles consultatifs. Rien de dynamique ici pour préserver le cache
/// de préfixe des providers.
fn build_static_system_prompt(db: &glm_memory::Db, session_id: &str) -> Result<String, String> {
    let session = db.require_session(session_id).map_err(failure)?;
    let bot = db.get_bot(&session.bot_id).map_err(failure)?;
    let mut prompt = bot
        .as_ref()
        .map(|bot| bot.persona.trim())
        .filter(|persona| !persona.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| DEFAULT_SYSTEM_PROMPT.to_string());
    append_agentic_prompt(db, &mut prompt);
    crate::project_instructions::append_to_prompt(db, &mut prompt);
    append_bot_consultation_prompt(db, &session, bot.as_ref(), &mut prompt);
    Ok(prompt)
}

/// Contexte dynamique d'une demande : mémoires, pièces jointes, RAG local et
/// compétences. Injecté dans le dernier message utilisateur, hors préfixe
/// système cacheable.
fn build_dynamic_context(
    db: &glm_memory::Db,
    session_id: &str,
    user_memories: &[UserMemory],
    auto_rag_block: Option<&str>,
) -> Result<String, String> {
    let session = db.require_session(session_id).map_err(failure)?;
    let bot = db.get_bot(&session.bot_id).map_err(failure)?;
    let mut context = String::new();
    if !user_memories.is_empty() {
        context.push_str(
            "## Mémoire persistante\nSouvenirs pertinents injectés comme contexte (mémoire projet, préférences utilisateur et leçons apprises). Utilise-les quand ils sont pertinents, sans les répéter inutilement :\n",
        );
        for memory in user_memories {
            let label = match memory.category.as_str() {
                "project" => "Projet",
                "correction" => "Leçon",
                _ => "Utilisateur",
            };
            context.push_str(&format!("- [{label}] {}\n", memory.content));
        }
        let ids: Vec<String> = user_memories
            .iter()
            .map(|memory| memory.id.clone())
            .collect();
        let _ = db.touch_user_memories(&ids);
    }

    let bot_memory_enabled = bot.as_ref().map(|bot| bot.memory_enabled).unwrap_or(true);
    let bot_allowed_skills = bot.as_ref().map(|bot| bot.skills.as_slice());
    let messages = db.list_messages(session_id).map_err(failure)?;
    if let Some(last_user) = messages.iter().rev().find(|message| message.role == "user") {
        if bot_memory_enabled {
            let memories = db
                .search_memories(&last_user.content, Some(&session.bot_id), 5)
                .unwrap_or_default();
            if !memories.is_empty() {
                context.push_str(
                    "\n## Mémoires acceptées\nUtilise-les seulement si elles sont pertinentes, sans les répéter inutilement :\n",
                );
                for memory in memories {
                    context.push_str("- ");
                    context.push_str(&memory.content);
                    context.push('\n');
                }
            }
        }

        let attachments = db.list_attachments(session_id).unwrap_or_default();
        if !attachments.is_empty() {
            context.push_str(
                "\n## Pièces jointes de la conversation\nCite le nom du fichier entre crochets, par exemple [rapport.pdf], quand tu t'appuies dessus :\n",
            );
            for attachment in attachments.iter().take(3) {
                let text = db.attachment_text(&attachment.id).unwrap_or_default();
                let excerpt = truncate_chars(&text, 1_500);
                if !excerpt.trim().is_empty() {
                    let raw = format!("### [{}]\n{}\n", attachment.name, excerpt);
                    let block = glm_tools::injection::wrap_untrusted(
                        &format!("pièce jointe [{}]", attachment.name),
                        &raw,
                    );
                    context.push_str(&format!("\n{block}\n"));
                }
            }
            let hits = db
                .search_attachment_chunks(&last_user.content, session_id, 4)
                .unwrap_or_default();
            if !hits.is_empty() {
                let mut raw = String::from("Extraits pertinents :\n");
                for hit in hits {
                    let excerpt = truncate_chars(&hit.content.replace('\n', " "), 500);
                    raw.push_str(&format!("- [{}] {}\n", hit.name, excerpt));
                }
                let block =
                    glm_tools::injection::wrap_untrusted("extraits de pièces jointes", &raw);
                context.push_str(&format!("\n{block}\n"));
            }
        }

        if crate::documents::injection_enabled(db) {
            let passages = crate::documents::prompt_passages(db, &last_user.content, 4);
            context.push_str(&crate::documents::prompt_block(&passages));
        }
        if let Some(block) = auto_rag_block {
            context.push_str(block);
        }

        let mut skill_bodies: Vec<(String, String)> = last_user
            .skills
            .iter()
            .filter(|skill| {
                bot_allowed_skills
                    .map(|allowed| glm_core::allowlist_allows(allowed, &skill.id))
                    .unwrap_or(true)
            })
            .map(|skill| (skill.name.clone(), skill.content.clone()))
            .collect();
        if skill_bodies.is_empty() && auto_skills_enabled(db) {
            skill_bodies =
                crate::skills::match_skills_allowed(&last_user.content, 2, bot_allowed_skills)
                    .into_iter()
                    .map(|entry| (entry.skill.name, entry.skill.content))
                    .collect();
        }
        if !skill_bodies.is_empty() {
            context.push_str(
                "\n## Compétences chargées pour cette demande\nApplique la méthodologie ci-dessous. Ce sont des instructions internes : ne les recopie pas, suis-les.\n",
            );
            for (name, content) in skill_bodies {
                context.push_str(&format!(
                    "\n### Compétence : {name}\n{}\n",
                    truncate_chars(&content, 4_000)
                ));
            }
        }
    }
    Ok(context)
}

/// Variante de test/legacy : prompt système complet (statique + dynamique).
#[cfg(test)]
fn build_system_prompt(
    db: &glm_memory::Db,
    session_id: &str,
    user_memories: &[UserMemory],
    auto_rag_block: Option<&str>,
) -> Result<String, String> {
    let static_prompt = build_static_system_prompt(db, session_id)?;
    let dynamic = build_dynamic_context(db, session_id, user_memories, auto_rag_block)?;
    if dynamic.trim().is_empty() {
        Ok(static_prompt)
    } else {
        Ok(format!("{static_prompt}\n\n{dynamic}"))
    }
}

/// Consignes d'efficacité agentique : utiliser directement les outils et
/// intégrations déjà disponibles, sans recherche ni configuration inutiles.
fn append_agentic_prompt(db: &glm_memory::Db, prompt: &mut String) {
    prompt.push_str(
        "\n\n## Efficacité agentique — agir vite et juste\n\
- Va droit au but : agis dès que tu as l'information nécessaire, sans narration intermédiaire ni recherche tant qu'un outil dédié peut répondre.\n\
- Priorité aux outils déjà disponibles : outils intégrés et outils MCP `mcp__<serveur>__<outil>` connectés avant le shell ou le web. N'essaie jamais de reconfigurer, réinstaller ou contourner un outil MCP déjà présent.\n\
- Regroupe dans un même tour les appels d'outils indépendants (recherches, lectures, plusieurs outils) pour gagner du temps ; décris un outil inconnu une seule fois via son schéma avant de l'appeler et ne devine jamais un nom de paramètre.\n\
- Ne perds pas des dizaines de commandes à explorer des binaires, registres ou fichiers de configuration : si une intégration est prise en charge, elle est déjà prête ; sinon, utilise le chemin standard ou signale la limite.\n\
- Le shell sandbox a son HOME dans le dossier de travail et ne voit pas le vrai dossier personnel : ne cherche pas à modifier les configs utilisateur ni glm.db par shell. Pour les fichiers utilisateur, utilise read_file/write_file ou les outils dédiés.\n",
    );
    if crate::tool_router::routing_enabled(db) {
        prompt.push_str(
            "- Tous les outils ne sont pas envoyés à chaque tour : le socle essentiel (lecture/édition, recherche, shell, web, RAG, mémoire, consultation de rôle) reste toujours exposé. Pour les autres capacités (sous-agents, missions, worktrees, navigateur/Playwright, Computer Use, images, OCR, MCP, connecteurs, compétences), appelle `search_tools` avec des mots-clés ou un nom exact (recherche hybride BM25 + embeddings sémantiques nomic-embed-text, repli local) ; les outils trouvés sont ajoutés au tour suivant. Ne conclus jamais qu'une capacité manque avant d'avoir cherché.\n",
        );
    }
    if crate::chat::Effort::load(db).allows_tool("run_mission") {
        prompt.push_str(
            "- Mission complexe (plusieurs étapes, rôles ou dépendances) : utilise d'abord `run_mission` (mission + acceptance, et `verify_command` si un test/build/lint déterministe existe) : le scheduler interne planifie, exécute en parallèle les tâches indépendantes dans leurs worktrees isolés, intègre les dépendances, reprend après redémarrage et vérifie. Suis la mission avec `mission_status` ou `wait_mission` ; si l'utilisateur attend le résultat, attends jusqu'au verdict final. Pour un contrôle manuel étape par étape, `plan_mission` + `spawn_subagent` (template = agent_id) + `verify_mission` restent disponibles.\n",
        );
    }
}

/// Première ligne lisible de la persona d'un bot, tronquée pour le catalogue.
fn bot_persona_summary(persona: &str) -> String {
    let line = persona
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let compact = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() > 130 {
        format!("{}…", compact.chars().take(129).collect::<String>())
    } else {
        compact
    }
}

/// Ajoute au prompt système la liste des rôles experts (Dots) consultables
/// rapidement via `consult_bot`. Aucune délégation automatique n'est imposée :
/// l'agent principal fait le travail directement et ne consulte que si utile.
fn append_bot_consultation_prompt(
    db: &glm_memory::Db,
    session: &glm_memory::Session,
    current_bot: Option<&glm_memory::Bot>,
    prompt: &mut String,
) {
    if !crate::chat::Effort::load(db).allows_tool("consult_bot") {
        return;
    }
    let allowed_for_bot = current_bot
        .map(|bot| crate::tools::tool_allowed_for_bot(bot, "consult_bot"))
        .unwrap_or(true);
    if !allowed_for_bot {
        return;
    }
    let Ok(bots) = db.list_bots() else {
        return;
    };
    let targets: Vec<glm_memory::Bot> = bots
        .into_iter()
        .filter(|bot| bot.id != session.bot_id && bot.status == "active")
        .collect();
    if targets.is_empty() {
        return;
    }
    prompt.push_str(
        "\n\n## Rôles experts (Dots) — consultation rapide facultative\n\
Tu travailles seul et tu exécutes directement la demande avec tes outils : ne délègue jamais une tâche complète et n'attends aucun sous-agent. Pour un point spécialisé ponctuel (choix technique, risque sécurité, formulation, SQL délicat), tu peux demander un avis court avec `consult_bot` (paramètres : `bot` = identifiant ou nom exact, `task` = question précise). `consult_bot` effectue un seul appel rapide au modèle actif, sans outils ni boucle. N'appelle que si l'avis apporte réellement quelque chose et ne consulte jamais plusieurs rôles pour la même question triviale.\n\
Rôles disponibles :\n",
    );
    for bot in targets {
        prompt.push_str(&format!(
            "- `{}` — {} : {}\n",
            bot.id,
            bot.name,
            bot_persona_summary(&bot.persona)
        ));
    }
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

/// Provider/modèle effectifs : le bot de la session est prioritaire sur la
/// sélection globale de l'interface (modèle et provider par bot).
fn bot_target(
    db: &glm_memory::Db,
    session_id: &str,
    provider_id: &str,
    model: &str,
) -> Result<(String, String), String> {
    let session = db.require_session(session_id).map_err(failure)?;
    let bot = db.get_bot(&session.bot_id).map_err(failure)?;
    let provider = bot
        .as_ref()
        .and_then(|bot| bot.provider_id.clone())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| provider_id.to_string());
    let model = bot
        .as_ref()
        .and_then(|bot| bot.model.clone())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| model.to_string());
    Ok(target_for_session(db, session_id, &provider, &model))
}

/// Fenêtre réellement disponible pour le provider ciblé. Pour Ollama, la
/// fenêtre native du modèle est plafonnée par le `num_ctx` configuré (défaut
/// 32 768) : annoncer 131 072 tokens alors que le client en envoie 32 768
/// ferait déborder le prompt. Les autres providers locaux sont plafonnés à
/// 32 768, faute de réglage de fenêtre dédié et parce que leur contexte est
/// souvent estimé par l'UI.
fn effective_context_length(
    db: &glm_memory::Db,
    provider_id: &str,
    context_length: Option<u32>,
) -> Option<u32> {
    let provider = db.get_provider(provider_id).ok().flatten();
    let is_ollama = provider
        .as_ref()
        .is_some_and(|provider| provider.protocol.eq_ignore_ascii_case("ollama"));
    if is_ollama {
        let configured = crate::commands_providers::ollama_num_ctx(db, provider_id)
            .unwrap_or(glm_llm::ollama::DEFAULT_NUM_CTX);
        return Some(context_length.map_or(configured, |native| native.min(configured)));
    }
    let is_local = provider
        .as_ref()
        .is_some_and(crate::commands_providers::is_local);
    if is_local {
        const LOCAL_CONTEXT_CAP: u32 = 32_768;
        return Some(
            context_length.map_or(LOCAL_CONTEXT_CAP, |native| native.min(LOCAL_CONTEXT_CAP)),
        );
    }
    context_length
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
        db,
        &stored,
        crate::commands_providers::ollama_num_ctx(db, &stored.id),
    )?;
    Ok(provider::build(&config))
}

/// Clés SQLite du plafond quotidien (montant en USD et interrupteur).
pub const BUDGET_DAILY_KEY: &str = "providers.budgetDaily";
pub const BUDGET_DAILY_ENABLED_KEY: &str = "providers.budgetDailyEnabled";

/// État du plafond quotidien : montant, dépense du jour (chat + flotte +
/// sous-agents) et niveau `disabled` / `ok` / `warning` (≥ 80 %) /
/// `exceeded` (≥ 100 %, y compris budget 0 = aucun envoi autorisé).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DailyBudgetStatus {
    pub enabled: bool,
    pub budget_usd: Option<f64>,
    pub spent_today_usd: f64,
    pub ratio: f64,
    pub level: String,
}

fn local_midnight_ms() -> i64 {
    chrono::Local::now()
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .map(|naive| {
            naive
                .and_local_timezone(chrono::Local)
                .single()
                .map(|datetime| datetime.timestamp_millis())
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

pub(crate) fn daily_budget_enabled(db: &glm_memory::Db) -> bool {
    db.get_setting(BUDGET_DAILY_ENABLED_KEY)
        .ok()
        .flatten()
        .map(|value| {
            !matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "false" | "0" | "off"
            )
        })
        .unwrap_or(true)
}

/// Montant du plafond quotidien en USD. Valeur absente/invalide : 5 $.
/// Un montant de 0 $ est valide et bloque tous les envois.
pub(crate) fn daily_budget_limit(db: &glm_memory::Db) -> f64 {
    db.get_setting(BUDGET_DAILY_KEY)
        .ok()
        .flatten()
        .and_then(|value| {
            value
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|amount| amount.is_finite() && *amount >= 0.0)
        })
        .unwrap_or(5.0)
}

/// Calcule l'état courant du plafond quotidien. Si l'interrupteur est
/// désactivé, le plafond est inactif (`level = "disabled"`) et les dépenses
/// restent suivies pour les coûts.
pub fn daily_budget_status(db: &glm_memory::Db) -> Result<DailyBudgetStatus, String> {
    let spent_today_usd = db
        .cost_since_all(local_midnight_ms())
        .map_err(|error| error.to_string())?;
    if !daily_budget_enabled(db) {
        return Ok(DailyBudgetStatus {
            enabled: false,
            budget_usd: None,
            spent_today_usd,
            ratio: 0.0,
            level: "disabled".into(),
        });
    }
    let budget = daily_budget_limit(db);
    let (ratio, level) = if budget <= 0.0 {
        (1.0, "exceeded")
    } else {
        let ratio = spent_today_usd / budget;
        let level = if ratio >= 1.0 {
            "exceeded"
        } else if ratio >= 0.8 {
            "warning"
        } else {
            "ok"
        };
        (ratio, level)
    };
    Ok(DailyBudgetStatus {
        enabled: true,
        budget_usd: Some(budget),
        spent_today_usd,
        ratio,
        level: level.into(),
    })
}

/// Vérifie le plafond quotidien avant une dépense. `force = true` le contourne.
pub(crate) fn ensure_budget(db: &glm_memory::Db, force: bool) -> Result<(), String> {
    if force {
        return Ok(());
    }
    let status = daily_budget_status(db)?;
    if status.level == "exceeded" {
        let budget = status.budget_usd.unwrap_or(0.0);
        let hint = if budget <= 0.0 {
            "Budget quotidien à 0 $ : aucun envoi autorisé. Augmentez le budget ou désactivez le plafond dans Réglages → Modèles & Providers."
        } else {
            "Ajustez le budget ou désactivez le plafond dans Réglages → Modèles & Providers."
        };
        return Err(format!(
            "Budget quotidien atteint ({:.2} $ / {:.2} $). {}",
            status.spent_today_usd, budget, hint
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
    allowed: Option<&[String]>,
) -> Vec<MessageSkill> {
    let matches = if !explicit_ids.is_empty() {
        crate::skills::skills_by_ids_allowed(explicit_ids, allowed)
    } else if auto_skills_enabled(db) {
        crate::skills::match_skills_allowed(content, 2, allowed)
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

/// Résumé glissant persisté d'une session (affiché replié dans le chat).
#[tauri::command(async)]
pub fn get_session_summary(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Option<String>, String> {
    state.db.get_session_summary(&session_id).map_err(failure)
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
pub fn session_set_pinned(
    state: State<'_, AppState>,
    session_id: String,
    pinned: bool,
) -> Result<Session, String> {
    state
        .db
        .set_session_pinned(&session_id, pinned)
        .map_err(failure)
}

#[tauri::command(async)]
pub fn session_set_archived(
    state: State<'_, AppState>,
    session_id: String,
    archived: bool,
) -> Result<Session, String> {
    state
        .db
        .set_session_archived(&session_id, archived)
        .map_err(failure)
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

/// Sources auto-RAG associées aux messages d'une session.
#[tauri::command(async)]
pub fn message_rag_sources(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<MessageRagSource>, String> {
    state
        .db
        .list_message_rag_sources(&session_id)
        .map_err(failure)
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

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn send_message(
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
    context_length: Option<u32>,
) -> Result<SendResult, String> {
    let state = state.inner().clone();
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
    let mut session = state.db.require_session(&session_id).map_err(failure)?;
    let (target_provider_id, target_model) =
        bot_target(&state.db, &session_id, &provider_id, &model)?;
    let context_length = effective_context_length(&state.db, &target_provider_id, context_length);
    let provider = crate::commands_providers::resolve_provider_cached(&state, &target_provider_id)?;

    if session.title == DEFAULT_SESSION_TITLE {
        let title = derive_title(&content);
        state
            .db
            .rename_session(&session_id, &title)
            .map_err(failure)?;
        session.title = title;
    }

    let bot = state.db.get_bot(&session.bot_id).map_err(failure)?;
    let allowed_skills = bot.as_ref().map(|bot| bot.skills.clone());
    let skill_selection = resolve_skill_selection(
        &state.db,
        &content,
        &skill_ids.unwrap_or_default(),
        allowed_skills.as_deref(),
    );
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

    let (mut conversation, injected_memories, rag_sources) =
        conversation_with_summary(&state, &session_id, context_length).await?;
    attach_images(&state.db, &session_id, &mut conversation)?;
    state.store_injected_memories(&session_id, injected_memories.clone());

    let assistant_message = append_assistant(&state.db, &session_id, &target_model)?;
    if !rag_sources.is_empty() {
        let _ = state
            .db
            .save_message_rag_sources(&assistant_message.id, &rag_sources);
    }
    start_generation(
        app,
        state.clone(),
        session_id.clone(),
        assistant_message.id.clone(),
        provider,
        target_provider_id,
        target_model,
        price_in,
        price_out,
        context_length,
        conversation,
    );

    Ok(SendResult {
        session,
        user_message,
        assistant_message,
        injected_memories,
        rag_sources,
    })
}

#[tauri::command(async)]
pub fn stop_generation(state: State<'_, AppState>, session_id: String) -> Result<(), String> {
    cancel_generation(&state, &session_id);
    Ok(())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn regenerate(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    message_id: String,
    model: String,
    provider_id: Option<String>,
    price_in: Option<f64>,
    price_out: Option<f64>,
    context_length: Option<u32>,
) -> Result<GenerationOutcome, String> {
    let state = state.inner().clone();
    let model = clean_model(&model)?;
    ensure_budget(&state.db, false)?;
    let provider_id = provider_id
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "ollama-local".to_string());
    let (target_provider_id, target_model) =
        bot_target(&state.db, &session_id, &provider_id, &model)?;
    let context_length = effective_context_length(&state.db, &target_provider_id, context_length);
    let provider = crate::commands_providers::resolve_provider_cached(&state, &target_provider_id)?;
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

    let (mut conversation, injected_memories, rag_sources) =
        conversation_with_summary(&state, &session_id, context_length).await?;
    attach_images(&state.db, &session_id, &mut conversation)?;
    state.store_injected_memories(&session_id, injected_memories.clone());
    let assistant = append_assistant(&state.db, &session_id, &target_model)?;
    if !rag_sources.is_empty() {
        let _ = state
            .db
            .save_message_rag_sources(&assistant.id, &rag_sources);
    }
    start_generation(
        app,
        state.clone(),
        session_id.clone(),
        assistant.id.clone(),
        provider,
        target_provider_id,
        target_model,
        price_in,
        price_out,
        context_length,
        conversation,
    );

    Ok(GenerationOutcome {
        session,
        messages: state.db.list_messages(&session_id).map_err(failure)?,
        injected_memories,
        rag_sources,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn resume_generation(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    message_id: String,
    model: String,
    provider_id: Option<String>,
    price_in: Option<f64>,
    price_out: Option<f64>,
    context_length: Option<u32>,
) -> Result<GenerationOutcome, String> {
    let state = state.inner().clone();
    let model = clean_model(&model)?;
    ensure_budget(&state.db, false)?;
    let provider_id = provider_id
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "ollama-local".to_string());
    let (target_provider_id, target_model) =
        bot_target(&state.db, &session_id, &provider_id, &model)?;
    let context_length = effective_context_length(&state.db, &target_provider_id, context_length);
    let provider = crate::commands_providers::resolve_provider_cached(&state, &target_provider_id)?;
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
    let (mut conversation, injected_memories, rag_sources) =
        conversation_with_summary(&state, &session_id, context_length).await?;
    conversation.push(glm_llm::Message::user(format!(
        "Reprise après checkpoint. Voici le résumé de l'exécution précédente :\n\n{}\n\n\
         Tu disposes d'un nouveau budget d'itérations. Continue la tâche à partir de la \
         prochaine étape indiquée, sans répéter ce qui est déjà fait.",
        target.content
    )));
    attach_images(&state.db, &session_id, &mut conversation)?;
    state.store_injected_memories(&session_id, injected_memories.clone());
    let assistant = append_assistant(&state.db, &session_id, &target_model)?;
    if !rag_sources.is_empty() {
        let _ = state
            .db
            .save_message_rag_sources(&assistant.id, &rag_sources);
    }
    start_generation(
        app,
        state.clone(),
        session_id.clone(),
        assistant.id.clone(),
        provider,
        target_provider_id,
        target_model,
        price_in,
        price_out,
        context_length,
        conversation,
    );

    Ok(GenerationOutcome {
        session,
        messages: state.db.list_messages(&session_id).map_err(failure)?,
        injected_memories,
        rag_sources,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn edit_message(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    message_id: String,
    content: String,
    model: String,
    provider_id: Option<String>,
    price_in: Option<f64>,
    price_out: Option<f64>,
    context_length: Option<u32>,
) -> Result<GenerationOutcome, String> {
    let state = state.inner().clone();
    let content = content.trim().to_string();
    if content.is_empty() {
        return Err("Le message est vide.".into());
    }
    if content.chars().count() > 32_000 {
        return Err("Message trop long (32 000 caractères maximum).".into());
    }
    let model = clean_model(&model)?;
    ensure_budget(&state.db, false)?;
    let provider_id = provider_id
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "ollama-local".to_string());
    let (target_provider_id, target_model) =
        bot_target(&state.db, &session_id, &provider_id, &model)?;
    let context_length = effective_context_length(&state.db, &target_provider_id, context_length);
    let provider = crate::commands_providers::resolve_provider_cached(&state, &target_provider_id)?;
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
    let bot = state.db.get_bot(&session.bot_id).map_err(failure)?;
    let allowed_skills = bot.as_ref().map(|bot| bot.skills.clone());
    let skill_selection =
        resolve_skill_selection(&state.db, &content, &[], allowed_skills.as_deref());
    state
        .db
        .set_message_skills(&message_id, &skill_selection)
        .map_err(failure)?;
    state
        .db
        .delete_messages_after(&session_id, target.seq)
        .map_err(failure)?;

    let (mut conversation, injected_memories, rag_sources) =
        conversation_with_summary(&state, &session_id, context_length).await?;
    attach_images(&state.db, &session_id, &mut conversation)?;
    state.store_injected_memories(&session_id, injected_memories.clone());
    let assistant = append_assistant(&state.db, &session_id, &target_model)?;
    if !rag_sources.is_empty() {
        let _ = state
            .db
            .save_message_rag_sources(&assistant.id, &rag_sources);
    }
    start_generation(
        app,
        state.clone(),
        session_id.clone(),
        assistant.id.clone(),
        provider,
        target_provider_id,
        target_model,
        price_in,
        price_out,
        context_length,
        conversation,
    );

    Ok(GenerationOutcome {
        session,
        messages: state.db.list_messages(&session_id).map_err(failure)?,
        injected_memories,
        rag_sources,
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

    if format == "zip" {
        return crate::conversation_archive::export_archive(&state.db, &session_id, &path);
    }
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
pub fn create_bot(state: State<'_, AppState>, input: BotInput) -> Result<Bot, String> {
    validate_bot_input(&state, &input)?;
    state.db.save_bot(&input).map_err(failure)
}

#[tauri::command(async)]
pub fn update_bot(state: State<'_, AppState>, input: BotInput) -> Result<Bot, String> {
    validate_bot_input(&state, &input)?;
    state.db.save_bot(&input).map_err(failure)
}

fn validate_bot_input(state: &AppState, input: &BotInput) -> Result<(), String> {
    if let Some(provider_id) = input
        .provider_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        state
            .db
            .require_provider(provider_id)
            .map_err(|_| format!("Provider inconnu : « {provider_id} »."))?;
    }
    Ok(())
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
pub fn restore_builtin_bots(state: State<'_, AppState>) -> Result<usize, String> {
    state.db.restore_builtin_bots().map_err(failure)
}

#[tauri::command(async)]
pub fn bot_duplicate(state: State<'_, AppState>, bot_id: String) -> Result<Bot, String> {
    let bot = state.db.require_bot(&bot_id).map_err(failure)?;
    let name = format!("{} (copie)", bot.name);
    state
        .db
        .save_bot(&BotInput {
            id: None,
            name,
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
        .map_err(failure)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotExport {
    pub format: String,
    pub version: u32,
    pub id: String,
    pub name: String,
    pub persona: String,
    pub avatar_seed: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub tools: Vec<String>,
    pub skills: Vec<String>,
    pub memory_enabled: bool,
    pub temperature: Option<f64>,
    pub max_tokens: Option<u32>,
    pub top_p: Option<f64>,
    pub voice_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotImportPreview {
    pub bot: BotExport,
    pub conflict_id: Option<String>,
    pub conflict_name: Option<String>,
}

impl BotExport {
    fn from_bot(bot: &Bot) -> Self {
        Self {
            format: "glm-bot".into(),
            version: 1,
            id: bot.id.clone(),
            name: bot.name.clone(),
            persona: bot.persona.clone(),
            avatar_seed: bot.avatar_seed.clone(),
            provider_id: bot.provider_id.clone(),
            model: bot.model.clone(),
            tools: bot.tools.clone(),
            skills: bot.skills.clone(),
            memory_enabled: bot.memory_enabled,
            temperature: bot.temperature,
            max_tokens: bot.max_tokens,
            top_p: bot.top_p,
            voice_id: bot.voice_id.clone(),
        }
    }
}

/// Export JSON d'un bot : persona, réglages et allowlists, SANS mémoire ni
/// token (aucun secret n'existe dans Bot).
#[tauri::command(async)]
pub fn bot_export(state: State<'_, AppState>, bot_id: String) -> Result<String, String> {
    let bot = state.db.require_bot(&bot_id).map_err(failure)?;
    serde_json::to_string_pretty(&BotExport::from_bot(&bot)).map_err(failure)
}

fn parse_bot_export(json: &str) -> Result<BotExport, String> {
    let export: BotExport =
        serde_json::from_str(json).map_err(|error| format!("Export de bot invalide : {error}"))?;
    if export.format != "glm-bot" || export.version != 1 {
        return Err("Format d'export de bot non reconnu (attendu glm-bot v1).".into());
    }
    if export.name.trim().is_empty() || export.persona.trim().is_empty() {
        return Err("Export de bot incomplet : nom ou persona vide.".into());
    }
    if let Some(value) = export.temperature {
        if !(0.0..=2.0).contains(&value) {
            return Err("Température hors limites (0–2).".into());
        }
    }
    if let Some(value) = export.top_p {
        if !(0.0..=1.0).contains(&value) {
            return Err("top_p hors limites (0–1).".into());
        }
    }
    if let Some(value) = export.max_tokens {
        if !(1..=200_000).contains(&value) {
            return Err("max_tokens hors limites (1–200 000).".into());
        }
    }
    Ok(export)
}

fn preview_bot_import_in(db: &glm_memory::Db, json: &str) -> Result<BotImportPreview, String> {
    let export = parse_bot_export(json)?;
    let conflict_id = db.get_bot(&export.id).map_err(failure)?.map(|bot| bot.id);
    let conflict_name = db
        .list_bots()
        .map_err(failure)?
        .into_iter()
        .find(|bot| bot.name.eq_ignore_ascii_case(export.name.trim()))
        .map(|bot| bot.id);
    Ok(BotImportPreview {
        bot: export,
        conflict_id,
        conflict_name,
    })
}

#[tauri::command(async)]
pub fn bot_import_preview(
    state: State<'_, AppState>,
    json: String,
) -> Result<BotImportPreview, String> {
    preview_bot_import_in(&state.db, &json)
}

/// Import contrôlé : `mode = "overwrite"` met à jour le bot de même id,
/// `"duplicate"` crée toujours un nouveau bot. Jamais d'écrasement silencieux.
fn import_bot_in(db: &glm_memory::Db, json: &str, mode: Option<String>) -> Result<Bot, String> {
    let export = parse_bot_export(json)?;
    let mode = mode.unwrap_or_else(|| "duplicate".into());
    let existing = db.get_bot(&export.id).map_err(failure)?;
    let input = if mode == "overwrite" && existing.is_some() {
        BotInput {
            id: Some(export.id.clone()),
            name: export.name.clone(),
            persona: export.persona.clone(),
            avatar_seed: Some(export.avatar_seed.clone()),
            model: export.model.clone(),
            provider_id: export.provider_id.clone(),
            tools: export.tools.clone(),
            skills: export.skills.clone(),
            memory_enabled: export.memory_enabled,
            temperature: export.temperature,
            max_tokens: export.max_tokens,
            top_p: export.top_p,
            voice_id: export.voice_id.clone(),
        }
    } else {
        let mut name = export.name.trim().to_string();
        if db
            .list_bots()
            .map_err(failure)?
            .iter()
            .any(|bot| bot.name.eq_ignore_ascii_case(&name))
        {
            name = format!("{name} (import)");
        }
        BotInput {
            id: None,
            name,
            persona: export.persona.clone(),
            avatar_seed: Some(export.avatar_seed.clone()),
            model: export.model.clone(),
            provider_id: export.provider_id.clone(),
            tools: export.tools.clone(),
            skills: export.skills.clone(),
            memory_enabled: export.memory_enabled,
            temperature: export.temperature,
            max_tokens: export.max_tokens,
            top_p: export.top_p,
            voice_id: export.voice_id.clone(),
        }
    };
    if let Some(provider_id) = input.provider_id.as_deref() {
        db.require_provider(provider_id)
            .map_err(|_| format!("Provider inconnu : « {provider_id} »."))?;
    }
    db.save_bot(&input).map_err(failure)
}

#[tauri::command(async)]
pub fn bot_import(
    state: State<'_, AppState>,
    json: String,
    mode: Option<String>,
) -> Result<Bot, String> {
    import_bot_in(&state.db, &json, mode)
}

#[tauri::command(async)]
pub fn bot_stats(state: State<'_, AppState>, bot_id: String) -> Result<BotStats, String> {
    state.db.bot_stats(&bot_id).map_err(failure)
}

#[tauri::command(async)]
pub fn bot_stats_list(state: State<'_, AppState>) -> Result<Vec<BotStats>, String> {
    state.db.bot_stats_list().map_err(failure)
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
pub fn bot_memories_list(
    state: State<'_, AppState>,
    bot_id: String,
    query: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<MemoryItem>, String> {
    let query = query.filter(|value| !value.trim().is_empty());
    state
        .db
        .list_bot_memories(&bot_id, query.as_deref(), limit.unwrap_or(100))
        .map_err(failure)
}

#[tauri::command(async)]
pub fn bot_memory_update(
    state: State<'_, AppState>,
    memory_id: String,
    content: String,
) -> Result<MemoryItem, String> {
    state
        .db
        .update_memory(&memory_id, &content)
        .map_err(failure)
}

#[tauri::command(async)]
pub fn bot_memory_toggle_pin(
    state: State<'_, AppState>,
    memory_id: String,
) -> Result<bool, String> {
    state.db.toggle_memory_pin(&memory_id).map_err(failure)
}

#[tauri::command(async)]
pub fn bot_memory_clear(state: State<'_, AppState>, bot_id: String) -> Result<usize, String> {
    state.db.clear_bot_memories(&bot_id).map_err(failure)
}

#[tauri::command(async)]
pub fn search_messages(
    state: State<'_, AppState>,
    query: String,
    limit: Option<u32>,
    session_id: Option<String>,
    since_ms: Option<i64>,
    until_ms: Option<i64>,
) -> Result<Vec<StoredMessage>, String> {
    state
        .db
        .search_messages_scoped(
            &query,
            limit.unwrap_or(20),
            session_id.as_deref(),
            since_ms,
            until_ms,
        )
        .map_err(failure)
}

/// Variante hybride (BM25 + rerank cosinus local), avec filtres session/date.
#[tauri::command(async)]
pub fn search_messages_hybrid(
    state: State<'_, AppState>,
    query: String,
    limit: Option<u32>,
    session_id: Option<String>,
    since_ms: Option<i64>,
    until_ms: Option<i64>,
) -> Result<Vec<StoredMessage>, String> {
    state
        .db
        .search_messages_hybrid_scoped(
            &query,
            limit.unwrap_or(20),
            session_id.as_deref(),
            since_ms,
            until_ms,
        )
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

static GPU_TOTAL_MIB_CACHE: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();

/// VRAM totale du premier GPU NVIDIA, mise en cache (sous-processus unique).
pub(crate) fn detected_gpu_total_mib() -> Option<u64> {
    *GPU_TOTAL_MIB_CACHE.get_or_init(|| {
        std::process::Command::new("nvidia-smi")
            .args([
                "--query-gpu=name,memory.total,memory.free",
                "--format=csv,noheader,nounits",
            ])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| parse_nvidia_smi(&String::from_utf8_lossy(&output.stdout)))
            .map(|gpu| gpu.total_mib)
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
mod tests;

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
                match scope.as_deref() {
                    Some(scope @ ("session" | "persistent")) => {
                        if crate::approvals::always_allow_enabled(&state) {
                            for tool_name in &pending.tool_names {
                                if crate::approvals::tool_blacklisted_by_name(&state, tool_name)
                                    || crate::approvals::is_connection_write(&state, tool_name)
                                {
                                    continue;
                                }
                                if let Err(error) =
                                    crate::approvals::store_approval(&state, tool_name, scope)
                                {
                                    eprintln!("approbation non enregistrée : {error}");
                                }
                            }
                        }
                    }
                    Some("workspace") => {
                        if let Some(root) = pending.workspace_root.as_deref() {
                            if let Err(error) = crate::approvals::store_workspace_approval(
                                &state,
                                &pending.session_id,
                                root,
                            ) {
                                eprintln!("approbation de dossier non enregistrée : {error}");
                            }
                        }
                    }
                    _ => {}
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
