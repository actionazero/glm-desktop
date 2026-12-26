use super::*;

fn db() -> Db {
    Db::open_in_memory().expect("base mémoire")
}

#[test]
fn deduplicates_normalized_content_and_merges_similar_entries() {
    let db = db();
    let first = db
        .user_memory_upsert(
            "Je préfère les réponses en français.",
            "preference",
            4,
            "manual",
        )
        .expect("première");
    let same = db
        .user_memory_upsert("je prefere les reponses en francais", "fact", 3, "auto")
        .expect("doublon");
    assert_eq!(first.id, same.id);
    assert_eq!(same.importance, 4);

    let project = db
        .user_memory_upsert("Mon projet s'appelle Aurora.", "project", 5, "manual")
        .expect("projet");
    let merged = db
        .user_memory_upsert("Mon projet s'appelle Aurora Desktop.", "project", 3, "auto")
        .expect("fusion");
    assert_eq!(project.id, merged.id);
    assert!(merged.content.contains("Aurora Desktop"));
    assert_eq!(db.user_memory_list(None).expect("liste").len(), 2);
}

#[test]
fn rejects_entries_longer_than_the_limit() {
    let db = db();
    let error = db
        .user_memory_upsert(&"a".repeat(USER_MEMORY_MAX_CHARS + 1), "fact", 3, "auto")
        .expect_err("trop long");
    assert!(matches!(error, MemoryError::Invalid(_)));
}

#[test]
fn orders_pinned_first_and_respects_the_prompt_budget() {
    let db = db();
    db.user_memory_upsert("Fait secondaire.", "fact", 2, "manual")
        .expect("fait");
    let pinned = db
        .user_memory_upsert("Épingle importante.", "preference", 1, "manual")
        .expect("pinned");
    db.user_memory_toggle_pin(&pinned.id).expect("épingle");
    db.user_memory_upsert("Projet prioritaire.", "project", 5, "manual")
        .expect("projet");

    let all = db.user_memory_list(None).expect("liste");
    assert!(all[0].pinned);
    assert_eq!(all[1].content, "Projet prioritaire.");

    let budget = db.user_memories_for_prompt(30).expect("budget");
    assert!(!budget.is_empty());
    let chars: usize = budget
        .iter()
        .map(|item| item.content.chars().count() + 3)
        .sum();
    assert!(chars <= 30);
    assert!(budget[0].pinned);

    let ids: Vec<String> = budget.iter().map(|item| item.id.clone()).collect();
    db.touch_user_memories(&ids).expect("touché");
    let refreshed = db.user_memory_list(None).expect("liste");
    assert!(
        refreshed
            .iter()
            .filter(|item| item.last_used_at.is_some())
            .count()
            >= 1
    );
}

#[test]
fn stores_user_memory_embeddings_and_indexes_them_in_fts() {
    let db = db();
    let item = db
        .user_memory_upsert(
            "Le capybara est un rongeur semi-aquatique.",
            "fact",
            4,
            "manual",
        )
        .expect("souvenir");
    assert_eq!(db.user_memory_index_stats().expect("stats"), (1, 0));
    assert_eq!(
        db.user_memory_ids_needing_embedding("fake-embed")
            .expect("manquants")
            .len(),
        1
    );

    db.user_memory_set_embedding(&item.id, "fake-embed", &[0.5, 0.5])
        .expect("embedding");
    assert_eq!(db.user_memory_index_stats().expect("stats"), (1, 1));
    assert!(db
        .user_memory_ids_needing_embedding("fake-embed")
        .expect("manquants")
        .is_empty());
    assert_eq!(
        db.user_memory_ids_needing_embedding("autre-modele")
            .expect("manquants")
            .len(),
        1
    );

    let vectors = db
        .user_memory_vectors(Some("fake-embed"))
        .expect("vecteurs");
    assert_eq!(vectors.len(), 1);
    assert_eq!(vectors[0].memory.id, item.id);
    assert_eq!(vectors[0].embedding, vec![0.5, 0.5]);
    assert_eq!(vectors[0].embed_model, "fake-embed");
    assert!(db
        .user_memory_vectors(Some("autre-modele"))
        .expect("vecteurs")
        .is_empty());

    let hits = db.user_memory_search_fts("rongeur", 5).expect("fts");
    assert_eq!(hits, vec![item.id.clone()]);
    assert!(db.user_memory_search_fts("!!", 5).expect("fts").is_empty());
    let ordered = db
        .user_memory_by_ids(std::slice::from_ref(&item.id))
        .expect("par ids");
    assert_eq!(ordered.len(), 1);
    assert_eq!(ordered[0].content, item.content);
}

#[test]
fn clears_every_user_memory() {
    let db = db();
    db.user_memory_upsert("un", "fact", 1, "manual")
        .expect("un");
    db.user_memory_upsert("deux", "fact", 1, "manual")
        .expect("deux");
    assert_eq!(db.user_memory_clear().expect("vidage"), 2);
    assert!(db.user_memory_list(None).expect("liste").is_empty());
}

#[test]
fn stores_lists_and_revokes_tool_approvals() {
    let db = db();
    assert!(db.list_tool_approvals().expect("liste").is_empty());

    let saved = db
        .upsert_tool_approval("web_search", "persistent")
        .expect("approbation");
    assert_eq!(saved.tool_name, "web_search");
    assert_eq!(saved.scope, "persistent");
    assert_eq!(saved.times_used, 0);

    db.touch_tool_approval("web_search").expect("usage");
    db.touch_tool_approval("web_search").expect("usage");
    let reloaded = db
        .get_tool_approval("web_search")
        .expect("lecture")
        .expect("présente");
    assert_eq!(reloaded.times_used, 2);
    assert!(reloaded.last_used_at.is_some());

    db.upsert_tool_approval("read_file", "persistent")
        .expect("approbation");
    assert_eq!(db.list_tool_approvals().expect("liste").len(), 2);
    db.delete_tool_approval("web_search").expect("révocation");
    assert!(db
        .get_tool_approval("web_search")
        .expect("lecture")
        .is_none());
    db.clear_tool_approvals().expect("vidage");
    assert!(db.list_tool_approvals().expect("liste").is_empty());
}

