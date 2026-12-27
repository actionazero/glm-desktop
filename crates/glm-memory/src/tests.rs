use super::*;

fn db() -> Db {
    Db::open_in_memory().expect("base mémoire")
}

#[test]
fn migrates_to_current_version() {
    let db = db();
    assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
}

#[test]
fn provider_integrity_creation_illimitee_et_persistante() {
    use std::collections::HashSet;

    let directory = tempfile::tempdir().expect("répertoire temporaire");
    let path = directory.path().join("glm.db");
    let existing: Vec<Provider>;
    let created_ids: Vec<String>;

    {
        let db = Db::open(&path).expect("base");
        existing = db.list_providers().expect("liste initiale");
        // Un seul provider intégré au départ (ollama-local).
        assert_eq!(existing.len(), 1);

        let mut unique_ids = HashSet::new();
        let mut ids = Vec::new();
        for index in 0..6 {
            // Même identifiant suggéré que le provider personnalisé
            // existant : le backend doit générer un id unique et préserver
            // l'existant, sans LIMIT ni ON CONFLICT DO UPDATE.
            let suggested = match index {
                0 | 1 => Some("personnalise"),
                2 | 3 => Some("catalogue"),
                _ => None,
            };
            let created = db
                .create_provider(
                    suggested,
                    &format!("Provider {index}"),
                    "openai",
                    &format!("http://127.0.0.1:{}/v1", 8800 + index),
                    true,
                )
                .expect("création");
            assert!(
                unique_ids.insert(created.id.clone()),
                "identifiant dupliqué : {}",
                created.id
            );
            ids.push(created.id);

            // Snapshot avant/après : aucun provider existant n'est modifié.
            let current = db.list_providers().expect("liste");
            for snapshot in &existing {
                assert_eq!(
                    current.iter().find(|entry| entry.id == snapshot.id),
                    Some(snapshot),
                    "le provider existant {} a été modifié",
                    snapshot.id
                );
            }
        }
        created_ids = ids;
        assert_eq!(db.list_providers().expect("liste").len(), 7);
    }

    // Rechargement complet depuis le fichier : les 6 providers sont là.
    let reopened = Db::open(&path).expect("réouverture");
    let reloaded = reopened.list_providers().expect("liste");
    assert_eq!(reloaded.len(), 7);
    for id in &created_ids {
        assert!(
            reloaded.iter().any(|provider| provider.id == *id),
            "provider {id} perdu au rechargement"
        );
    }
    let slots: HashSet<&str> = reloaded
        .iter()
        .map(|provider| provider.id.as_str())
        .collect();
    assert_eq!(
        slots.len(),
        7,
        "les slots de trousseau doivent être distincts"
    );

    // Modification ciblée : id et created_at stables, les autres intacts.
    let updated_target = reloaded
        .iter()
        .find(|provider| provider.id == created_ids[0])
        .expect("cible")
        .clone();
    let before_update = reloaded.clone();
    let updated = reopened
        .update_provider(
            &updated_target.id,
            "Provider 0 renommé",
            &updated_target.protocol,
            &updated_target.base_url,
            false,
        )
        .expect("mise à jour");
    assert_eq!(updated.id, updated_target.id);
    assert_eq!(updated.created_at, updated_target.created_at);
    assert!(!updated.enabled);
    let after_update = reopened.list_providers().expect("liste");
    for provider in &before_update {
        if provider.id == updated_target.id {
            continue;
        }
        assert_eq!(
            after_update.iter().find(|entry| entry.id == provider.id),
            Some(provider),
            "la modification de {} a affecté {}",
            updated_target.id,
            provider.id
        );
    }

    // Un id inconnu est refusé, jamais créé silencieusement.
    let before_missing = reopened.list_providers().expect("liste");
    assert!(reopened
        .update_provider(
            "inexistant",
            "Fantôme",
            "openai",
            "https://example.test/v1",
            true,
        )
        .is_err());
    assert_eq!(reopened.list_providers().expect("liste"), before_missing);

    // Deux créations avec le même id suggéré restent deux lignes distinctes.
    let first = reopened
        .create_provider(
            Some("doublon"),
            "Doublon A",
            "openai",
            "https://a.test/v1",
            true,
        )
        .expect("création A");
    let second = reopened
        .create_provider(
            Some("doublon"),
            "Doublon B",
            "openai",
            "https://b.test/v1",
            true,
        )
        .expect("création B");
    assert_ne!(first.id, second.id);
    assert_eq!(
        reopened
            .get_provider(&first.id)
            .expect("lecture")
            .expect("présent"),
        first
    );
}

