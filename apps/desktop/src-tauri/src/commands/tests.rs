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
fn prompt_agentique_respecte_le_routage_et_les_missions() {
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
    assert!(!prompt.contains("Suite ArtCraft"));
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
}

#[test]
fn prompt_liste_les_roles_experts_pour_consultation_rapide() {
    let db = glm_memory::Db::open_in_memory().expect("db");
    let session = db.create_session("Test", None, "glm").expect("session");
    let prompt = system_prompt(&db, &session.id).expect("prompt");
    assert!(prompt.contains("Rôles experts (Dots) — consultation rapide facultative"));
    assert!(prompt.contains("consult_bot"));
    assert!(!prompt.contains("delegate_to_bot"));
    assert!(!prompt.contains("Collaboration Dots — règle prioritaire"));
    assert!(!prompt.contains("tu DOIS le lancer comme sous-agent"));
    assert!(prompt.contains("`sql` — SQL"));
    assert!(prompt.contains("`analyste-donnees` — Analyste de données"));
    assert!(!prompt.contains("`glm` — GLM"));

    // Effort faible : consultation masquée comme les sous-agents.
    db.set_setting("agent.effort", "low").expect("effort");
    let prompt = system_prompt(&db, &session.id).expect("prompt");
    assert!(!prompt.contains("Rôles experts (Dots) — consultation rapide facultative"));
    assert!(!prompt.contains("consult_bot"));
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
    assert!(!prompt.contains("Rôles experts (Dots) — consultation rapide facultative"));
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
    let model =
        std::env::var("GLM_PROOF_MODEL").unwrap_or_else(|_| "deepseek/deepseek-chat".to_string());
    let provider_id =
        std::env::var("GLM_PROOF_PROVIDER").unwrap_or_else(|_| "proof-bot-provider".to_string());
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
        web_output.contains("source deepseek") || web_output.contains("Résultat local de preuve"),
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

#[test]
fn static_prompt_prefix_is_cacheable_and_context_is_separate() {
    let db = glm_memory::Db::open_in_memory().expect("db");
    let session = db.create_session("Cache", None, "glm").expect("session");
    db.add_memory("Souvenir dynamique pour ce test.", "global", None, None)
        .expect("memory");
    let static_prompt = build_static_system_prompt(&db, &session.id).expect("static");
    assert!(static_prompt.contains("Efficacité agentique"));
    assert!(!static_prompt.contains("Souvenir dynamique pour ce test."));
    let memory = UserMemory {
        id: "m1".into(),
        content: "Souvenir utilisateur dynamique".into(),
        category: "fact".into(),
        importance: 3,
        pinned: false,
        source: "manual".into(),
        created_at: 1,
        updated_at: 1,
        last_used_at: None,
    };
    let dynamic = build_dynamic_context(&db, &session.id, &[memory], None).expect("dynamic");
    assert!(dynamic.contains("Souvenir utilisateur dynamique"));
    assert!(!dynamic.contains("Efficacité agentique"));
}

#[test]
fn static_prompt_cache_is_reused_then_invalidated_by_bot_change() {
    let state = AppState::new(glm_memory::Db::open_in_memory().expect("db"));
    let session = state
        .db
        .create_session("Cache prompt", None, "glm")
        .expect("session");
    let first = static_system_prompt_cached(&state, &session.id).expect("premier");
    let second = static_system_prompt_cached(&state, &session.id).expect("second");
    assert_eq!(first, second);
    let bot = state
        .db
        .require_bot(&session.bot_id)
        .expect("bot de session");
    let mut input = glm_memory::BotInput {
        id: Some(bot.id.clone()),
        name: bot.name.clone(),
        persona: format!("{} — marqueur-cache-246", bot.persona),
        avatar_seed: Some(bot.avatar_seed.clone()),
        model: bot.model.clone(),
        provider_id: bot.provider_id.clone(),
        tools: bot.tools.clone(),
        skills: bot.skills.clone(),
        memory_enabled: bot.memory_enabled,
        temperature: bot.temperature,
        max_tokens: bot.max_tokens,
        top_p: bot.top_p,
        voice_id: bot.voice_id.clone(),
    };
    input.name = bot.name.clone();
    state.db.save_bot(&input).expect("bot modifié");
    let third = static_system_prompt_cached(&state, &session.id).expect("après modification");
    assert!(third.contains("marqueur-cache-246"));
    assert_ne!(first, third);
}