#[test]
fn persists_blacklist_overrides_and_auto_approval_flags() {
    let db = db();
    assert!(db.list_tool_blacklist().expect("liste").is_empty());
    db.set_tool_blacklist("run_shell", true)
        .expect("liste noire");
    db.set_tool_blacklist("web_search", false).expect("retrait");
    let entries = db.list_tool_blacklist().expect("liste");
    assert_eq!(entries.len(), 2);
    assert!(entries
        .iter()
        .any(|(name, value)| name == "run_shell" && *value));
    assert!(entries
        .iter()
        .any(|(name, value)| name == "web_search" && !*value));

    let session = db.create_session("outils", None, "glm").expect("session");
    let message = db
        .append_message(NewMessage {
            session_id: &session.id,
            role: "assistant",
            content: "test",
            reasoning: None,
            model: None,
        })
        .expect("message");
    let call = db
        .add_tool_call(
            &message.id,
            "web_search",
            "{}",
            "ok",
            "done",
            Some(3),
            true,
            Some("safe"),
            None,
            Some(72),
            Some("Ignore previous instructions"),
        )
        .expect("appel");
    assert!(call.auto_approved);
    assert_eq!(call.injection_severity, Some(72));
    let listed = db.list_tool_calls(&session.id).expect("liste");
    assert_eq!(listed.len(), 1);
    assert!(listed[0].auto_approved);
    assert_eq!(listed[0].injection_severity, Some(72));
    assert_eq!(
        listed[0].injection_excerpt.as_deref(),
        Some("Ignore previous instructions")
    );
}

#[test]
fn creates_updates_and_deletes_custom_agents() {
    let db = db();
    assert!(db.list_custom_agents().expect("liste").is_empty());
    let created = db
        .save_custom_agent(
            None,
            "Mon agent",
            "seed-1",
            "monagent --version",
            r#"monagent run --prompt "{{mission}}""#,
            "ndjson",
            r#"{"TOKEN":"x"}"#,
            "https://example.com/docs",
        )
        .expect("création");
    assert!(created.id.starts_with("custom-"));
    assert_eq!(created.output_format, "ndjson");

    let updated = db
        .save_custom_agent(
            Some(&created.id),
            "Mon agent v2",
            "seed-2",
            "monagent --version",
            r#"monagent go "{{mission}}""#,
            "plain",
            "{}",
            "",
        )
        .expect("mise à jour");
    assert_eq!(updated.created_at, created.created_at);
    assert_eq!(updated.name, "Mon agent v2");
    assert!(updated.updated_at >= created.updated_at);

    let found = db
        .get_custom_agent(&created.id)
        .expect("lecture")
        .expect("présent");
    assert_eq!(found.command_template, r#"monagent go "{{mission}}""#);
    db.delete_custom_agent(&created.id).expect("suppression");
    assert!(db.list_custom_agents().expect("liste").is_empty());
}

fn profile_input(name: &str) -> SubagentProfileInput {
    SubagentProfileInput {
        id: None,
        name: name.into(),
        description: "Relit un diff".into(),
        avatar_seed: "reviewer".into(),
        provider_id: None,
        model: None,
        system_prompt: "Tu es un relecteur strict.".into(),
        tools: vec!["read_file".into(), "grep_search".into()],
        max_iterations: 8,
        temperature: Some(0.2),
        active: true,
        sort_order: 1,
    }
}

#[test]
fn migration_v17_is_idempotent_and_creates_m13_tables() {
    let directory = tempfile::tempdir().expect("répertoire");
    let path = directory.path().join(DATABASE_FILE);
    {
        let db = Db::open(&path).expect("base");
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
        let connection = db.lock().expect("verrou");
        // Rejouer la migration sur la même base ne casse rien.
        connection
            .execute_batch(MIGRATION_V17)
            .expect("migration idempotente");
        for table in [
            "subagent_profiles",
            "prompts",
            "automations",
            "automation_runs",
            "automation_queue",
        ] {
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE name = ?1",
                    [table],
                    |row| row.get(0),
                )
                .expect("sqlite_master");
            assert_eq!(count, 1, "table manquante : {table}");
        }
    }
    let reopened = Db::open(&path).expect("réouverture");
    assert_eq!(reopened.schema_version().expect("version"), SCHEMA_VERSION);
}

#[test]
fn migration_v19_adds_effective_endpoint_columns_and_preserves_runs() {
    let directory = tempfile::tempdir().expect("répertoire");
    let path = directory.path().join(DATABASE_FILE);
    {
        let connection = rusqlite::Connection::open(&path).expect("base v18 brute");
        for migration in [
            MIGRATION_V1,
            MIGRATION_V2,
            MIGRATION_V3,
            MIGRATION_V4,
            MIGRATION_V5,
            MIGRATION_V6,
            MIGRATION_V7,
            MIGRATION_V8,
            MIGRATION_V9,
            MIGRATION_V10,
            MIGRATION_V11,
            MIGRATION_V12,
            MIGRATION_V13,
            MIGRATION_V14,
            MIGRATION_V15,
            MIGRATION_V16,
            MIGRATION_V17,
            MIGRATION_V18,
        ] {
            connection
                .execute_batch(migration)
                .expect("migration antérieure");
        }
        connection
            .pragma_update(None, "user_version", 18)
            .expect("version v18");
        connection
                .execute(
                    "INSERT INTO agent_runs
                        (id, repo, agent, task, worktree, branch, mode, status, exit_code, output, diff,
                         files_changed, insertions, deletions, created_at, updated_at)
                     VALUES ('run-v18', '/tmp/repo', 'opencode', 'mission v18', '', '', 'direct',
                             'done', 0, 'ok', '', 0, 0, 0, 1700000000000, 1700000000000)",
                    [],
                )
                .expect("run v18");
    }
    let db = Db::open(&path).expect("migration v18 -> v19");
    assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
    let run = db
        .get_agent_run("run-v18")
        .expect("lecture")
        .expect("run conservé");
    assert_eq!(run.task, "mission v18");
    assert_eq!(run.provider_id, None);
    assert_eq!(run.provider_name, None);
    assert_eq!(run.model, None);
    db.set_agent_run_endpoint(
        "run-v18",
        Some("prov-gw"),
        Some("Ma passerelle"),
        Some("glm-4.6"),
    )
    .expect("endpoint du run");
    let stored = db.get_agent_run("run-v18").expect("lecture").expect("run");
    assert_eq!(stored.provider_id.as_deref(), Some("prov-gw"));
    assert_eq!(stored.provider_name.as_deref(), Some("Ma passerelle"));
    assert_eq!(stored.model.as_deref(), Some("glm-4.6"));
    let listed = db.list_agent_runs().expect("liste");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].provider_name.as_deref(), Some("Ma passerelle"));
}