#[test]
fn attend_au_lieu_d_echouer_sur_base_verrouillee() {
    // Sans busy_timeout, toute écriture concurrente renvoie SQLITE_BUSY :
    // c'est ce qui faisait échouer les commandes pendant qu'un agent
    // écrivait sa sortie. La connexion doit attendre au moins 1 seconde.
    let db = db();
    let connection = db.lock().expect("verrou");
    let timeout: i64 = connection
        .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
        .expect("busy_timeout");
    assert!(timeout >= 1_000, "busy_timeout trop court : {timeout} ms");
}

#[test]
fn galerie_images_versionnee_et_filtrable() {
    let db = db();
    assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
    let image = db
        .insert_image(
            "/tmp/galerie-image.png",
            "un renard",
            "comfyui",
            "sd.safetensors",
            512,
            768,
            1234,
        )
        .expect("insertion");
    assert_eq!(image.width, 512);
    assert_eq!(image.height, 768);
    assert_eq!(db.list_images(None).expect("liste").len(), 1);
    assert!(db.list_images(Some("a1111")).expect("filtre").is_empty());
    assert_eq!(db.list_images(Some("comfyui")).expect("filtre").len(), 1);
    db.set_image_favorite(&image.id, true).expect("favori");
    assert!(db.get_image(&image.id).expect("fiche").unwrap().favorite);
    // Idempotent : réenregistrer le même chemin met à jour la fiche.
    let same = db
        .insert_image(
            "/tmp/galerie-image.png",
            "un renard roux",
            "comfyui",
            "sd.safetensors",
            512,
            768,
            1234,
        )
        .expect("mise à jour");
    assert_eq!(same.id, image.id);
    assert_eq!(db.list_images(None).expect("liste").len(), 1);
    db.delete_image(&image.id).expect("suppression");
    assert!(db.list_images(None).expect("liste").is_empty());
}

/// Test manuel sur une copie de base réelle :
/// `cp ~/.local/share/glm-desktop/glm.db /tmp/glm-copie.db`
/// `GLM_TEST_DB=/tmp/glm-copie.db cargo test -p glm-memory manual_migrates_copy -- --ignored --nocapture`
#[test]
#[ignore = "test manuel : fournir GLM_TEST_DB (copie de la base réelle)"]
fn manual_migrates_copy() {
    let Ok(path) = std::env::var("GLM_TEST_DB") else {
        eprintln!("GLM_TEST_DB absent : test ignoré.");
        return;
    };
    let db = Db::open(&path).expect("migration");
    eprintln!(
        "version après migration : {}",
        db.schema_version().expect("version")
    );
    eprintln!(
        "documents : {}, chunks : {}",
        db.document_stats(0).expect("stats").documents,
        db.document_stats(0).expect("stats").chunks
    );
    assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
    let documents = db.list_documents().expect("documents");
    eprintln!("{} document(s) lisible(s)", documents.len());
    drop(db);
    let reopened = Db::open(&path).expect("réouverture");
    assert_eq!(reopened.schema_version().expect("version"), SCHEMA_VERSION);
}

