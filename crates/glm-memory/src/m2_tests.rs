use super::*;

fn db() -> Db {
    Db::open_in_memory().expect("base mémoire")
}

#[test]
fn seeds_the_eighteen_preset_bots() {
    let db = db();
    let bots = db.list_bots().expect("bots");
    assert_eq!(bots.len(), 18);
    let ids: Vec<&str> = bots.iter().map(|bot| bot.id.as_str()).collect();
    for expected in [
        "glm",
        "coder",
        "researcher",
        "redacteur",
        "traducteur",
        "analyste-donnees",
        "securite",
        "tuteur",
        "coach-cv",
        "brainstorm",
        "devops",
        "chef-produit",
        "sql",
        "designer",
        "dataviz",
        "negociateur",
        "architecte",
        "chef-projet",
    ] {
        assert!(
            ids.contains(&expected),
            "bot prédéfini manquant : {expected}"
        );
    }
    assert!(bots.iter().all(|bot| bot.is_preset));
    assert!(bots.iter().all(|bot| !bot.persona.is_empty()));
    assert!(bots.iter().all(|bot| bot.memory_enabled));
    assert!(bots
        .iter()
        .filter(|bot| bot.id != "glm" && bot.id != "coder" && bot.id != "researcher")
        .all(|bot| bot.persona.lines().count() >= 8));
}

#[test]
fn creates_updates_and_deletes_custom_bots() {
    let db = db();
    let bot = db
        .create_bot(
            "Mathieu",
            "Tu es un bot de test.",
            "mathieu-1",
            Some("qwen"),
        )
        .expect("création");
    assert!(!bot.is_preset);
    assert_eq!(db.list_bots().expect("bots").len(), 19);

    let updated = db
        .update_bot(&bot.id, "Mathieu 2", "Nouvelle persona.", "mathieu-2", None)
        .expect("mise à jour");
    assert_eq!(updated.name, "Mathieu 2");
    assert_eq!(updated.avatar_seed, "mathieu-2");

    db.delete_bot(&bot.id).expect("suppression");
    assert_eq!(db.list_bots().expect("bots").len(), 18);
}

#[test]
fn restores_deleted_preset_without_overwriting_user_changes() {
    let db = db();
    let mut edited = db.require_bot("coder").expect("coder");
    edited.persona = "Persona modifiée par l'utilisateur.".into();
    let saved = db
        .save_bot(&BotInput {
            id: Some(edited.id.clone()),
            name: edited.name.clone(),
            persona: edited.persona.clone(),
            avatar_seed: Some(edited.avatar_seed.clone()),
            model: edited.model.clone(),
            provider_id: edited.provider_id.clone(),
            tools: edited.tools.clone(),
            skills: edited.skills.clone(),
            memory_enabled: edited.memory_enabled,
            temperature: edited.temperature,
            max_tokens: edited.max_tokens,
            top_p: edited.top_p,
            voice_id: edited.voice_id.clone(),
        })
        .expect("modification");
    assert_eq!(saved.persona, edited.persona);
    db.delete_bot("researcher").expect("suppression prédéfini");
    assert!(db.get_bot("researcher").expect("lecture").is_none());
    let restored = db.restore_builtin_bots().expect("restauration");
    assert_eq!(restored, 1);
    let coder = db.require_bot("coder").expect("coder conservé");
    assert_eq!(coder.persona, "Persona modifiée par l'utilisateur.");
    let researcher = db.require_bot("researcher").expect("researcher restauré");
    assert!(researcher.persona.contains("Researcher"));
}