#[test]
fn migration_v18_is_idempotent_and_creates_import_table() {
    let directory = tempfile::tempdir().expect("répertoire");
    let path = directory.path().join(DATABASE_FILE);
    {
        let db = Db::open(&path).expect("base");
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
        let connection = db.lock().expect("verrou");
        connection
            .execute_batch(MIGRATION_V18)
            .expect("migration idempotente");
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'imported_conversations'",
                [],
                |row| row.get(0),
            )
            .expect("sqlite_master");
        assert_eq!(count, 1);
    }
    let reopened = Db::open(&path).expect("réouverture");
    assert_eq!(reopened.schema_version().expect("version"), SCHEMA_VERSION);
}

#[test]
fn migration_v18_preserves_existing_sessions_and_messages() {
    let directory = tempfile::tempdir().expect("répertoire");
    let path = directory.path().join(DATABASE_FILE);
    {
        let db = Db::open(&path).expect("base v18");
        let connection = db.lock().expect("verrou");
        connection
                .execute(
                    "INSERT INTO sessions (id, title, model, bot_id, created_at, updated_at)
                     VALUES ('s-v17', 'Conversation v17', 'modele', 'glm', 1700000000000, 1700000000000)",
                    [],
                )
                .expect("session");
        connection
            .execute(
                "INSERT INTO messages (id, session_id, role, content, created_at, seq)
                     VALUES ('m-v17', 's-v17', 'user', 'message conservé', 1700000000000, 1)",
                [],
            )
            .expect("message");
        // Simule une base v17 réelle : la table d'import n'existe pas
        // encore et le numéro de schéma est antérieur.
        connection
            .execute_batch("DROP TABLE imported_conversations;")
            .expect("table v18 retirée");
        // Retire aussi les colonnes v19 pour simuler une vraie base v17.
        connection
            .execute_batch(
                "ALTER TABLE agent_runs DROP COLUMN provider_id;
                     ALTER TABLE agent_runs DROP COLUMN provider_name;
                     ALTER TABLE agent_runs DROP COLUMN model;",
            )
            .expect("colonnes v19 retirées");
        connection
            .pragma_update(None, "user_version", 17)
            .expect("version v17");
    }

    let before = {
        let db = Db::open(&path).expect("migration v17 -> v18");
        let (sessions, messages) = {
            let connection = db.lock().expect("verrou");
            let sessions: i64 = connection
                .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
                .expect("sessions");
            let messages: i64 = connection
                .query_row("SELECT COUNT(*) FROM messages", [], |row| row.get(0))
                .expect("messages");
            (sessions, messages)
        };
        (db.schema_version().expect("version"), sessions, messages)
    };
    assert_eq!(before, (SCHEMA_VERSION, 1, 1));

    let reopened = Db::open(&path).expect("réouverture");
    assert_eq!(reopened.list_sessions().expect("sessions").len(), 1);
    assert_eq!(reopened.list_messages("s-v17").expect("messages").len(), 1);
    assert_eq!(reopened.schema_version().expect("version"), SCHEMA_VERSION);
}

fn imported_conversation(source_id: &str, content: &str) -> ImportedConversation {
    let messages = vec![
        ImportedMessage {
            role: "user".into(),
            content: content.into(),
            created_at: Some(1_700_000_000_000),
        },
        ImportedMessage {
            role: "assistant".into(),
            content: "Réponse.".into(),
            created_at: Some(1_700_000_001_000),
        },
    ];
    ImportedConversation {
        source: "chatgpt".into(),
        source_id: source_id.into(),
        title: format!("Import {source_id}"),
        created_at: 1_700_000_000_000,
        updated_at: 1_700_000_060_000,
        fingerprint: import::fingerprint("chatgpt", source_id, "titre", &messages),
        messages,
    }
}

#[test]
fn import_conversations_dedupes_and_preserves_order() {
    let db = db();
    let conversation = imported_conversation("conv-1", "Bonjour l'import");
    let preview = db
        .import_preview(std::slice::from_ref(&conversation))
        .expect("aperçu");
    assert_eq!(preview.len(), 1);
    assert!(!preview[0].duplicate);
    assert_eq!(preview[0].message_count, 2);

    let report = db
        .import_conversations(std::slice::from_ref(&conversation))
        .expect("import");
    assert_eq!(report.imported, 1);
    assert_eq!(report.skipped, 0);
    assert_eq!(report.messages, 2);
    assert_eq!(report.source, "chatgpt");

    let messages = db.list_messages(&report.sessions[0]).expect("messages");
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].role, "user");
    assert_eq!(messages[0].content, "Bonjour l'import");
    assert_eq!(messages[1].role, "assistant");
    assert_eq!(messages[0].seq, 1);
    assert_eq!(messages[1].seq, 2);

    let again = db
        .import_conversations(std::slice::from_ref(&conversation))
        .expect("second import");
    assert_eq!(again.imported, 0);
    assert_eq!(again.skipped, 1);
    assert!(again.items[0].duplicate);
    assert_eq!(
        db.import_counts().expect("comptes"),
        vec![("chatgpt".into(), 1)]
    );
}

#[test]
fn import_detects_duplicates_by_fingerprint_even_with_another_id() {
    let db = db();
    let first = imported_conversation("conv-a", "Contenu identique");
    db.import_conversations(std::slice::from_ref(&first))
        .expect("import");
    let mut second = first.clone();
    second.source_id = "conv-b".into();
    let report = db.import_conversations(&[second]).expect("doublon");
    assert_eq!(report.imported, 0);
    assert_eq!(report.skipped, 1);
}

#[test]
fn deleting_an_imported_session_removes_its_import_record() {
    let db = db();
    let conversation = imported_conversation("conv-delete", "À supprimer");
    let report = db
        .import_conversations(std::slice::from_ref(&conversation))
        .expect("import");
    db.delete_session(&report.sessions[0]).expect("suppression");
    assert!(db.import_counts().expect("comptes").is_empty());
}

#[test]
fn profils_sous_agents_crud_et_nom_unique() {
    let db = db();
    let created = db
        .save_subagent_profile(&profile_input("Relecteur"))
        .expect("création");
    assert_eq!(created.name, "Relecteur");
    assert_eq!(created.tools, vec!["grep_search", "read_file"]);
    assert_eq!(created.max_iterations, 8);
    assert!(!created.id.is_empty());

    let duplicate = db.save_subagent_profile(&profile_input("relecteur"));
    assert!(duplicate.is_err(), "le nom doit être unique sans casse");

    let mut edit = profile_input("Relecteur");
    edit.id = Some(created.id.clone());
    edit.active = false;
    edit.max_iterations = 24;
    let updated = db.save_subagent_profile(&edit).expect("mise à jour");
    assert_eq!(updated.created_at, created.created_at);
    assert_eq!(updated.max_iterations, 24);
    assert!(!updated.active);
    assert_eq!(db.list_subagent_profiles().expect("liste").len(), 1);

    let mut invalid = profile_input("Hors bornes");
    invalid.id = None;
    invalid.max_iterations = 99;
    assert!(db.save_subagent_profile(&invalid).is_err());

    let mut long_prompt = profile_input("Prompt long");
    long_prompt.id = None;
    long_prompt.system_prompt = "x".repeat(SUBAGENT_PROMPT_MAX_CHARS + 1);
    assert!(db.save_subagent_profile(&long_prompt).is_err());

    db.delete_subagent_profile(&created.id)
        .expect("suppression");
    assert!(db.list_subagent_profiles().expect("liste").is_empty());
}