#[test]
fn migration_v15_is_idempotent_and_creates_document_tables() {
    let directory = tempfile::tempdir().expect("répertoire");
    let path = directory.path().join(DATABASE_FILE);
    {
        let db = Db::open(&path).expect("base");
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
        db.set_setting("documents.inject", "true").expect("réglage");
    }
    // Rejouer la migration sur la même base ne casse rien.
    {
        let db = Db::open(&path).expect("réouverture");
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
        assert_eq!(
            db.get_setting("documents.inject")
                .expect("lecture")
                .as_deref(),
            Some("true")
        );
        let connection = db.lock().expect("verrou");
        connection
            .execute_batch(MIGRATION_V15)
            .expect("migration idempotente");
        for table in ["documents", "document_chunks", "embedding_cache"] {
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
}

#[test]
fn stores_documents_chunks_vectors_and_stats() {
    let db = db();
    let document = db
        .upsert_document(
            "/tmp/guide.md",
            "guide.md",
            "text",
            120,
            42,
            None,
            Some("Guide"),
        )
        .expect("document");
    assert_eq!(document.status, "indexing");
    let vector = vec![0.1f32, 0.2, 0.3];
    let drafts = vec![DocumentChunkDraft {
        content: "Le channel RAG de test.".into(),
        section: Some("Introduction".into()),
        page: Some(2),
        chars: 23,
        content_hash: "hash-1".into(),
        embedding: Some(vector.clone()),
        embed_model: Some("test-model".into()),
    }];
    db.replace_document_chunks(&document.id, &drafts, Some("test-model"))
        .expect("chunks");
    let stored = db
        .get_document(&document.id)
        .expect("lecture")
        .expect("doc");
    assert_eq!(stored.status, "ready");
    assert_eq!(stored.chunk_count, 1);
    assert_eq!(stored.title.as_deref(), Some("Guide"));

    let vectors = db
        .document_chunk_vectors(Some("test-model"))
        .expect("vecteurs");
    assert_eq!(vectors.len(), 1);
    assert_eq!(vectors[0].embedding, vector);
    assert_eq!(vectors[0].page, Some(2));

    let hits = db
        .search_document_chunks_fts("RAG", 5)
        .expect("recherche FTS");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].name, "guide.md");

    // Filtre par document (recherche plein texte et vecteurs).
    assert_eq!(
        db.search_document_chunks_fts_filtered("RAG", 5, Some(&document.id))
            .expect("fts filtrée")
            .len(),
        1
    );
    assert!(db
        .search_document_chunks_fts_filtered("RAG", 5, Some("autre-doc"))
        .expect("fts autre")
        .is_empty());
    assert_eq!(
        db.document_chunk_vectors_filtered(Some("test-model"), Some(&document.id))
            .expect("vecteurs filtrés")
            .len(),
        1
    );
    assert!(db
        .document_chunk_vectors_filtered(Some("test-model"), Some("autre-doc"))
        .expect("vecteurs autre")
        .is_empty());
    // Filtre par type de document (`kind`).
    assert_eq!(
        db.search_document_chunks_fts_scoped("RAG", 5, None, Some("text"))
            .expect("fts kind")
            .len(),
        1
    );
    assert!(db
        .search_document_chunks_fts_scoped("RAG", 5, None, Some("pdf"))
        .expect("fts kind autre")
        .is_empty());
    assert_eq!(
        db.document_chunk_vectors_scoped(Some("test-model"), None, Some("text"))
            .expect("vecteurs kind")
            .len(),
        1
    );
    assert!(db
        .document_chunk_vectors_scoped(Some("test-model"), None, Some("pdf"))
        .expect("vecteurs kind autre")
        .is_empty());

    let stats = db.document_stats(1_000).expect("stats");
    assert_eq!(stats.documents, 1);
    assert_eq!(stats.chunks, 1);
    assert_eq!(stats.embedded_chunks, 1);

    db.delete_document(&document.id).expect("suppression");
    assert!(db.list_documents().expect("liste").is_empty());
    assert!(db
        .search_document_chunks_fts("RAG", 5)
        .expect("recherche")
        .is_empty());
}

#[test]
fn embedding_cache_roundtrip_is_scoped_by_model() {
    let db = db();
    assert_eq!(
        db.embedding_cache_get("hash", "model-a").expect("lecture"),
        None
    );
    db.embedding_cache_put("hash", "model-a", &[1.0, 0.0])
        .expect("écriture");
    assert_eq!(
        db.embedding_cache_get("hash", "model-a").expect("lecture"),
        Some(vec![1.0, 0.0])
    );
    assert_eq!(
        db.embedding_cache_get("hash", "model-b").expect("lecture"),
        None
    );
}

#[test]
fn hybrid_message_search_prefers_semantically_close_candidate() {
    let db = db();
    let session = db.create_session("chat", None, "glm").expect("session");
    for content in [
        "Le marsupial bondit dans la forêt.",
        "Le kangourou est un marsupial d'Australie.",
        "La politique budgétaire reste prudente.",
    ] {
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content,
            reasoning: None,
            model: None,
        })
        .expect("message");
    }
    let found = db
        .search_messages_hybrid("marsupial", 2)
        .expect("recherche hybride");
    assert!(!found.is_empty());
    assert!(found[0].content.contains("marsupial"));
    let plain = db.search_messages("marsupial", 5).expect("recherche");
    assert!(plain
        .iter()
        .any(|message| message.content.contains("marsupial")));
}