#[test]
fn migration_v21_connections_idempotente_et_journal() {
    let db = db();
    {
        let connection = db.lock().expect("verrou");
        Db::migrate_v21(&connection).expect("v21 rejouée");
        Db::migrate_v21(&connection).expect("v21 rejouée 2");
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'connection_conversations'",
                [],
                |row| row.get(0),
            )
            .expect("sqlite_master");
        assert_eq!(count, 1);
    }
    db.ensure_connection("telegram").expect("connexion");
    db.set_connection_failure("telegram", "jeton expiré", Some("auth"), 2, Some(9999))
        .expect("échec");
    let record = db
        .get_connection("telegram")
        .expect("lecture")
        .expect("présente");
    assert_eq!(record.state, "error");
    assert_eq!(record.error_code.as_deref(), Some("auth"));
    assert_eq!(record.retry_count, 2);
    assert_eq!(record.next_retry_at, Some(9999));
    db.set_connection_healthy("telegram", true)
        .expect("rétabli");
    let record = db
        .get_connection("telegram")
        .expect("lecture")
        .expect("présente");
    assert_eq!(record.state, "connected");
    assert_eq!(record.error_code, None);
    assert_eq!(record.retry_count, 0);
    assert!(record.last_test.is_some());

    db.add_connection_log_with("telegram", "success", "Sync 1", 3, "sync")
        .expect("log");
    db.mark_connection_synced_items("telegram", 3)
        .expect("sync");
    let logs = db.connection_sync_logs("telegram", 5).expect("journal");
    assert_eq!(logs[0].items, 3);
    assert_eq!(logs[0].kind, "sync");
    let record = db
        .get_connection("telegram")
        .expect("lecture")
        .expect("présente");
    assert_eq!(record.last_sync_items, 3);
    assert!(record.last_sync.is_some());

    db.upsert_connection_conversation(
        "telegram",
        "42",
        "Alice",
        Some("Alice"),
        "Bonjour",
        1700000000000,
    )
    .expect("conversation");
    let conversations = db
        .connection_conversations("telegram", 5)
        .expect("conversations");
    assert_eq!(conversations.len(), 1);
    assert_eq!(conversations[0].external_id, "42");
    db.purge_connection_data("telegram").expect("purge");
    assert!(db
        .connection_conversations("telegram", 5)
        .expect("conversations")
        .is_empty());
}

#[test]
fn migration_v22_retire_obsidian_de_la_base() {
    let db = db();
    db.ensure_connection("obsidian").expect("obsidian");
    db.ensure_connection("telegram").expect("telegram");
    db.set_setting("connection.obsidian.identity", "GLM")
        .expect("setting");
    db.add_connection_event("obsidian", "search_notes", "Obsidian", "[]")
        .expect("event");
    db.add_connection_log("obsidian", "info", "test")
        .expect("log");
    db.upsert_connection_conversation("obsidian", "x", "x", None, "x", 1)
        .expect("conv");
    {
        let connection = db.lock().expect("verrou");
        Db::migrate_v22(&connection).expect("v22");
        Db::migrate_v22(&connection).expect("v22 rejouée");
    }
    assert!(db.get_connection("obsidian").expect("read").is_none());
    assert!(db.get_connection("telegram").expect("read").is_some());
    assert!(db
        .connection_events(20)
        .expect("events")
        .iter()
        .all(|event| event.connection_id != "obsidian"));
    assert!(db.connection_logs("obsidian", 5).expect("logs").is_empty());
    assert!(db
        .connection_conversations("obsidian", 5)
        .expect("convs")
        .is_empty());
    assert_eq!(
        db.get_setting("connection.obsidian.identity")
            .expect("setting"),
        None
    );
}