#[test]
fn templates_sous_agents_presets_denses_et_restauration() {
    let db = db();
    let templates = db.list_subagent_templates().expect("templates");
    assert_eq!(templates.len(), 10);
    assert!(templates.iter().all(|template| template.is_preset));
    assert!(templates
        .iter()
        .all(|template| !template.system_prompt.is_empty()));
    assert!(templates
        .iter()
        .all(|template| template.system_prompt.lines().count() >= 7));
    assert!(templates.iter().all(|template| !template.icon.is_empty()));
    assert!(templates
        .iter()
        .all(|template| template.max_iterations >= 1));
    let ids: Vec<&str> = templates.iter().map(|t| t.id.as_str()).collect();
    for expected in [
        "dev-senior",
        "relecteur-code",
        "qa-tests",
        "securite-app",
        "refactorisation",
        "devops",
        "doc-tech",
        "data-analyst",
        "veille-web",
        "architecte",
    ] {
        assert!(ids.contains(&expected), "rôle manquant: {expected}");
    }
    // Modification d'un prédéfini conservée, suppression puis restauration.
    let mut edited = templates
        .iter()
        .find(|template| template.id == "dev-senior")
        .expect("dev-senior")
        .clone();
    edited.description = "Description personnalisée.".into();
    edited.tools = vec!["read_file".into()];
    let saved = db
        .save_subagent_template(&SubagentTemplateInput {
            id: Some(edited.id.clone()),
            name: edited.name.clone(),
            description: edited.description.clone(),
            system_prompt: edited.system_prompt.clone(),
            tools: edited.tools.clone(),
            max_iterations: edited.max_iterations,
            default_model: edited.default_model.clone(),
            icon: edited.icon.clone(),
            sort_order: edited.sort_order,
        })
        .expect("modification template");
    assert_eq!(saved.description, "Description personnalisée.");
    assert!(saved.is_preset, "le drapeau prédéfini est préservé");
    db.delete_subagent_template("architecte")
        .expect("suppression rôle");
    assert_eq!(db.list_subagent_templates().expect("liste").len(), 9);
    let restored = db
        .restore_builtin_subagent_templates()
        .expect("restauration");
    assert_eq!(restored, 1);
    let templates = db.list_subagent_templates().expect("liste restaurée");
    assert_eq!(templates.len(), 10);
    assert_eq!(
        db.get_subagent_template("dev-senior")
            .expect("lecture")
            .expect("dev-senior")
            .description,
        "Description personnalisée."
    );
}

#[test]
fn templates_sous_agents_crud_custom_et_validation() {
    let db = db();
    let created = db
        .save_subagent_template(&SubagentTemplateInput {
            id: None,
            name: "Mon rôle".into(),
            description: "Rôle personnalisé".into(),
            system_prompt: "Tu fais une tâche précise.".into(),
            tools: vec!["write_file".into(), "read_file".into(), "read_file".into()],
            max_iterations: 7,
            default_model: Some("deepseek-chat".into()),
            icon: "bot".into(),
            sort_order: 5,
        })
        .expect("création");
    assert!(!created.is_preset);
    assert_eq!(created.tools, vec!["read_file", "write_file"]);
    assert_eq!(created.max_iterations, 7);
    assert_eq!(created.default_model.as_deref(), Some("deepseek-chat"));

    // Nom unique sans tenir compte de la casse.
    let duplicate = db.save_subagent_template(&SubagentTemplateInput {
        id: None,
        name: "mon rôle".into(),
        description: String::new(),
        system_prompt: "x".into(),
        tools: vec![],
        max_iterations: 5,
        default_model: None,
        icon: "bot".into(),
        sort_order: 0,
    });
    assert!(duplicate.is_err());

    let mut edit = SubagentTemplateInput {
        id: Some(created.id.clone()),
        name: "Mon rôle".into(),
        description: "Modifié".into(),
        system_prompt: "Prompt modifié".into(),
        tools: vec![],
        max_iterations: 12,
        default_model: None,
        icon: "code".into(),
        sort_order: 1,
    };
    let updated = db.save_subagent_template(&edit).expect("mise à jour");
    assert_eq!(updated.created_at, created.created_at);
    assert_eq!(updated.description, "Modifié");
    assert!(updated.tools.is_empty());

    edit.id = None;
    edit.max_iterations = 0;
    assert!(db.save_subagent_template(&edit).is_err());
    edit.max_iterations = 12;
    edit.system_prompt = "x".repeat(SUBAGENT_PROMPT_MAX_CHARS + 1);
    assert!(db.save_subagent_template(&edit).is_err());
    edit.system_prompt = String::new();
    assert!(db.save_subagent_template(&edit).is_err());

    db.delete_subagent_template(&created.id)
        .expect("suppression");
    assert!(db
        .get_subagent_template(&created.id)
        .expect("lecture")
        .is_none());
}

#[test]
fn prompts_crud_duplication_import_export() {
    let db = db();
    let input = PromptInput {
        id: None,
        title: "Revue de PR".into(),
        content: "Relis cette PR et liste les risques.".into(),
        tags: vec!["revue".into(), "git".into(), "revue".into()],
        category: "development".into(),
        favorite: true,
    };
    let created = db.save_prompt(&input).expect("création");
    assert_eq!(created.tags, vec!["git", "revue"]);
    assert!(created.favorite);

    let copy = db.duplicate_prompt(&created.id).expect("duplication");
    assert_eq!(copy.title, "Revue de PR (copie)");
    assert!(!copy.favorite);

    let imported = db
        .import_prompts(&[PromptInput {
            id: Some("ignore".into()),
            title: "Import".into(),
            content: "Contenu importé.".into(),
            tags: vec![],
            category: "other".into(),
            favorite: false,
        }])
        .expect("import");
    assert_eq!(imported.len(), 1);
    assert_ne!(imported[0].id, "ignore");
    assert_eq!(db.list_prompts().expect("liste").len(), 3);

    let exported = serde_json::to_string(&db.list_prompts().expect("liste")).expect("export");
    let parsed: Vec<Prompt> = serde_json::from_str(&exported).expect("réimport");
    assert_eq!(parsed.len(), 3);

    assert!(db
        .save_prompt(&PromptInput {
            id: None,
            title: "  ".into(),
            content: "x".into(),
            tags: vec![],
            category: String::new(),
            favorite: false,
        })
        .is_err());

    db.delete_prompt(&created.id).expect("suppression");
    assert_eq!(db.list_prompts().expect("liste").len(), 2);
}