#[test]
fn creates_and_lists_sessions() {
    let db = db();
    let session = db
        .create_session(DEFAULT_SESSION_TITLE, None, "glm")
        .expect("création");
    let sessions = db.list_sessions().expect("liste");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, session.id);
    assert_eq!(sessions[0].title, DEFAULT_SESSION_TITLE);
}

#[test]
fn renames_and_deletes_session() {
    let db = db();
    let session = db.create_session("titre", None, "glm").expect("création");
    db.rename_session(&session.id, "nouveau titre")
        .expect("renommage");
    assert_eq!(
        db.require_session(&session.id).expect("session").title,
        "nouveau titre"
    );
    db.delete_session(&session.id).expect("suppression");
    assert!(db.list_sessions().expect("liste").is_empty());
}

#[test]
fn appends_messages_in_order_and_cascades() {
    let db = db();
    let session = db.create_session("chat", None, "glm").expect("création");
    let first = db
        .append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "bonjour",
            reasoning: None,
            model: None,
        })
        .expect("message 1");
    let second = db
        .append_message(NewMessage {
            session_id: &session.id,
            role: "assistant",
            content: "salut",
            reasoning: Some("pensée"),
            model: Some("qwen"),
        })
        .expect("message 2");

    assert_eq!(first.seq, 1);
    assert_eq!(second.seq, 2);
    assert_eq!(db.list_messages(&session.id).expect("liste").len(), 2);

    db.delete_session(&session.id).expect("suppression");
    assert!(db.list_messages(&session.id).expect("liste").is_empty());
}

#[test]
fn updates_message_and_truncates_after() {
    let db = db();
    let session = db.create_session("chat", None, "glm").expect("création");
    for (role, content) in [("user", "un"), ("assistant", "deux"), ("user", "trois")] {
        db.append_message(NewMessage {
            session_id: &session.id,
            role,
            content,
            reasoning: None,
            model: None,
        })
        .expect("message");
    }
    let messages = db.list_messages(&session.id).expect("liste");
    db.update_message(
        &messages[1].id,
        "deux bis",
        Some("raison"),
        Some(1),
        Some(2),
    )
    .expect("mise à jour");
    db.delete_messages_after(&session.id, messages[1].seq)
        .expect("troncature");

    let remaining = db.list_messages(&session.id).expect("liste");
    assert_eq!(remaining.len(), 2);
    assert_eq!(remaining[1].content, "deux bis");
    assert_eq!(remaining[1].reasoning.as_deref(), Some("raison"));
}

#[test]
fn branches_session_up_to_message() {
    let db = db();
    let session = db
        .create_session("original", None, "glm")
        .expect("création");
    for content in ["un", "deux", "trois"] {
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content,
            reasoning: None,
            model: None,
        })
        .expect("message");
    }
    let messages = db.list_messages(&session.id).expect("liste");
    let branch = db
        .branch_session(&session.id, &messages[1].id)
        .expect("branche");

    assert!(branch.title.starts_with("Branche — "));
    let copied = db.list_messages(&branch.id).expect("liste branche");
    assert_eq!(copied.len(), 2);
    assert_eq!(copied[1].content, "deux");
    assert_eq!(db.list_messages(&session.id).expect("original").len(), 3);
}

#[test]
fn persists_across_reopen() {
    let directory = tempfile::tempdir().expect("répertoire temporaire");
    let path = directory.path().join(DATABASE_FILE);
    {
        let db = Db::open(&path).expect("ouverture");
        let session = db
            .create_session("persistante", None, "glm")
            .expect("création");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "toujours là",
            reasoning: None,
            model: None,
        })
        .expect("message");
    }
    let db = Db::open(&path).expect("réouverture");
    let sessions = db.list_sessions().expect("liste");
    assert_eq!(sessions.len(), 1);
    assert_eq!(
        db.list_messages(&sessions[0].id).expect("messages")[0].content,
        "toujours là"
    );
}

#[test]
fn rejects_unknown_session() {
    let db = db();
    assert!(matches!(
        db.require_session("absente"),
        Err(MemoryError::SessionNotFound(_))
    ));
}