#[test]
fn saves_full_bot_settings_stats_and_bot_memory() {
    let db = db();
    let provider = db
        .create_provider(
            None,
            "Test provider",
            "openai",
            "http://127.0.0.1:1/v1",
            true,
        )
        .expect("provider");
    let bot = db
        .save_bot(&BotInput {
            id: None,
            name: "Bot complet".into(),
            persona: "Persona complète".into(),
            avatar_seed: Some("bot-complet".into()),
            model: Some("model-x".into()),
            provider_id: Some(provider.id.clone()),
            tools: vec!["web_search".into()],
            skills: vec!["revue-code".into()],
            memory_enabled: false,
            temperature: Some(0.3),
            max_tokens: Some(512),
            top_p: Some(0.8),
            voice_id: Some("/tmp/voice.onnx".into()),
        })
        .expect("bot");
    assert_eq!(bot.provider_id.as_deref(), Some(provider.id.as_str()));
    assert_eq!(bot.tools, vec!["web_search"]);
    assert_eq!(bot.skills, vec!["revue-code"]);
    assert!(!bot.memory_enabled);
    assert_eq!(bot.temperature, Some(0.3));
    assert_eq!(bot.max_tokens, Some(512));
    assert_eq!(bot.top_p, Some(0.8));
    assert_eq!(bot.voice_id.as_deref(), Some("/tmp/voice.onnx"));

    // Validation des bornes.
    let mut invalid = BotInput {
        id: None,
        name: "Invalide".into(),
        persona: "x".into(),
        avatar_seed: None,
        model: None,
        provider_id: None,
        tools: vec![],
        skills: vec![],
        memory_enabled: true,
        temperature: Some(3.0),
        max_tokens: None,
        top_p: None,
        voice_id: None,
    };
    assert!(db.save_bot(&invalid).is_err());
    invalid.temperature = None;
    invalid.top_p = Some(2.0);
    assert!(db.save_bot(&invalid).is_err());

    // Statistiques agrégées.
    let session = db
        .create_session("chat stat", Some("model-x"), &bot.id)
        .expect("session");
    let message = db
        .append_message(NewMessage {
            session_id: &session.id,
            role: "assistant",
            content: "réponse",
            reasoning: None,
            model: Some("model-x"),
        })
        .expect("message");
    db.set_message_usage(
        &message.id,
        Some(&provider.id),
        Some(0.0123),
        Some(120),
        Some(45),
    )
    .expect("usage");
    let stats = db.bot_stats(&bot.id).expect("stats");
    assert_eq!(stats.messages, 1);
    assert_eq!(stats.tokens_in, 120);
    assert_eq!(stats.tokens_out, 45);
    assert!((stats.cost_usd - 0.0123).abs() < 1e-9);
    assert_eq!(stats.providers, vec!["Test provider"]);
    assert!(stats.last_used_at.is_some());

    // Mémoire par bot : ajout, édition, épinglage, suppression, clear.
    let fact = db
        .add_memory("Le chat s'appelle Pixel.", "bot", Some(&bot.id), None)
        .expect("mémoire");
    let other = db
        .add_memory("Fait d'un autre bot.", "bot", Some("coder"), None)
        .expect("autre");
    assert_eq!(
        db.list_bot_memories(&bot.id, None, 10)
            .expect("liste")
            .len(),
        1
    );
    let updated = db
        .update_memory(&fact.id, "Le chat s'appelle Pixel Pro.")
        .expect("édition");
    assert_eq!(updated.content, "Le chat s'appelle Pixel Pro.");
    assert!(db.toggle_memory_pin(&fact.id).expect("épingle"));
    let listed = db
        .list_bot_memories(&bot.id, Some("pixel pro"), 10)
        .expect("recherche");
    assert_eq!(listed.len(), 1);
    assert!(listed[0].pinned);
    assert_eq!(db.clear_bot_memories(&bot.id).expect("effacement"), 1);
    assert!(db
        .list_bot_memories(&bot.id, None, 10)
        .expect("vide")
        .is_empty());
    assert_eq!(
        db.list_bot_memories("coder", None, 10)
            .expect("autre intact")
            .len(),
        1
    );
    assert!(db.delete_memory(&other.id).is_ok());
    let _ = db.delete_bot(&bot.id);
}

#[test]
fn bot_stats_include_delegated_subagent_runs() {
    let db = db();
    let run = SubagentRun {
        id: "sub-bot-stat".into(),
        parent_session_id: "parent".into(),
        task: "Optimiser une requête".into(),
        worktree: "/tmp".into(),
        branch: "espace de travail".into(),
        template_id: Some("bot:sql".into()),
        template_name: Some("SQL".into()),
        template_icon: Some("sql".into()),
        profile_id: None,
        profile_name: None,
        status: "done".into(),
        output: String::new(),
        reasoning: String::new(),
        logs: "[]".into(),
        report: "rapport".into(),
        diff: String::new(),
        files_changed: 0,
        insertions: 0,
        deletions: 0,
        budget_used: 1,
        budget_total: 20,
        budget_exhausted: false,
        tokens_in: 80,
        tokens_out: 30,
        cost_usd: 0.025,
        provider_id: Some("ollama-local".into()),
        model: Some("qwen".into()),
        error: None,
        created_at: 4_242,
        updated_at: 4_242,
        started_at: Some(4_242),
        finished_at: Some(4_242),
    };
    db.save_subagent_run(&run).expect("save");
    let stats = db.bot_stats("sql").expect("stats");
    assert_eq!(stats.messages, 1);
    assert_eq!(stats.tokens_in, 80);
    assert_eq!(stats.tokens_out, 30);
    assert!((stats.cost_usd - 0.025).abs() < 1e-9);
    assert_eq!(stats.last_used_at, Some(4_242));
    assert_eq!(stats.providers, vec!["Ollama (local)"]);
    // Un autre bot n'est pas affecté par cette mission.
    let other = db.bot_stats("designer").expect("stats designer");
    assert_eq!(other.messages, 0);
}

#[test]
fn migration_v20_is_idempotent_and_creates_template_table() {
    let db = db();
    assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
    {
        let connection = db.lock().expect("verrou");
        Db::migrate_v20(&connection).expect("v20 rejouée");
        Db::migrate_v20(&connection).expect("v20 rejouée 2");
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'subagent_templates'",
                [],
                |row| row.get(0),
            )
            .expect("sqlite_master");
        assert_eq!(count, 1);
    }
}