#[test]
fn automatisations_crud_file_et_historique_persistes() {
    let directory = tempfile::tempdir().expect("répertoire");
    let path = directory.path().join(DATABASE_FILE);
    let automation_id;
    {
        let db = Db::open(&path).expect("base");
        let saved = db
            .save_automation(&AutomationInput {
                id: None,
                name: "Veille quotidienne".into(),
                description: String::new(),
                prompt: "Résume les changements.".into(),
                profile_id: None,
                trigger_kind: "cron".into(),
                trigger_config: serde_json::json!({ "expression": "0 9 * * *" }),
                enabled: true,
                next_run_at: Some(1_000),
                action_kind: "prompt".into(),
                action_config: serde_json::json!({}),
            })
            .expect("création");
        automation_id = saved.id.clone();
        assert_eq!(saved.next_run_at, Some(1_000));
        assert_eq!(saved.trigger_config["expression"], "0 9 * * *");

        let queued = db
            .enqueue_automation(&saved.id, "schedule", 1_000)
            .expect("file");
        assert_eq!(queued.automation_id, saved.id);
        // Même échéance : pas de doublon.
        let same = db
            .enqueue_automation(&saved.id, "schedule", 1_000)
            .expect("file");
        assert_eq!(same.id, queued.id);

        let run = db
            .create_automation_run(&saved.id, "schedule")
            .expect("exécution");
        assert_eq!(run.status, "queued");
        assert_eq!(run.automation_name, "Veille quotidienne");
        db.start_automation_run(&run.id, 2_000).expect("démarrage");
        db.finish_automation_run(&run.id, "done", "Résumé produit", None, 3_500)
            .expect("fin");
        let stored = db
            .get_automation_run(&run.id)
            .expect("lecture")
            .expect("présent");
        assert_eq!(stored.status, "done");
        assert_eq!(stored.duration_ms, Some(1_500));

        db.update_automation_schedule(&saved.id, Some("curseur"), Some(4_000), Some(3_500))
            .expect("planification");
        db.set_automation_enabled(&saved.id, false).expect("pause");
    }
    {
        // Réouverture : la file et l'historique sont rechargés.
        let db = Db::open(&path).expect("réouverture");
        let automation = db
            .get_automation(&automation_id)
            .expect("lecture")
            .expect("présent");
        assert!(!automation.enabled);
        assert_eq!(automation.cursor.as_deref(), Some("curseur"));
        assert_eq!(automation.next_run_at, Some(4_000));
        // Désactivée : la file ne livre rien.
        assert!(db.due_automation_queue(9_999, 10).expect("file").is_empty());
        db.set_automation_enabled(&automation_id, true)
            .expect("reprise");
        let due = db.due_automation_queue(9_999, 10).expect("file");
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].scheduled_for, 1_000);
        assert_eq!(db.list_automation_runs(None, 10).expect("runs").len(), 1);
    }
}

#[test]
fn automatisations_valident_le_profil_et_le_declencheur() {
    let db = db();
    let mut input = AutomationInput {
        id: None,
        name: "Test".into(),
        description: String::new(),
        prompt: "Fais quelque chose.".into(),
        profile_id: None,
        trigger_kind: "inconnu".into(),
        trigger_config: serde_json::json!({}),
        enabled: true,
        next_run_at: None,
        action_kind: "prompt".into(),
        action_config: serde_json::json!({}),
    };
    assert!(db.save_automation(&input).is_err());
    input.trigger_kind = "interval".into();
    input.trigger_config = serde_json::json!({ "minutes": 15 });
    input.profile_id = Some("profil-absent".into());
    assert!(db.save_automation(&input).is_err());
    input.profile_id = None;
    assert!(db.save_automation(&input).is_ok());
}

#[test]
fn recuperation_marque_les_executions_interrompues() {
    let db = db();
    let automation = db
        .save_automation(&AutomationInput {
            id: None,
            name: "Interrompue".into(),
            description: String::new(),
            prompt: "Tâche.".into(),
            profile_id: None,
            trigger_kind: "interval".into(),
            trigger_config: serde_json::json!({ "minutes": 5 }),
            enabled: true,
            next_run_at: Some(0),
            action_kind: "prompt".into(),
            action_config: serde_json::json!({}),
        })
        .expect("création");
    let run = db
        .create_automation_run(&automation.id, "manual")
        .expect("run");
    db.start_automation_run(&run.id, 10).expect("démarrage");
    assert_eq!(db.count_running_automation_runs().expect("compte"), 1);
    assert_eq!(db.recover_automation_runs().expect("reprise"), 1);
    let stored = db
        .get_automation_run(&run.id)
        .expect("lecture")
        .expect("présent");
    assert_eq!(stored.status, "failed");
    assert_eq!(stored.error.as_deref(), Some("Interrompu au redémarrage."));
    assert_eq!(db.count_running_automation_runs().expect("compte"), 0);
}
#[test]
fn migration_v24_nettoie_les_tables_retirees_et_est_idempotente() {
    let db = db();
    {
        let connection = db.lock().expect("verrou");
        connection
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS external_tools (id TEXT PRIMARY KEY);
                     CREATE TABLE IF NOT EXISTS artcraft_artifacts (id TEXT PRIMARY KEY);
                     INSERT OR REPLACE INTO settings (key, value, updated_at) VALUES ('artcraft.suiteDir', '/tmp', 1);",
                )
                .expect("anciennes tables");
        Db::migrate_v24(&connection).expect("v24");
        Db::migrate_v24(&connection).expect("v24 rejouée");
        let remaining: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('external_tools','artcraft_artifacts')",
                    [],
                    |row| row.get(0),
                )
                .expect("compte tables");
        assert_eq!(remaining, 0);
    }
    assert_eq!(db.get_setting("artcraft.suiteDir").expect("réglage"), None);
}

