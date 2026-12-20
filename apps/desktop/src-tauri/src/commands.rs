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
    db: &glm_memory::Db,
    session_id: &str,
    context_length: Option<u32>,
) -> Result<(Vec<LlmMessage>, Vec<UserMemory>, Vec<RagSource>), String> {
    let (prompt, injected, rag_sources) = system_prompt_async(db, session_id).await?;
    let summary = db.get_session_summary(session_id).map_err(failure)?;
    let margin = db
        .get_setting("agent.contextMargin")
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<u8>().ok())
        .unwrap_or(15)
        .min(50);
    let budget = PromptBudget::for_context_window(context_length, margin);
    Ok((
        build_conversation_with_summary(
            &prompt,
            summary.as_deref(),
            &history(db, session_id)?,
            budget,
        ),
        injected,
        rag_sources,
    ))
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

/// Construit le prompt système de génération et retourne aussi les souvenirs
/// injectés et les sources auto-RAG (pour les chips du composer et le message).
async fn system_prompt_async(
    db: &glm_memory::Db,
    session_id: &str,
) -> Result<(String, Vec<UserMemory>, Vec<RagSource>), String> {
    let memories = if should_inject_user_memory(db) {
        let query = last_user_content(db, session_id);
        crate::memory::recall_user_memories(db, &query, crate::memory::SEMANTIC_RECALL_LIMIT).await
    } else {
        Vec::new()
    };
    let (auto_rag_block, rag_sources) = if crate::documents::auto_rag_enabled(db) {
        let query = last_user_content(db, session_id);
        crate::documents::auto_rag_lookup(db, &query).await
    } else {
        (String::new(), Vec::new())
    };
    let auto_rag_opt = (!auto_rag_block.is_empty()).then_some(auto_rag_block.as_str());
    let prompt = build_system_prompt(db, session_id, &memories, auto_rag_opt)?;
    Ok((prompt, memories, rag_sources))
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

fn build_system_prompt(
    db: &glm_memory::Db,
    session_id: &str,
    user_memories: &[UserMemory],
    auto_rag_block: Option<&str>,
) -> Result<String, String> {
    let session = db.require_session(session_id).map_err(failure)?;
    let bot = db.get_bot(&session.bot_id).map_err(failure)?;
    let mut prompt = bot
        .as_ref()
        .map(|bot| bot.persona.trim())
        .filter(|persona| !persona.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| DEFAULT_SYSTEM_PROMPT.to_string());

    // Mémoire persistante de l'utilisateur (tous providers) : souvenirs
    // pertinents issus du rappel sémantique + FTS5 (RRF), ou repli prioritaire.
    if !user_memories.is_empty() {
        prompt.push_str(
            "\n\n## Mémoire persistante\nSouvenirs pertinents injectés comme contexte (mémoire projet, préférences utilisateur et leçons apprises). Utilise-les quand ils sont pertinents, sans les répéter inutilement :\n",
        );
        for memory in user_memories {
            let label = match memory.category.as_str() {
                "project" => "Projet",
                "correction" => "Leçon",
                _ => "Utilisateur",
            };
            prompt.push_str(&format!("- [{label}] {}\n", memory.content));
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
                prompt.push_str(
                    "\n\nMémoires que l'utilisateur a acceptées (utilise-les seulement si elles sont pertinentes, sans les répéter inutilement) :\n",
                );
                for memory in memories {
                    prompt.push_str("- ");
                    prompt.push_str(&memory.content);
                    prompt.push('\n');
                }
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
                    let raw = format!("### [{}]\n{}\n", attachment.name, excerpt);
                    let block = glm_tools::injection::wrap_untrusted(
                        &format!("pièce jointe [{}]", attachment.name),
                        &raw,
                    );
                    prompt.push_str(&format!("\n{block}\n"));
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
                prompt.push_str(&format!("\n{block}\n"));
            }
        }

        // Bibliothèque de documents : passages pertinents (option
        // `documents.inject`), avec citation fichier/page/section.
        if crate::documents::injection_enabled(db) {
            let passages = crate::documents::prompt_passages(db, &last_user.content, 4);
            prompt.push_str(&crate::documents::prompt_block(&passages));
        }
        if let Some(block) = auto_rag_block {
            prompt.push_str(block);
        }

        // Compétences : seuls les messages retenus (ou, pour les anciens
        // messages, une correspondance à la volée) injectent leur corps.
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
    // Efficacité agentique et suites déjà connectées : consignes récentes
    // pour éviter l'exploration inutile et les contournements manuels.
    append_agentic_prompt(db, &mut prompt);
    // Collaboration entre bots (Dots) : placée en fin de prompt pour rester
    // la consigne la plus récente avant la génération.
    append_bot_delegation_prompt(db, &session, bot.as_ref(), &mut prompt);
    Ok(prompt)
}

/// Consignes d'efficacité agentique : utiliser directement les outils et
/// intégrations déjà disponibles, sans recherche ni configuration inutiles.
fn append_agentic_prompt(db: &glm_memory::Db, prompt: &mut String) {
    prompt.push_str(
        "\n\n## Efficacité agentique — agir vite et juste\n\
- Va droit au but : agis dès que tu as l'information nécessaire, sans narration intermédiaire ni recherche tant qu'un outil dédié peut répondre.\n\
- Priorité aux outils déjà disponibles : outils intégrés et outils MCP `mcp__<serveur>__<outil>` connectés (dont la suite ArtCraft) avant le shell ou le web. N'essaie jamais de reconfigurer, réinstaller ou contourner un outil MCP déjà présent.\n\
- Regroupe dans un même tour les appels d'outils indépendants (recherches, lectures, plusieurs outils) pour gagner du temps ; décris un outil inconnu une seule fois via son schéma avant de l'appeler et ne devine jamais un nom de paramètre.\n\
- Ne perds pas des dizaines de commandes à explorer des binaires, registres ou fichiers de configuration : si une intégration est prise en charge, elle est déjà prête ; sinon, utilise le chemin standard ou signale la limite.\n\
- Le shell sandbox a son HOME dans le dossier de travail et ne voit pas le vrai dossier personnel : ne cherche pas à modifier les configs utilisateur ni glm.db par shell. Pour les fichiers utilisateur, utilise read_file/write_file ou les outils dédiés.\n",
    );
    if crate::tool_router::routing_enabled(db) {
        prompt.push_str(
            "- Tous les outils ne sont pas envoyés à chaque tour : le socle (fichiers, shell, web, RAG, mémoire, sous-agents, missions, worktrees) reste toujours exposé. Pour les autres capacités (navigateur/Playwright, Computer Use, images, OCR, MCP, connecteurs, compétences), appelle `search_tools` avec des mots-clés ou un nom exact ; les outils trouvés sont ajoutés au tour suivant. Ne conclus jamais qu'une capacité manque avant d'avoir cherché.\n",
        );
    }
    if crate::chat::Effort::load(db).allows_tool("run_mission") {
        prompt.push_str(
            "- Mission complexe (plusieurs étapes, rôles ou dépendances) : utilise d'abord `run_mission` (mission + acceptance, et `verify_command` si un test/build/lint déterministe existe) : le scheduler interne planifie, exécute chaque tâche dans des worktrees, intègre les dépendances, reprend après redémarrage et vérifie. Suis la mission avec `mission_status` ou `wait_mission` ; si l'utilisateur attend le résultat, attends jusqu'au verdict final. Pour un contrôle manuel étape par étape, `plan_mission` + `spawn_subagent` (template = agent_id) + `verify_mission` restent disponibles.\n",
        );
    }
    if !crate::artcraft_bridge::enabled(db) {
        return;
    }
    prompt.push_str(
        "\n### Suite ArtCraft déjà connectée\n\
Les applications ArtCraft (VectorCraft, WordCraft, PDFCraft, PhotoCraft, FilmCraft, SoundCraft, DeckCraft, GridCraft, DesignCraft, FigCraft, CADCraft, AniCraft, EffectCraft, LightCraft, MaterialCraft, TextureCraft, SolidCraft, NoteCraft, Craft Anything) sont accessibles directement via les outils `mcp__artcraft__craft_list_apps`, `mcp__artcraft__craft_find_tools`, `mcp__artcraft__craft_describe_tool` et `mcp__artcraft__craft_call_tool`.\n\
Si l'utilisateur demande de « connecter ArtCraft » ou d'utiliser ses outils : ne configure rien, ne lance pas `craft-ai-mcp` en shell, ne crée pas de scripts ni de registre `apps.json` et ne cherche pas les binaires. Appelle directement `mcp__artcraft__craft_find_tools` (app + query), puis `mcp__artcraft__craft_describe_tool` pour le schéma exact, puis `mcp__artcraft__craft_call_tool` avec des arguments conformes. Les fichiers produits sont dans le dossier `ArtCraftAgents/write` du dossier de travail et les fichiers à ouvrir dans `ArtCraftAgents/read`.\n",
    );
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

/// Ajoute au prompt système le catalogue des bots compagnons utilisables
/// comme sous-agents, avec la consigne de leur déléguer les volets adaptés.
fn append_bot_delegation_prompt(
    db: &glm_memory::Db,
    session: &glm_memory::Session,
    current_bot: Option<&glm_memory::Bot>,
    prompt: &mut String,
) {
    if !crate::chat::Effort::load(db).allows_tool("delegate_to_bot") {
        return;
    }
    let allowed_for_bot = current_bot
        .map(|bot| crate::tools::tool_allowed_for_bot(bot, "delegate_to_bot"))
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
        "\n\n## Collaboration Dots — règle prioritaire\n\
Tu travailles avec une équipe de bots compagnons (Dots) spécialisés. AVANT d'exécuter une demande toi-même, vérifie si un bot compagnon correspond à un volet de la tâche : si oui, tu DOIS le lancer comme sous-agent avec l'outil `delegate_to_bot` (paramètres : `bot` = identifiant ou nom exact, `task` = mission précise et autonome), puis récupérer son rapport avec `wait_subagent` (subagent_id fourni par delegate_to_bot) avant de poursuivre. Ne fais pas toi-même le travail spécialisé quand un bot adapté existe.\n\
Décompose les demandes en volets et lance plusieurs bots en parallèle quand c'est utile. Exemples : page web ou application → Designer (design), Rédacteur (textes), Coder (code) ; recherche ou veille → Researcher ; données ou SQL → Analyste de données / SQL ; sécurité → Sécurité ; infrastructure → DevOps ; pédagogie → Tuteur ; traduction → Traducteur ; planning → Chef de projet ; cadrage produit → Chef de produit. Pour une simple salutation, une question triviale ou une demande de conversation, réponds directement. Ne te délègue jamais à toi-même et ne prétends jamais qu'un bot a travaillé sans avoir récupéré son rapport. Après avoir lancé un bot, attends son rapport final avec `wait_subagent` : ne le relance que si son statut est `failed` ou si son rapport est réellement inutilisable, jamais pendant qu'il est encore en cours.\n\
Bots disponibles :\n",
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
    let provider = resolve_provider(&state.db, &target_provider_id)?;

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
        conversation_with_summary(&state.db, &session_id, context_length).await?;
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

    let (mut conversation, injected_memories, rag_sources) =
        conversation_with_summary(&state.db, &session_id, context_length).await?;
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
    let (mut conversation, injected_memories, rag_sources) =
        conversation_with_summary(&state.db, &session_id, context_length).await?;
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
        conversation_with_summary(&state.db, &session_id, context_length).await?;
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
    fn effective_context_length_caps_ollama_by_num_ctx_and_keeps_cloud_windows() {
        let db = Db::open_in_memory().expect("db");
        db.save_provider(
            Some("prov-ollama"),
            "Ollama",
            "ollama",
            "http://127.0.0.1:11434",
            true,
        )
        .expect("provider ollama");
        db.save_provider(
            Some("prov-cloud"),
            "Cloud",
            "openai",
            "https://api.example.com/v1",
            true,
        )
        .expect("provider cloud");
        db.save_provider(
            Some("prov-local"),
            "Local",
            "openai",
            "http://127.0.0.1:8080/v1",
            true,
        )
        .expect("provider local");

        assert_eq!(
            effective_context_length(&db, "prov-ollama", Some(131_072)),
            Some(glm_llm::ollama::DEFAULT_NUM_CTX)
        );
        assert_eq!(
            effective_context_length(&db, "prov-ollama", Some(8_192)),
            Some(8_192)
        );
        db.set_setting("ollama.numCtx.prov-ollama", "65536")
            .expect("num_ctx");
        assert_eq!(
            effective_context_length(&db, "prov-ollama", Some(131_072)),
            Some(65_536)
        );
        assert_eq!(
            effective_context_length(&db, "prov-cloud", Some(128_000)),
            Some(128_000)
        );
        assert_eq!(
            effective_context_length(&db, "prov-local", Some(128_000)),
            Some(32_768)
        );
        assert_eq!(
            effective_context_length(&db, "prov-local", None),
            Some(32_768)
        );
        assert_eq!(effective_context_length(&db, "prov-cloud", None), None);
    }

    #[test]
    fn bot_target_prefers_bot_provider_and_model() {
        let db = Db::open_in_memory().expect("db");
        db.save_provider(
            Some("prov-bot"),
            "Provider bot",
            "openai",
            "http://127.0.0.1:1/v1",
            true,
        )
        .expect("provider");
        let bot = db
            .save_bot(&glm_memory::BotInput {
                id: None,
                name: "Bot ciblé".into(),
                persona: "Test".into(),
                avatar_seed: None,
                model: Some("modele-bot".into()),
                provider_id: Some("prov-bot".into()),
                tools: vec![],
                skills: vec![],
                memory_enabled: true,
                temperature: Some(0.4),
                max_tokens: Some(128),
                top_p: Some(0.9),
                voice_id: None,
            })
            .expect("bot");
        let session = db.create_session("chat", None, &bot.id).expect("session");
        let target = bot_target(&db, &session.id, "ollama-local", "modele-global").expect("cible");
        assert_eq!(target, ("prov-bot".to_string(), "modele-bot".to_string()));
    }

    #[test]
    fn bot_memory_can_be_disabled_independently_of_user_memory() {
        let db = Db::open_in_memory().expect("db");
        db.add_memory("Secret du bot", "global", None, None)
            .expect("mémoire bot");
        db.user_memory_upsert("Préférence utilisateur", "preference", 3, "manual")
            .expect("mémoire utilisateur");
        let bot = db
            .save_bot(&glm_memory::BotInput {
                id: None,
                name: "Sans mémoire".into(),
                persona: "Persona test".into(),
                avatar_seed: None,
                model: None,
                provider_id: None,
                tools: vec![],
                skills: vec![],
                memory_enabled: false,
                temperature: None,
                max_tokens: None,
                top_p: None,
                voice_id: None,
            })
            .expect("bot");
        let session = db.create_session("chat", None, &bot.id).expect("session");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "Question sur le secret du bot",
            reasoning: None,
            model: None,
        })
        .expect("message");
        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(!prompt.contains("Secret du bot"));
        // La mémoire UTILISATEUR reste injectée : aucune fusion ni croisement.
        assert!(prompt.contains("Préférence utilisateur"));
    }

    #[test]
    fn bot_export_contains_no_secret_nor_memory() {
        let db = Db::open_in_memory().expect("db");
        db.save_provider(
            Some("prov-export"),
            "Provider export",
            "openai",
            "https://api.example.test/v1",
            true,
        )
        .expect("provider");
        let bot = db
            .save_bot(&glm_memory::BotInput {
                id: None,
                name: "Exportable".into(),
                persona: "Persona export".into(),
                avatar_seed: Some("export".into()),
                model: Some("modele-x".into()),
                provider_id: Some("prov-export".into()),
                tools: vec!["web_search".into()],
                skills: vec!["revue-code".into()],
                memory_enabled: false,
                temperature: Some(0.2),
                max_tokens: Some(99),
                top_p: Some(0.7),
                voice_id: Some("/tmp/voice.onnx".into()),
            })
            .expect("bot");
        db.add_memory("Mémoire privée du bot", "bot", Some(&bot.id), None)
            .expect("mémoire");
        let export = BotExport::from_bot(&bot);
        let json = serde_json::to_string(&export).expect("json");
        for forbidden in [
            "apiKey",
            "api_key",
            "bearer",
            "sk-",
            "secret",
            "Mémoire privée",
        ] {
            assert!(
                !json.to_lowercase().contains(&forbidden.to_lowercase()),
                "export contient {forbidden}: {json}"
            );
        }
        let parsed = parse_bot_export(&json).expect("parse");
        assert_eq!(parsed.name, "Exportable");
        assert_eq!(parsed.provider_id.as_deref(), Some("prov-export"));
        assert_eq!(parsed.model.as_deref(), Some("modele-x"));
        assert_eq!(parsed.tools, vec!["web_search"]);
        assert_eq!(parsed.skills, vec!["revue-code"]);
        assert_eq!(parsed.temperature, Some(0.2));
        assert!(parse_bot_export("{\"format\":\"autre\"}").is_err());
    }

    #[test]
    fn prompt_agentique_annonce_artcraft_sans_configuration() {
        let db = glm_memory::Db::open_in_memory().expect("db");
        let session = db.create_session("Test", None, "glm").expect("session");
        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(prompt.contains("Efficacité agentique"));
        assert!(prompt.contains("HOME dans le dossier de travail"));
        assert!(prompt.contains("plan_mission"));
        assert!(prompt.contains("verify_mission"));
        assert!(prompt.contains("run_mission"));
        assert!(prompt.contains("mission_status"));
        assert!(prompt.contains("wait_mission"));
        assert!(prompt.contains("search_tools"));
        db.set_setting("agent.toolRouting", "false")
            .expect("routage désactivé");
        let prompt = system_prompt(&db, &session.id).expect("prompt sans routage");
        assert!(!prompt.contains("search_tools"));
        db.set_setting("agent.toolRouting", "true")
            .expect("routage réactivé");
        db.set_setting("agent.effort", "low").expect("effort");
        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(!prompt.contains("plan_mission"));
        assert!(!prompt.contains("verify_mission"));
        assert!(!prompt.contains("run_mission"));
        assert!(!prompt.contains("mission_status"));
        assert!(!prompt.contains("wait_mission"));
        assert!(!prompt.contains("Suite ArtCraft déjà connectée"));

        let env = std::collections::BTreeMap::new();
        db.save_mcp_server(
            Some(crate::artcraft_bridge::SERVER_ID),
            crate::artcraft_bridge::SERVER_NAME,
            "/usr/bin/craft-ai-mcp",
            &["--stdio".to_string()],
            &env,
            "stdio",
            true,
        )
        .expect("serveur artcraft");
        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(prompt.contains("Suite ArtCraft déjà connectée"));
        assert!(prompt.contains("mcp__artcraft__craft_find_tools"));
        assert!(prompt.contains("ne configure rien"));
    }

    #[test]
    fn prompt_liste_les_bots_compagnons_pour_delegation() {
        let db = glm_memory::Db::open_in_memory().expect("db");
        let session = db.create_session("Test", None, "glm").expect("session");
        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(prompt.contains("Collaboration Dots — règle prioritaire"));
        assert!(prompt.contains("tu DOIS le lancer comme sous-agent"));
        assert!(prompt.contains("delegate_to_bot"));
        assert!(prompt.contains("`sql` — SQL"));
        assert!(prompt.contains("`analyste-donnees` — Analyste de données"));
        assert!(!prompt.contains("`glm` — GLM"));

        // Effort faible : délégation masquée comme les sous-agents.
        db.set_setting("agent.effort", "low").expect("effort");
        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(!prompt.contains("Collaboration Dots — règle prioritaire"));
        assert!(!prompt.contains("delegate_to_bot"));
        db.set_setting("agent.effort", "medium").expect("effort");

        // Un bot dont l'allowlist exclut l'outil ne reçoit pas la consigne.
        let restricted = db
            .save_bot(&glm_memory::BotInput {
                id: None,
                name: "Restreint".into(),
                persona: "Bot restreint.".into(),
                avatar_seed: None,
                model: None,
                provider_id: None,
                tools: vec!["read_file".into()],
                skills: vec![],
                memory_enabled: true,
                temperature: None,
                max_tokens: None,
                top_p: None,
                voice_id: None,
            })
            .expect("bot");
        let restricted_session = db
            .create_session("Test restreint", None, &restricted.id)
            .expect("session");
        let prompt = system_prompt(&db, &restricted_session.id).expect("prompt");
        assert!(!prompt.contains("Collaboration Dots — règle prioritaire"));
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

        // Toggle de rappel sémantique désactivé : zéro injection, même si
        // l'injection globale est réactivée.
        db.set_setting("memory.inject", "true").expect("réglage");
        db.set_setting("memory.semanticRecall", "false")
            .expect("réglage sémantique");
        let prompt = system_prompt(&db, &session.id).expect("prompt");
        assert!(!prompt.contains("## Mémoire"));
        assert!(!prompt.contains("réponses en français"));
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
        assert!(prompt.contains("CONTENU NON FIABLE"));
    }

    #[test]
    fn auto_rag_block_is_injected_only_when_present() {
        let db = glm_memory::Db::open_in_memory().expect("db");
        let session = db.create_session("auto-rag", None, "glm").expect("session");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "Question sur les documents",
            reasoning: None,
            model: None,
        })
        .expect("message");
        let without = build_system_prompt(&db, &session.id, &[], None).expect("prompt");
        assert!(!without.contains("Passage auto-RAG"));
        let block = glm_tools::injection::wrap_untrusted(
            "bibliothèque de documents (auto-RAG)",
            "Passage auto-RAG sur le sujet",
        );
        let with = build_system_prompt(&db, &session.id, &[], Some(&block)).expect("prompt");
        assert!(with.contains("Passage auto-RAG sur le sujet"));
        assert!(with.contains("CONTENU NON FIABLE"));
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

    /// Preuve réelle Jalon 1 (a→h) contre une copie de la base v19 et un
    /// provider OpenAI-compatible local (proxy journalisant modèle/outils/
    /// paramètres, relayé vers un vrai modèle DeepSeek).
    ///
    /// `GLM_PROOF_DB=/tmp/.../proof.db GLM_PROOF_LOG=/tmp/.../proxy.jsonl \
    ///  cargo test -p glm-desktop manual_bot_library_real_proof -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "preuve réelle : fournir GLM_PROOF_DB, GLM_PROOF_LOG et le provider proof-bot-provider"]
    async fn manual_bot_library_real_proof() {
        use glm_llm::{ChatEvent, Message};
        let Ok(db_path) = std::env::var("GLM_PROOF_DB") else {
            eprintln!("GLM_PROOF_DB absent : preuve ignorée.");
            return;
        };
        let log_path = std::env::var("GLM_PROOF_LOG").expect("GLM_PROOF_LOG");
        let model = std::env::var("GLM_PROOF_MODEL")
            .unwrap_or_else(|_| "deepseek/deepseek-chat".to_string());
        let provider_id = std::env::var("GLM_PROOF_PROVIDER")
            .unwrap_or_else(|_| "proof-bot-provider".to_string());
        // XDG isolé pour les compétences intégrées de la preuve.
        let xdg = std::env::temp_dir().join("glm-proof-xdg");
        let _ = std::fs::remove_dir_all(&xdg);
        std::fs::create_dir_all(&xdg).expect("xdg");
        std::env::set_var("XDG_DATA_HOME", &xdg);

        let state = AppState::new(Db::open(&db_path).expect("copie base réelle migrée"));
        let db = Db::open(&db_path).expect("connexion preuve");
        assert_eq!(
            db.schema_version().expect("version"),
            glm_memory::SCHEMA_VERSION
        );
        eprintln!(
            "PREUVE migration: version={} bots={}",
            db.schema_version().expect("v"),
            db.list_bots().expect("bots").len()
        );
        assert_eq!(db.list_bots().expect("bots").len(), 18);

        // 18 prédéfinis + restauration non destructive.
        db.delete_bot("tuteur").expect("suppression prédéfinie");
        assert_eq!(db.list_bots().expect("bots").len(), 17);
        let mut brainstorm = db.require_bot("brainstorm").expect("brainstorm");
        brainstorm.persona = "Persona personnalisée conservée.".into();
        db.save_bot(&glm_memory::BotInput {
            id: Some(brainstorm.id.clone()),
            name: brainstorm.name.clone(),
            persona: brainstorm.persona.clone(),
            avatar_seed: Some(brainstorm.avatar_seed.clone()),
            model: brainstorm.model.clone(),
            provider_id: brainstorm.provider_id.clone(),
            tools: brainstorm.tools.clone(),
            skills: brainstorm.skills.clone(),
            memory_enabled: brainstorm.memory_enabled,
            temperature: brainstorm.temperature,
            max_tokens: brainstorm.max_tokens,
            top_p: brainstorm.top_p,
            voice_id: brainstorm.voice_id.clone(),
        })
        .expect("modif brainstorm");
        let restored = db.restore_builtin_bots().expect("restauration");
        assert_eq!(restored, 1);
        assert_eq!(db.list_bots().expect("bots").len(), 18);
        assert_eq!(
            db.require_bot("brainstorm").expect("brainstorm").persona,
            "Persona personnalisée conservée."
        );
        eprintln!("PREUVE presets: 18 bots, 1 restauré, modification utilisateur conservée");

        // Provider local de preuve + clé temporaire au trousseau.
        db.save_provider(
            Some(&provider_id),
            "Preuve locale",
            "openai",
            "http://127.0.0.1:8897/v1",
            true,
        )
        .expect("provider preuve");
        db.set_setting("integrations.searxngUrl", "http://127.0.0.1:8896")
            .expect("searx");
        db.set_setting("memory.autoExtract", "false")
            .expect("auto extract");
        db.set_setting("skills.autoMatch", "true")
            .expect("skills auto");
        crate::skills::seed_builtin_skills().expect("skills");

        let deepseek_bot = db
            .save_bot(&glm_memory::BotInput {
                id: None,
                name: "Preuve DeepSeek".into(),
                persona: "Tu es un assistant de preuve concis. Réponds en français.".into(),
                avatar_seed: Some("preuve-deepseek".into()),
                model: Some(model.clone()),
                provider_id: Some(provider_id.clone()),
                tools: vec!["web_search".into()],
                skills: vec!["revue-code".into()],
                memory_enabled: true,
                temperature: Some(0.25),
                max_tokens: Some(64),
                top_p: Some(0.75),
                voice_id: Some("/tmp/opencode/bots-mission/voix-preuve.onnx".into()),
            })
            .expect("bot deepseek");

        // (a) + (g) appel réel via le provider, modèle précis et params transmis.
        let provider = resolve_provider(&db, &provider_id).expect("provider");
        let registry: Vec<_> = crate::tools::definitions(&state)
            .into_iter()
            .filter(|spec| crate::tools::tool_allowed_for_bot(&deepseek_bot, &spec.definition.name))
            .collect();
        let tool_names: Vec<String> = registry
            .iter()
            .map(|spec| spec.definition.name.clone())
            .collect();
        assert!(tool_names.contains(&"web_search".to_string()));
        assert!(tool_names.contains(&"skill__revue-code".to_string()));
        assert!(!tool_names.contains(&"write_file".to_string()));
        assert!(!tool_names
            .iter()
            .any(|name| name == "skill__traduction-pro"));
        let sampling = crate::chat::sampling_for_bot(Some(&deepseek_bot));
        let messages = vec![
            Message::system("Réponds uniquement par le mot OK.".to_string()),
            Message::user("Dis OK."),
        ];
        let cancel = tokio_util::sync::CancellationToken::new();
        let mut rx = provider
            .chat_with_options(
                &model,
                messages.clone(),
                registry
                    .iter()
                    .map(|spec| spec.definition.clone())
                    .collect(),
                sampling,
                cancel,
            )
            .await
            .expect("appel réel DeepSeek");
        let mut answer = String::new();
        let mut calls = Vec::new();
        while let Some(event) = rx.recv().await {
            match event {
                ChatEvent::Token { delta } => answer.push_str(&delta),
                ChatEvent::ToolCall {
                    id,
                    name,
                    arguments,
                } => calls.push((id, name, arguments)),
                ChatEvent::Error { message } => panic!("erreur provider: {message}"),
                ChatEvent::Done { .. } => break,
                _ => {}
            }
        }
        assert!(!answer.trim().is_empty(), "réponse vide");
        eprintln!("PREUVE (a) modèle={model} réponse={:?}", answer.trim());
        let log = std::fs::read_to_string(&log_path).expect("journal proxy");
        let records: Vec<serde_json::Value> = log
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        let last = records.last().expect("requête journalisée");
        assert_eq!(last["model"], serde_json::json!(model));
        assert_eq!(last["temperature"], serde_json::json!(0.25));
        assert_eq!(last["top_p"], serde_json::json!(0.75));
        assert_eq!(last["max_tokens"], serde_json::json!(64));
        let sent_tools: Vec<String> = last["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        assert!(sent_tools.contains(&"web_search".to_string()));
        assert!(sent_tools.contains(&"skill__revue-code".to_string()));
        assert!(!sent_tools
            .iter()
            .any(|name| name == "skill__traduction-pro"));
        eprintln!("PREUVE (a/g) requête HTTP: model={} temperature={} top_p={} max_tokens={} outils_web={} skill_revue={}", last["model"], last["temperature"], last["top_p"], last["max_tokens"], sent_tools.contains(&"web_search".to_string()), sent_tools.contains(&"skill__revue-code".to_string()));

        // (b) web_search activé : définition envoyée + exécution réelle via tools::execute.
        let web_spec = registry
            .iter()
            .find(|spec| spec.definition.name == "web_search")
            .expect("web_search")
            .clone();
        let web_output = crate::tools::execute(
            &state,
            &web_spec,
            &serde_json::json!({"query": "GLM Desktop botothèque preuve", "count": 2}),
        )
        .await
        .expect("web_search");
        assert!(
            web_output.contains("source deepseek")
                || web_output.contains("Résultat local de preuve"),
            "sortie web_search inattendue: {web_output}"
        );
        eprintln!(
            "PREUVE (b) web_search activé: outil exposé et exécuté -> {}",
            web_output.lines().take(3).collect::<Vec<_>>().join(" | ")
        );

        // (b) web_search désactivé : bot tools=read_file uniquement, appel réel sans web_search.
        let no_web = db
            .save_bot(&glm_memory::BotInput {
                id: None,
                name: "Preuve sans web".into(),
                persona: "Réponds par OK.".into(),
                avatar_seed: None,
                model: Some(model.clone()),
                provider_id: Some(provider_id.clone()),
                tools: vec!["read_file".into()],
                skills: vec!["__none__".into()],
                memory_enabled: false,
                temperature: None,
                max_tokens: Some(16),
                top_p: None,
                voice_id: None,
            })
            .expect("bot sans web");
        let registry_no_web: Vec<_> = crate::tools::definitions(&state)
            .into_iter()
            .filter(|spec| crate::tools::tool_allowed_for_bot(&no_web, &spec.definition.name))
            .collect();
        let names_no_web: Vec<String> = registry_no_web
            .iter()
            .map(|spec| spec.definition.name.clone())
            .collect();
        assert!(!names_no_web.contains(&"web_search".to_string()));
        assert!(!names_no_web.iter().any(|name| name.starts_with("skill__")));
        let mut rx = provider
            .chat_with_options(
                &model,
                messages.clone(),
                registry_no_web
                    .iter()
                    .map(|spec| spec.definition.clone())
                    .collect(),
                crate::chat::sampling_for_bot(Some(&no_web)),
                tokio_util::sync::CancellationToken::new(),
            )
            .await
            .expect("appel sans web");
        let mut answer_no_web = String::new();
        while let Some(event) = rx.recv().await {
            match event {
                ChatEvent::Token { delta } => answer_no_web.push_str(&delta),
                ChatEvent::Done { .. } => break,
                ChatEvent::Error { message } => panic!("{message}"),
                _ => {}
            }
        }
        assert!(!answer_no_web.trim().is_empty());
        let log = std::fs::read_to_string(&log_path).expect("journal proxy");
        let records: Vec<serde_json::Value> = log
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        let last = records.last().expect("dernière requête");
        let sent_no_web: Vec<String> = last["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        assert!(!sent_no_web.contains(&"web_search".to_string()));
        assert_eq!(
            sent_no_web,
            vec!["read_file".to_string()],
            "outils inattendus"
        );
        eprintln!(
            "PREUVE (b) web_search désactivé: requête modèle={} outils_envoyés={:?} réponse={:?}",
            last["model"],
            sent_no_web,
            answer_no_web.trim()
        );

        // (c) allowlist skills : auto-match limité à revue-code même si la requête évoque sécurité/traduction.
        let skill_session = db
            .create_session("Preuve skills", None, &deepseek_bot.id)
            .expect("session skills");
        let user_skill = db
            .append_message(NewMessage {
                session_id: &skill_session.id,
                role: "user",
                content: "Fais une revue de code et une revue de securite, puis traduis le tout.",
                reasoning: None,
                model: None,
            })
            .expect("message skills");
        let selected =
            resolve_skill_selection(&db, &user_skill.content, &[], Some(&deepseek_bot.skills));
        assert!(!selected.is_empty());
        assert!(
            selected.iter().all(|entry| entry.id == "revue-code"),
            "skills retenus: {:?}",
            selected.iter().map(|e| e.id.clone()).collect::<Vec<_>>()
        );
        let prompt_skill = system_prompt(&db, &skill_session.id).expect("prompt skills");
        assert!(prompt_skill.contains("Compétences chargées pour cette demande"));
        assert!(!prompt_skill.contains("#### Compétence : Revue de sécurité"));
        eprintln!("PREUVE (c) allowlist skills: retenus={:?} (sur requête revue-code + securite + traduction)", selected.iter().map(|entry| entry.id.clone()).collect::<Vec<_>>());

        // (d) mémoire du bot : présente, puis oubliée après clear ; mémoire user intacte.
        let memory_bot = db.require_bot(&deepseek_bot.id).expect("bot");
        db.add_memory(
            "Le chat de preuve s'appelle Pixel.",
            "bot",
            Some(&memory_bot.id),
            None,
        )
        .expect("mémoire bot");
        db.user_memory_upsert(
            "L'utilisateur préfère les réponses courtes.",
            "preference",
            4,
            "manual",
        )
        .expect("mémoire user");
        let mem_session = db
            .create_session("Preuve mémoire", None, &memory_bot.id)
            .expect("session mémoire");
        db.append_message(NewMessage {
            session_id: &mem_session.id,
            role: "user",
            content: "Comment s'appelle le chat de preuve ?",
            reasoning: None,
            model: None,
        })
        .expect("msg mémoire");
        let prompt_before = system_prompt(&db, &mem_session.id).expect("prompt avant");
        assert!(prompt_before.contains("Pixel"));
        let mut rx = provider.chat_with_options(&model, vec![Message::system(prompt_before.clone()), Message::user("Comment s'appelle le chat de preuve ? Réponds uniquement par le nom si tu le sais, sinon 'je ne sais pas'.")], vec![], glm_llm::SamplingOptions { temperature: Some(0.0), max_tokens: Some(20), ..Default::default() }, tokio_util::sync::CancellationToken::new()).await.expect("appel mémoire");
        let mut before_answer = String::new();
        while let Some(event) = rx.recv().await {
            match event {
                ChatEvent::Token { delta } => before_answer.push_str(&delta),
                ChatEvent::Done { .. } => break,
                ChatEvent::Error { message } => panic!("{message}"),
                _ => {}
            }
        }
        assert!(
            before_answer.contains("Pixel"),
            "réponse avant clear: {before_answer}"
        );
        let cleared = db
            .clear_bot_memories(&memory_bot.id)
            .expect("clear mémoire bot");
        assert_eq!(cleared, 1);
        let prompt_after = system_prompt(&db, &mem_session.id).expect("prompt après");
        assert!(!prompt_after.contains("Pixel"));
        assert!(
            prompt_after.contains("réponses courtes"),
            "mémoire utilisateur altérée"
        );
        let mut rx = provider.chat_with_options(&model, vec![Message::system(prompt_after), Message::user("Comment s'appelle le chat de preuve ? Réponds uniquement par le nom si tu le sais, sinon 'je ne sais pas'.")], vec![], glm_llm::SamplingOptions { temperature: Some(0.0), max_tokens: Some(20), ..Default::default() }, tokio_util::sync::CancellationToken::new()).await.expect("appel mémoire après");
        let mut after_answer = String::new();
        while let Some(event) = rx.recv().await {
            match event {
                ChatEvent::Token { delta } => after_answer.push_str(&delta),
                ChatEvent::Done { .. } => break,
                ChatEvent::Error { message } => panic!("{message}"),
                _ => {}
            }
        }
        assert!(
            !after_answer.contains("Pixel"),
            "réponse après clear: {after_answer}"
        );
        eprintln!(
            "PREUVE (d) mémoire bot: avant={:?} après clear={:?} (mémoire utilisateur conservée)",
            before_answer.trim(),
            after_answer.trim()
        );

        // (e) export/import round-trip sans secret ni mémoire.
        db.add_memory(
            "Secret de mémoire qui ne doit jamais sortir.",
            "bot",
            Some(&deepseek_bot.id),
            None,
        )
        .expect("mémoire privée");
        let export = BotExport::from_bot(&db.require_bot(&deepseek_bot.id).expect("bot"));
        let json = serde_json::to_string_pretty(&export).expect("json export");
        for forbidden in [
            "Secret de mémoire",
            "proof-temp-key",
            "Authorization",
            "apiKey",
        ] {
            assert!(!json.contains(forbidden), "export contient {forbidden}");
        }
        let preview = preview_bot_import_in(&db, &json).expect("preview");
        assert_eq!(
            preview.conflict_id.as_deref(),
            Some(deepseek_bot.id.as_str())
        );
        let copy = import_bot_in(&db, &json, Some("duplicate".into())).expect("import duplicate");
        assert_ne!(copy.id, deepseek_bot.id);
        assert_eq!(copy.provider_id.as_deref(), Some(provider_id.as_str()));
        assert_eq!(copy.model.as_deref(), Some(model.as_str()));
        assert_eq!(copy.tools, vec!["web_search"]);
        assert_eq!(copy.skills, vec!["revue-code"]);
        assert_eq!(copy.temperature, Some(0.25));
        assert_eq!(copy.max_tokens, Some(64));
        assert_eq!(copy.top_p, Some(0.75));
        assert_eq!(
            copy.voice_id.as_deref(),
            Some("/tmp/opencode/bots-mission/voix-preuve.onnx")
        );
        assert!(db
            .list_bot_memories(&copy.id, None, 20)
            .expect("mem copy")
            .is_empty());
        let overwritten =
            import_bot_in(&db, &json, Some("overwrite".into())).expect("import overwrite");
        assert_eq!(overwritten.id, deepseek_bot.id);
        assert_eq!(overwritten.persona, deepseek_bot.persona);
        eprintln!("PREUVE (e) export/import: conflit_id={:?}, copie={} (mêmes réglages, 0 mémoire), écrasement explicite OK", preview.conflict_id, copy.name);

        // Stats par bot.
        let stat_session = db
            .create_session("Stats", Some(&model), &deepseek_bot.id)
            .expect("session stats");
        let msg = db
            .append_message(NewMessage {
                session_id: &stat_session.id,
                role: "assistant",
                content: "ok",
                reasoning: None,
                model: Some(&model),
            })
            .expect("msg stats");
        db.set_message_usage(&msg.id, Some(&provider_id), Some(0.01), Some(100), Some(20))
            .expect("usage");
        let stats = db.bot_stats(&deepseek_bot.id).expect("stats");
        assert!(stats.messages >= 1);
        assert!((stats.cost_usd - 0.01).abs() < 1e-9 || stats.cost_usd > 0.0);
        eprintln!(
            "PREUVE stats bot: messages={} tokens_in={} tokens_out={} cout_usd={:.4}",
            stats.messages, stats.tokens_in, stats.tokens_out, stats.cost_usd
        );

        // (h) persistance après redémarrage (fermeture/réouverture SQLite).
        drop(state);
        drop(db);
        let reopened = Db::open(&db_path).expect("réouverture");
        assert_eq!(
            reopened.schema_version().expect("v"),
            glm_memory::SCHEMA_VERSION
        );
        let persisted = reopened
            .require_bot(&deepseek_bot.id)
            .expect("bot persisté");
        assert_eq!(persisted.model.as_deref(), Some(model.as_str()));
        assert_eq!(persisted.provider_id.as_deref(), Some(provider_id.as_str()));
        assert_eq!(persisted.temperature, Some(0.25));
        assert_eq!(persisted.tools, vec!["web_search"]);
        let persisted_memories = reopened
            .list_bot_memories(&deepseek_bot.id, None, 20)
            .expect("mémoire");
        assert_eq!(persisted_memories.len(), 1);
        assert!(persisted_memories[0].content.contains("Secret de mémoire"));
        assert!(
            reopened
                .require_bot("brainstorm")
                .expect("brainstorm")
                .persona
                .contains("conservée")
                || reopened
                    .require_bot("brainstorm")
                    .expect("brainstorm")
                    .persona
                    .contains("GLM")
        );
        eprintln!(
            "PREUVE (h) redémarrage: version={} bot persisté provider={} modèle={}",
            reopened.schema_version().expect("v"),
            persisted.provider_id.unwrap_or_default(),
            persisted.model.unwrap_or_default()
        );
    }

    #[test]
    fn daily_budget_zero_blocks_and_toggle_disables_the_cap() {
        let db = glm_memory::Db::open_in_memory().expect("db");
        let status = daily_budget_status(&db).expect("statut par défaut");
        assert!(status.enabled);
        assert_eq!(status.budget_usd, Some(5.0));
        assert_eq!(status.level, "ok");
        assert!(ensure_budget(&db, false).is_ok());

        db.set_setting(BUDGET_DAILY_KEY, "0").expect("budget 0");
        let status = daily_budget_status(&db).expect("statut 0");
        assert_eq!(status.budget_usd, Some(0.0));
        assert_eq!(status.level, "exceeded");
        assert_eq!(status.ratio, 1.0);
        let error = ensure_budget(&db, false).expect_err("0 bloque");
        assert!(error.contains("Budget quotidien atteint"), "{error}");
        assert!(error.contains("aucun envoi autorisé"), "{error}");
        assert!(ensure_budget(&db, true).is_ok(), "force contourne");

        // Désactiver le plafond autorise les dépenses illimitées.
        db.set_setting(BUDGET_DAILY_ENABLED_KEY, "false")
            .expect("toggle");
        let status = daily_budget_status(&db).expect("statut désactivé");
        assert!(!status.enabled);
        assert_eq!(status.budget_usd, None);
        assert_eq!(status.level, "disabled");
        assert!(ensure_budget(&db, false).is_ok());
    }

    #[test]
    fn daily_budget_counts_chat_fleet_and_subagent_spend_with_80_percent_warning() {
        let db = glm_memory::Db::open_in_memory().expect("db");
        db.set_setting(BUDGET_DAILY_KEY, "1").expect("budget 1 $");
        let session = db.create_session("Budget", None, "glm").expect("session");
        let now = chrono::Local::now().timestamp_millis();

        let seed_message = |cost: f64| {
            let message = db
                .append_message(NewMessage {
                    session_id: &session.id,
                    role: "assistant",
                    content: "réponse",
                    reasoning: None,
                    model: Some("deepseek-chat"),
                })
                .expect("message");
            db.set_message_usage(
                &message.id,
                Some("deepseek"),
                Some(cost),
                Some(100),
                Some(20),
            )
            .expect("usage");
        };
        seed_message(0.50);

        let subagent = glm_memory::SubagentRun {
            id: "sub-budget-daily".into(),
            parent_session_id: session.id.clone(),
            task: "mission".into(),
            worktree: "/tmp".into(),
            branch: "test".into(),
            template_id: None,
            template_name: None,
            template_icon: None,
            profile_id: None,
            profile_name: None,
            status: "done".into(),
            output: String::new(),
            reasoning: String::new(),
            logs: "[]".into(),
            report: String::new(),
            diff: String::new(),
            files_changed: 0,
            insertions: 0,
            deletions: 0,
            budget_used: 1,
            budget_total: 20,
            budget_exhausted: false,
            tokens_in: 100,
            tokens_out: 20,
            cost_usd: 0.20,
            provider_id: Some("deepseek".into()),
            model: Some("deepseek-chat".into()),
            error: None,
            created_at: now,
            updated_at: now,
            started_at: None,
            finished_at: None,
        };
        db.save_subagent_run(&subagent).expect("sous-agent");

        let fleet = db
            .create_agent_run("/tmp/repo", "opencode", "mission", "", "", "direct")
            .expect("flotte");
        db.finish_agent_run(&fleet.id, "done", Some(0), "ok", "", 0, 0, 0, 0.10)
            .expect("fin coût flotte");
        assert!((db.cost_since_all(now - 60_000).expect("somme") - 0.80).abs() < 1e-9);

        let status = daily_budget_status(&db).expect("statut 80 %");
        assert_eq!(status.level, "warning");
        assert!((status.spent_today_usd - 0.80).abs() < 1e-9);
        assert!((status.ratio - 0.8).abs() < 1e-9);
        assert!(
            ensure_budget(&db, false).is_ok(),
            "alerte à 80 % non bloquante"
        );

        seed_message(0.20);
        let status = daily_budget_status(&db).expect("statut 100 %");
        assert_eq!(status.level, "exceeded");
        let error = ensure_budget(&db, false).expect_err("plafond atteint");
        assert!(error.contains("1.00 $ / 1.00 $"), "{error}");
    }

    #[test]
    fn effective_prices_falls_back_to_model_catalog_and_rejects_invalid_prices() {
        assert_eq!(
            crate::commands_providers::effective_prices(
                "deepseek-ai/deepseek-v4.1-flash-1214",
                None,
                None
            ),
            Some((0.27, 1.10))
        );
        assert_eq!(
            crate::commands_providers::effective_prices(
                "deepseek-ai/deepseek-v4.1-flash-1214",
                Some(1.0),
                Some(2.0)
            ),
            Some((1.0, 2.0))
        );
        assert_eq!(
            crate::commands_providers::effective_prices("modele-inconnu", None, None),
            None
        );
        assert_eq!(
            crate::commands_providers::effective_prices("modele-inconnu", Some(-1.0), Some(2.0)),
            None
        );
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
                        && !crate::approvals::is_connection_write(&state, &pending.tool_name)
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