#[test]
fn assigns_a_bot_to_a_session() {
    let db = db();
    let session = db.create_session("chat", None, "glm").expect("session");
    let updated = db
        .set_session_bot(&session.id, "coder")
        .expect("changement de bot");
    assert_eq!(updated.bot_id, "coder");
    assert!(db.set_session_bot(&session.id, "inconnu").is_err());
}

#[test]
fn deleting_a_bot_reassigns_its_sessions() {
    let db = db();
    let bot = db
        .create_bot("Temporaire", "persona", "temp", None)
        .expect("bot");
    let session = db.create_session("chat", None, &bot.id).expect("session");
    db.delete_bot(&bot.id).expect("suppression");
    let reloaded = db.require_session(&session.id).expect("session");
    assert_eq!(reloaded.bot_id, "glm");
}

#[test]
fn stores_searches_and_deletes_memories() {
    let db = db();
    db.add_memory(
        "L'utilisateur travaille sur Omarchy avec Hyprland.",
        "global",
        None,
        None,
    )
    .expect("mémoire");
    db.add_memory("Préférence : réponses courtes.", "global", None, None)
        .expect("mémoire");

    let found = db.search_memories("Hyprland", None, 5).expect("recherche");
    assert_eq!(found.len(), 1);
    assert!(found[0].content.contains("Omarchy"));

    let all = db.list_memories(10).expect("liste");
    assert_eq!(all.len(), 2);
    db.delete_memory(&all[0].id).expect("suppression");
    assert_eq!(db.list_memories(10).expect("liste").len(), 1);
}

#[test]
fn memory_search_is_accent_insensitive() {
    let db = db();
    db.add_memory("L'utilisateur habite à Besançon.", "global", None, None)
        .expect("mémoire");
    let found = db.search_memories("besancon", None, 5).expect("recherche");
    assert_eq!(found.len(), 1);
}

#[test]
fn scopes_memories_by_bot() {
    let db = db();
    db.add_memory("souvenir du bot coder", "bot", Some("coder"), None)
        .expect("mémoire");
    assert_eq!(
        db.search_memories("souvenir", Some("glm"), 5)
            .expect("recherche")
            .len(),
        0
    );
    assert_eq!(
        db.search_memories("souvenir", Some("coder"), 5)
            .expect("recherche")
            .len(),
        1
    );
}

#[test]
fn indexes_messages_for_full_text_search() {
    let db = db();
    let session = db.create_session("chat", None, "glm").expect("session");
    db.append_message(NewMessage {
        session_id: &session.id,
        role: "user",
        content: "Comment configurer Waybar sur Hyprland ?",
        reasoning: None,
        model: None,
    })
    .expect("message");

    let found = db.search_messages("Waybar", 5).expect("recherche");
    assert_eq!(found.len(), 1);
    assert!(found[0].content.contains("Waybar"));
}

#[test]
fn fts_query_rejects_punctuation_only() {
    assert!(fts_query("!!! ???").is_none());
    assert_eq!(
        fts_query("chat local").as_deref(),
        Some("\"chat\" OR \"local\"")
    );
}

#[test]
fn migrates_a_v1_database_and_backfills_fts() {
    let directory = tempfile::tempdir().expect("répertoire");
    let path = directory.path().join(DATABASE_FILE);
    {
        let connection = rusqlite::Connection::open(&path).expect("v1");
        connection.execute_batch(MIGRATION_V1).expect("schéma v1");
        connection
            .pragma_update(None, "user_version", 1)
            .expect("version");
        connection
            .execute(
                "INSERT INTO sessions (id, title, model, dot_id, created_at, updated_at)
                     VALUES ('s1', 'ancienne', NULL, 'glm', 1, 1)",
                [],
            )
            .expect("session v1");
        connection
                .execute(
                    "INSERT INTO messages
                        (id, session_id, role, content, reasoning, model, tokens_in, tokens_out, created_at, seq)
                     VALUES ('m1', 's1', 'user', 'souvenir de migration', NULL, NULL, NULL, NULL, 1, 1)",
                    [],
                )
                .expect("message v1");
    }

    let db = Db::open(&path).expect("migration");
    assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
    assert_eq!(db.list_bots().expect("bots").len(), 18);
    let found = db.search_messages("migration", 5).expect("recherche");
    assert_eq!(found.len(), 1);
    assert_eq!(db.require_session("s1").expect("session").bot_id, "glm");
}