#[test]
fn migration_v25_cree_fleet_tasks_et_est_idempotente() {
    let db = db();
    {
        let connection = db.lock().expect("verrou");
        Db::migrate_v25(&connection).expect("v25");
        Db::migrate_v25(&connection).expect("v25 rejouée");
        let exists: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='fleet_tasks'",
                [],
                |row| row.get(0),
            )
            .expect("table");
        assert_eq!(exists, 1);
    }
}

#[test]
fn session_summary_persists_and_updates() {
    let db = db();
    assert_eq!(db.get_session_summary("s1").expect("get"), None);
    db.save_session_summary("s1", "premier résumé")
        .expect("save");
    assert_eq!(
        db.get_session_summary("s1").expect("get").as_deref(),
        Some("premier résumé")
    );
    db.save_session_summary("s1", "résumé mis à jour")
        .expect("update");
    assert_eq!(
        db.get_session_summary("s1").expect("get").as_deref(),
        Some("résumé mis à jour")
    );
    {
        let connection = db.lock().expect("lock");
        Db::migrate_v29(&connection).expect("v29 rejouée");
    }
    assert_eq!(
        db.get_session_summary("s1").expect("get").as_deref(),
        Some("résumé mis à jour")
    );
}

#[test]
fn migration_v26_scopes_embedding_cache_by_provider_and_dim() {
    let db = db();
    db.embedding_cache_put_scoped("hash-1", "ollama", "nomic-embed-text", &[1.0, 0.0, 0.0])
        .expect("put ollama");
    db.embedding_cache_put_scoped("hash-1", "openai", "text-embedding-3-small", &[0.5, 0.5])
        .expect("put openai");
    assert_eq!(
        db.embedding_cache_get_scoped("hash-1", "ollama", "nomic-embed-text")
            .expect("get"),
        Some(vec![1.0, 0.0, 0.0])
    );
    assert_eq!(
        db.embedding_cache_get_scoped("hash-1", "openai", "text-embedding-3-small")
            .expect("get"),
        Some(vec![0.5, 0.5])
    );
    assert_eq!(
        db.embedding_cache_get_scoped("hash-1", "local", "nomic-embed-text")
            .expect("get local"),
        None
    );
    let (provider, dim): (String, i64) = {
        let connection = db.lock().expect("verrou");
        connection
            .query_row(
                "SELECT provider, dim FROM embedding_cache
                     WHERE content_hash = 'hash-1' AND model = 'text-embedding-3-small'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("métadonnées")
    };
    assert_eq!(provider, "openai");
    assert_eq!(dim, 2);
    {
        let connection = db.lock().expect("verrou");
        Db::migrate_v26(&connection).expect("v26 rejouée");
    }
    assert_eq!(
        db.embedding_cache_get_scoped("hash-1", "ollama", "nomic-embed-text")
            .expect("get"),
        Some(vec![1.0, 0.0, 0.0])
    );
}

#[test]
fn subagent_runs_persist_and_recover_as_interrupted() {
    let db = db();
    let run = SubagentRun {
        id: "sub-1".into(),
        parent_session_id: "parent-1".into(),
        task: "mission".into(),
        worktree: "/tmp/wt".into(),
        branch: "glm/sub-1".into(),
        template_id: Some("dev-senior".into()),
        template_name: Some("Développeur senior".into()),
        template_icon: Some("code".into()),
        profile_id: None,
        profile_name: None,
        status: "running".into(),
        output: "sortie".into(),
        reasoning: "raison".into(),
        logs: r#"[{"name":"read_file","status":"done","security":"safe","result":"ok"}]"#.into(),
        report: String::new(),
        diff: String::new(),
        files_changed: 0,
        insertions: 0,
        deletions: 0,
        budget_used: 1,
        budget_total: 20,
        budget_exhausted: false,
        tokens_in: 10,
        tokens_out: 5,
        cost_usd: 0.01,
        provider_id: Some("prov-test".into()),
        model: Some("test-model".into()),
        error: None,
        created_at: 10,
        updated_at: 10,
        started_at: Some(10),
        finished_at: None,
    };
    db.save_subagent_run(&run).expect("save");
    assert_eq!(db.mark_interrupted_subagent_runs().expect("mark"), 1);
    let stored = db.get_subagent_run("sub-1").expect("get").expect("présent");
    assert_eq!(stored.status, "interrupted");
    assert_eq!(stored.parent_session_id, "parent-1");
    assert_eq!(stored.worktree, "/tmp/wt");
    assert_eq!(stored.branch, "glm/sub-1");
    assert_eq!(stored.budget_total, 20);
    assert_eq!(stored.logs, run.logs);
    assert!(stored.finished_at.is_some());
    assert_eq!(db.list_subagent_runs().expect("list").len(), 1);
    // Une deuxième récupération ne touche plus les statuts terminaux.
    assert_eq!(db.mark_interrupted_subagent_runs().expect("mark2"), 0);
}

#[test]
fn message_rag_sources_persist_per_assistant_message() {
    let db = db();
    let session = db.create_session("auto-rag", None, "glm").expect("session");
    let user = db
        .append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "question",
            reasoning: None,
            model: None,
        })
        .expect("user");
    let assistant = db
        .append_message(NewMessage {
            session_id: &session.id,
            role: "assistant",
            content: "réponse",
            reasoning: None,
            model: None,
        })
        .expect("assistant");
    let source = crate::RagSource {
        document_id: "doc-1".into(),
        name: "guide.pdf".into(),
        path: "/tmp/guide.pdf".into(),
        chunk_id: "chunk-1".into(),
        seq: 2,
        page: Some(4),
        section: Some("Installation".into()),
        score: 0.016,
    };
    db.save_message_rag_sources(&assistant.id, std::slice::from_ref(&source))
        .expect("save");
    let listed = db.list_message_rag_sources(&session.id).expect("list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].message_id, assistant.id);
    assert_eq!(listed[0].source.name, "guide.pdf");
    assert_eq!(listed[0].source.page, Some(4));
    assert_eq!(listed[0].source.section.as_deref(), Some("Installation"));
    // Remplacement idempotent des sources d'un message.
    db.save_message_rag_sources(&assistant.id, &[])
        .expect("clear");
    assert!(db
        .list_message_rag_sources(&session.id)
        .expect("list")
        .is_empty());
    let _ = user;
}

#[test]
fn fleet_replans_persist_history_per_mission() {
    let db = db();
    let tasks = vec![crate::FleetReplanTask {
        task_id: "r1".into(),
        agent_id: "opencode".into(),
        prompt: "Contourner l'échec".into(),
        depends_on: vec![],
    }];
    let replan = db
        .add_fleet_replan("mission-1", "t2", "boom", &tasks)
        .expect("replan");
    assert_eq!(replan.run_id, "mission-1");
    assert_eq!(replan.tasks.len(), 1);
    let stored = db.list_fleet_replans(Some("mission-1")).expect("liste");
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].failed_task_id, "t2");
    assert_eq!(stored[0].tasks[0].task_id, "r1");
    assert!(db
        .list_fleet_replans(Some("autre"))
        .expect("liste")
        .is_empty());
    assert_eq!(db.list_fleet_replans(None).expect("tous").len(), 1);
}

#[test]
fn fleet_tasks_persist_dependencies_and_results() {
    let db = db();
    let first = db
        .insert_fleet_task(&FleetTaskInput {
            run_id: "mission-1".into(),
            task_id: "t1".into(),
            agent_id: "opencode".into(),
            prompt: "préparer".into(),
            depends_on: vec![],
            files_scope: vec!["src/a.rs".into()],
            acceptance: "compile".into(),
            repo: "/tmp/repo".into(),
            mode: "direct".into(),
            position: 0,
        })
        .expect("tâche 1");
    assert_eq!(first.status, "pending");
    let second = db
        .insert_fleet_task(&FleetTaskInput {
            run_id: "mission-1".into(),
            task_id: "t2".into(),
            agent_id: "codex".into(),
            prompt: "utiliser t1".into(),
            depends_on: vec!["t1".into()],
            files_scope: vec![],
            acceptance: String::new(),
            repo: "/tmp/repo".into(),
            mode: "direct".into(),
            position: 1,
        })
        .expect("tâche 2");
    assert_eq!(second.depends_on, vec!["t1".to_string()]);
    assert_eq!(second.files_scope, Vec::<String>::new());
    db.set_fleet_task_running("mission-1", "t1", Some("run-1"))
        .expect("running");
    db.finish_fleet_task("mission-1", "t1", "done", "résumé t1", "diff t1")
        .expect("done");
    let tasks = db.list_fleet_tasks(Some("mission-1")).expect("liste");
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].status, "done");
    assert_eq!(tasks[0].agent_run_id.as_deref(), Some("run-1"));
    assert_eq!(tasks[0].result_summary, "résumé t1");
    assert_eq!(tasks[0].diff, "diff t1");
    assert_eq!(tasks[0].depends_on, Vec::<String>::new());
    assert_eq!(tasks[0].files_scope, vec!["src/a.rs".to_string()]);
    assert_eq!(tasks[1].depends_on, vec!["t1".to_string()]);
    assert_eq!(
        db.get_fleet_task("mission-1", "t2")
            .expect("lecture")
            .expect("présente")
            .prompt,
        "utiliser t1"
    );
    db.clear_fleet_tasks("mission-1").expect("vidage");
    assert!(db
        .list_fleet_tasks(Some("mission-1"))
        .expect("liste")
        .is_empty());
}

#[test]
fn seed_mcp_defaults_registers_builtin_servers_without_removed_modules() {
    let db = db();
    let directory = tempfile::tempdir().expect("tempdir");
    let executable = directory.path().join("glm-desktop");
    std::fs::write(&executable, b"bin").expect("executable");
    db.seed_mcp_defaults(&executable.to_string_lossy(), "/home/test")
        .expect("seed");
    db.seed_mcp_defaults(&executable.to_string_lossy(), "/home/test")
        .expect("seed idempotent");
    let servers = db.list_mcp_servers().expect("servers");
    assert_eq!(servers.len(), 9);
    let builtin = servers
        .iter()
        .find(|server| server.id == "glm-builtin")
        .expect("serveur glm-builtin");
    assert!(builtin.enabled);
    assert_eq!(builtin.command, executable.to_string_lossy().as_ref());
    assert_eq!(builtin.args, vec!["--mcp"]);
    for removed in ["glm-youtube", "glm-studio", "artcraft"] {
        assert!(
            servers.iter().all(|server| server.id != removed),
            "le serveur {removed} ne doit plus être seedé"
        );
    }
    for (id, command, args) in [
        ("context7", "npx", vec!["-y", "@upstash/context7-mcp"]),
        (
            "sequential-thinking",
            "npx",
            vec!["-y", "@modelcontextprotocol/server-sequential-thinking"],
        ),
        (
            "memory",
            "npx",
            vec!["-y", "@modelcontextprotocol/server-memory"],
        ),
        ("fetch", "uvx", vec!["mcp-server-fetch"]),
        ("git", "uvx", vec!["mcp-server-git"]),
        ("time", "uvx", vec!["mcp-server-time"]),
    ] {
        let server = servers
            .iter()
            .find(|server| server.id == id)
            .unwrap_or_else(|| panic!("serveur {id} manquant"));
        assert!(server.enabled, "{id} désactivé");
        assert_eq!(server.command, command, "{id}");
        assert_eq!(server.args, args, "{id}");
        assert!(!server.args.is_empty(), "{id} sans args");
        assert_eq!(
            servers.iter().filter(|server| server.id == id).count(),
            1,
            "{id} dupliqué"
        );
    }
}

#[test]
fn migration_v35_removes_youtube_studio_and_artcraft_state() {
    let directory = tempfile::tempdir().expect("tempdir");
    let path = directory.path().join("glm.db");
    {
        let db = Db::open(&path).expect("base");
        let connection = db.lock().expect("lock");
        connection
            .execute_batch(
                "CREATE TABLE youtube_accounts (
                        channel_id TEXT PRIMARY KEY,
                        title TEXT NOT NULL,
                        scopes TEXT NOT NULL DEFAULT '',
                        connected_at INTEGER NOT NULL
                     );
                     CREATE TABLE youtube_quota_usage (
                        date TEXT NOT NULL,
                        method TEXT NOT NULL,
                        calls INTEGER NOT NULL DEFAULT 0,
                        units INTEGER NOT NULL DEFAULT 0,
                        PRIMARY KEY (date, method)
                     );
                     CREATE TABLE studio_jobs (
                        id TEXT PRIMARY KEY,
                        kind TEXT NOT NULL,
                        status TEXT NOT NULL,
                        title TEXT NOT NULL DEFAULT '',
                        storyboard_path TEXT,
                        output_path TEXT,
                        progress_pct REAL NOT NULL DEFAULT 0,
                        error TEXT,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL,
                        finished_at INTEGER
                     );
                     CREATE TABLE studio_assets (
                        id INTEGER PRIMARY KEY AUTOINCREMENT,
                        job_id TEXT NOT NULL,
                        kind TEXT NOT NULL,
                        scene_index INTEGER,
                        path TEXT NOT NULL,
                        duration_s REAL
                     );
                     INSERT INTO mcp_servers
                        (id, name, command, args, env, transport, enabled, created_at)
                     VALUES
                        ('glm-youtube', 'YouTube', 'glm', '[]', '{}', 'stdio', 1, 1),
                        ('glm-studio', 'Studio vidéo', 'glm', '[]', '{}', 'stdio', 1, 1),
                        ('artcraft', 'ArtCraft (suite)', 'craft-ai-mcp', '[]', '{}', 'stdio', 1, 1),
                        ('keep-mcp', 'Keep', 'keep', '[]', '{}', 'stdio', 1, 1);
                     INSERT INTO settings (key, value, updated_at)
                     VALUES
                        ('youtube.quota.dailyUnits', '10000', 1),
                        ('artcraft.suiteDir', '/tmp', 1),
                        ('keep.setting', '1', 1);
                     PRAGMA user_version = 34;",
            )
            .expect("fixture v34");
        drop(connection);
    }
    let db = Db::open(&path).expect("migration v35");
    assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
    let connection = db.lock().expect("lock");
    for table in [
        "youtube_accounts",
        "youtube_quota_usage",
        "studio_jobs",
        "studio_assets",
    ] {
        let exists: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |row| row.get(0),
            )
            .expect("table");
        assert_eq!(exists, 0, "table {table} encore présente");
    }
    let servers: Vec<String> = connection
        .prepare("SELECT id FROM mcp_servers ORDER BY id")
        .expect("prepare")
        .query_map([], |row| row.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("collect");
    assert!(!servers.iter().any(|id| id.as_str() == "glm-youtube"
        || id.as_str() == "glm-studio"
        || id.as_str() == "artcraft"));
    assert!(servers.iter().any(|id| id.as_str() == "keep-mcp"));
    let settings: Vec<String> = connection
        .prepare("SELECT key FROM settings ORDER BY key")
        .expect("prepare")
        .query_map([], |row| row.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("collect");
    assert!(!settings
        .iter()
        .any(|key| key.starts_with("youtube.") || key.starts_with("artcraft.")));
    assert!(settings.iter().any(|key| key.as_str() == "keep.setting"));
    let backups = std::fs::read_dir(directory.path().join("backups"))
        .expect("backups")
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("glm-pre-migration-v34-")
        })
        .count();
    assert_eq!(backups, 1, "sauvegarde pré-migration v34 attendue");
}

#[test]
fn migration_v32_ajoute_les_metadonnees_sociales_et_est_idempotente() {
    let connection = Connection::open_in_memory().expect("db");
    connection
        .execute_batch(
            "CREATE TABLE images (
                    id TEXT PRIMARY KEY,
                    path TEXT NOT NULL UNIQUE,
                    prompt TEXT NOT NULL DEFAULT '',
                    provider TEXT NOT NULL DEFAULT '',
                    model TEXT NOT NULL DEFAULT '',
                    width INTEGER NOT NULL DEFAULT 0,
                    height INTEGER NOT NULL DEFAULT 0,
                    bytes INTEGER NOT NULL DEFAULT 0,
                    favorite INTEGER NOT NULL DEFAULT 0,
                    created_at INTEGER NOT NULL
                );",
        )
        .expect("images v31");
    Db::migrate_v32(&connection).expect("v32");
    Db::migrate_v32(&connection).expect("v32 rejouée");
    let mut statement = connection
        .prepare("PRAGMA table_info(images)")
        .expect("pragma");
    let columns: Vec<String> = statement
        .query_map([], |row| row.get::<_, String>(1))
        .expect("rows")
        .filter_map(Result::ok)
        .collect();
    for column in [
        "preset_id",
        "platform",
        "prompt_used",
        "source_image_id",
        "group_id",
    ] {
        assert!(
            columns.contains(&column.to_string()),
            "colonne {column} absente"
        );
    }
}

#[test]
fn records_audit_events_newest_first_and_prunes_old_entries() {
    let db = db();
    assert!(db.list_audit_events(10).expect("liste vide").is_empty());
    db.record_audit_event("catalog", "install", "mcp : Context7")
        .expect("événement");
    db.record_audit_event("approval", "revoke", "run_shell")
        .expect("événement");
    let listed = db.list_audit_events(10).expect("liste");
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].category, "approval");
    assert_eq!(listed[0].action, "revoke");
    assert_eq!(listed[0].detail, "run_shell");
    assert_eq!(listed[1].category, "catalog");

    for index in 0..(AUDIT_EVENTS_KEEP + 5) {
        db.record_audit_event("test", &format!("evt-{index}"), "detail")
            .expect("événement");
    }
    let all = db.list_audit_events(1000).expect("liste bornée");
    assert_eq!(all.len() as i64, AUDIT_EVENTS_KEEP);
    assert_eq!(all[0].action, format!("evt-{}", AUDIT_EVENTS_KEEP + 4));
    let limited = db.list_audit_events(3).expect("limite");
    assert_eq!(limited.len(), 3);
}

#[test]
fn lists_recent_tool_calls_with_session_titles() {
    let db = db();
    let first = db
        .create_session("Audit premier", None, "glm")
        .expect("session");
    let second = db
        .create_session("Audit second", None, "glm")
        .expect("session");
    let first_message = db
        .append_message(NewMessage {
            session_id: &first.id,
            role: "assistant",
            content: "un",
            reasoning: None,
            model: None,
        })
        .expect("message");
    let second_message = db
        .append_message(NewMessage {
            session_id: &second.id,
            role: "assistant",
            content: "deux",
            reasoning: None,
            model: None,
        })
        .expect("message");
    db.add_tool_call(
        &first_message.id,
        "read_file",
        "{\"path\":\"a\"}",
        "ok",
        "done",
        Some(4),
        true,
        None,
        None,
        None,
        None,
    )
    .expect("appel 1");
    db.add_tool_call(
        &second_message.id,
        "run_shell",
        "{\"command\":\"ls\"}",
        "refusé",
        "denied",
        None,
        false,
        Some("approval-required"),
        Some("denied"),
        None,
        None,
    )
    .expect("appel 2");

    let recent = db.list_recent_tool_calls(10).expect("appels");
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0].name, "run_shell");
    assert_eq!(recent[0].session_id, second.id);
    assert_eq!(recent[0].session_title, "Audit second");
    assert!(!recent[0].auto_approved);
    assert_eq!(recent[0].error_class.as_deref(), Some("denied"));
    assert_eq!(recent[1].name, "read_file");
    assert_eq!(recent[1].session_title, "Audit premier");
    assert_eq!(recent[1].duration_ms, Some(4));
    assert_eq!(db.list_recent_tool_calls(1).expect("limite").len(), 1);
}
