//! Mémoires, RAG de messages et recherche.

use super::*;

impl Db {
    pub fn add_memory(
        &self,
        content: &str,
        scope: &str,
        bot_id: Option<&str>,
        session_id: Option<&str>,
    ) -> Result<MemoryItem, MemoryError> {
        let content = content.trim();
        if content.is_empty() {
            return Err(MemoryError::Invalid("mémoire vide".into()));
        }
        let now = now_ms();
        let item = MemoryItem {
            id: uuid::Uuid::new_v4().to_string(),
            content: content.to_string(),
            scope: scope.to_string(),
            bot_id: bot_id.map(str::to_string),
            session_id: session_id.map(str::to_string),
            pinned: false,
            created_at: now,
            updated_at: now,
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO memories
                (id, content, scope, bot_id, session_id, pinned, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?6)",
            params![
                item.id,
                item.content,
                item.scope,
                item.bot_id,
                item.session_id,
                item.created_at
            ],
        )?;
        Ok(item)
    }

    pub fn list_memories(&self, limit: u32) -> Result<Vec<MemoryItem>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, content, scope, bot_id, session_id, pinned, created_at, updated_at
             FROM memories ORDER BY pinned DESC, created_at DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], map_memory)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Mémoire d'un bot uniquement (jamais la mémoire utilisateur).
    pub fn list_bot_memories(
        &self,
        bot_id: &str,
        query: Option<&str>,
        limit: u32,
    ) -> Result<Vec<MemoryItem>, MemoryError> {
        let connection = self.lock()?;
        let needle = query.map(normalize_user_memory).unwrap_or_default();
        // Filtre en Rust pour rester compatible avec toutes les versions SQLite.
        let mut statement = connection.prepare(
            "SELECT id, content, scope, bot_id, session_id, pinned, created_at, updated_at
             FROM memories
             WHERE bot_id = ?1
             ORDER BY pinned DESC, updated_at DESC, created_at DESC
             LIMIT ?2",
        )?;
        let rows = statement.query_map(
            params![bot_id, limit.saturating_mul(4).max(limit)],
            map_memory,
        )?;
        let mut items = Vec::new();
        for row in rows {
            let item = row?;
            if needle.is_empty() || normalize_user_memory(&item.content).contains(&needle) {
                items.push(item);
            }
            if items.len() >= limit as usize {
                break;
            }
        }
        Ok(items)
    }

    pub fn delete_memory(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let deleted = connection.execute("DELETE FROM memories WHERE id = ?1", [id])?;
        if deleted == 0 {
            return Err(MemoryError::MemoryNotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn update_memory(&self, id: &str, content: &str) -> Result<MemoryItem, MemoryError> {
        let content = content.trim();
        if content.is_empty() {
            return Err(MemoryError::Invalid("mémoire vide".into()));
        }
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE memories SET content = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, content, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::MemoryNotFound(id.to_string()));
        }
        let item = connection.query_row(
            "SELECT id, content, scope, bot_id, session_id, pinned, created_at, updated_at
             FROM memories WHERE id = ?1",
            [id],
            map_memory,
        )?;
        Ok(item)
    }

    pub fn toggle_memory_pin(&self, id: &str) -> Result<bool, MemoryError> {
        let connection = self.lock()?;
        let current: i64 = connection
            .query_row("SELECT pinned FROM memories WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or_else(|| MemoryError::MemoryNotFound(id.to_string()))?;
        let next = if current == 0 { 1 } else { 0 };
        connection.execute(
            "UPDATE memories SET pinned = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, next, now_ms()],
        )?;
        Ok(next != 0)
    }

    pub fn clear_bot_memories(&self, bot_id: &str) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let deleted = connection.execute("DELETE FROM memories WHERE bot_id = ?1", [bot_id])?;
        Ok(deleted)
    }

    /// Recherche les mémoires pertinentes (globales + celles du bot).
    pub fn search_memories(
        &self,
        query: &str,
        bot_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<MemoryItem>, MemoryError> {
        let Some(fts) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT m.id, m.content, m.scope, m.bot_id, m.session_id, m.pinned,
                    m.created_at, m.updated_at
             FROM memories_fts f JOIN memories m ON m.rowid = f.rowid
             WHERE memories_fts MATCH ?1
               AND (m.scope = 'global' OR m.bot_id = ?2)
             ORDER BY m.pinned DESC, bm25(memories_fts) LIMIT ?3",
        )?;
        let rows = statement.query_map(params![fts, bot_id.unwrap_or(""), limit], map_memory)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    // ---- Mémoire persistante utilisateur ---------------------------------

    /// Liste les souvenirs de l'utilisateur (pinned d'abord, puis importance
    /// et récence), avec recherche insensible aux accents.
    pub fn user_memory_list(&self, search: Option<&str>) -> Result<Vec<UserMemory>, MemoryError> {
        let connection = self.lock()?;
        let needle = search.map(normalize_user_memory).unwrap_or_default();
        let mut statement = connection.prepare(
            "SELECT id, content, category, importance, pinned, source,
                    created_at, updated_at, last_used_at
             FROM user_memories
             WHERE (?1 = '' OR normalized LIKE '%' || ?1 || '%')
             ORDER BY pinned DESC, importance DESC, updated_at DESC",
        )?;
        let rows = statement.query_map([needle], map_user_memory)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Ajoute ou fusionne un souvenir. Les doublons exacts (contenu normalisé)
    /// et quasi identiques (Jaccard ≥ 0,8) sont fusionnés au lieu d'être
    /// dupliqués. Retourne l'entrée finale.
    pub fn user_memory_upsert(
        &self,
        content: &str,
        category: &str,
        importance: i64,
        source: &str,
    ) -> Result<UserMemory, MemoryError> {
        let content = content.trim();
        if content.is_empty() {
            return Err(MemoryError::Invalid("mémoire vide".into()));
        }
        if content.chars().count() > USER_MEMORY_MAX_CHARS {
            return Err(MemoryError::Invalid(format!(
                "mémoire trop longue (max {USER_MEMORY_MAX_CHARS} caractères)"
            )));
        }
        let category = normalize_category(category);
        let importance = importance.clamp(1, 5);
        let source = if source == "auto" { "auto" } else { "manual" };
        let normalized = normalize_user_memory(content);
        let now = now_ms();

        let connection = self.lock()?;
        let existing = connection
            .query_row(
                "SELECT id, content, category, importance, pinned, source,
                        created_at, updated_at, last_used_at
                 FROM user_memories WHERE normalized = ?1 LIMIT 1",
                [&normalized],
                map_user_memory,
            )
            .optional()?;

        let candidate = match existing {
            Some(item) => Some(item),
            None => {
                let mut statement = connection.prepare(
                    "SELECT id, content, category, importance, pinned, source,
                            created_at, updated_at, last_used_at
                     FROM user_memories",
                )?;
                let rows = statement.query_map([], map_user_memory)?;
                let mut best: Option<(f64, UserMemory)> = None;
                for row in rows {
                    let item = row?;
                    let score =
                        memory_similarity(&normalized, &normalize_user_memory(&item.content));
                    if score >= 0.8
                        && best
                            .as_ref()
                            .map(|(value, _)| score > *value)
                            .unwrap_or(true)
                    {
                        best = Some((score, item));
                    }
                }
                best.map(|(_, item)| item)
            }
        };

        if let Some(item) = candidate {
            let keep_longer = content.chars().count() > item.content.chars().count();
            let merged_content = if keep_longer {
                content.to_string()
            } else {
                item.content.clone()
            };
            let merged_category = if item.category == "fact" {
                category
            } else {
                item.category.clone()
            };
            connection.execute(
                "UPDATE user_memories
                 SET content = ?2, normalized = ?3, category = ?4, importance = ?5,
                     updated_at = ?6
                 WHERE id = ?1",
                params![
                    item.id,
                    merged_content,
                    normalize_user_memory(&merged_content),
                    merged_category,
                    item.importance.max(importance),
                    now
                ],
            )?;
            return connection
                .query_row(
                    "SELECT id, content, category, importance, pinned, source,
                            created_at, updated_at, last_used_at
                     FROM user_memories WHERE id = ?1",
                    [&item.id],
                    map_user_memory,
                )
                .map_err(Into::into);
        }

        let item = UserMemory {
            id: uuid::Uuid::new_v4().to_string(),
            content: content.to_string(),
            category,
            importance,
            pinned: false,
            source: source.to_string(),
            created_at: now,
            updated_at: now,
            last_used_at: None,
        };
        connection.execute(
            "INSERT INTO user_memories
                (id, content, normalized, category, importance, pinned, source,
                 created_at, updated_at, last_used_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?7, NULL)",
            params![
                item.id,
                item.content,
                normalized,
                item.category,
                item.importance,
                item.source,
                now
            ],
        )?;
        Ok(item)
    }

    pub fn user_memory_delete(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let deleted = connection.execute("DELETE FROM user_memories WHERE id = ?1", [id])?;
        if deleted == 0 {
            return Err(MemoryError::MemoryNotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn user_memory_toggle_pin(&self, id: &str) -> Result<bool, MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE user_memories SET pinned = 1 - pinned, updated_at = ?2 WHERE id = ?1",
            params![id, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::MemoryNotFound(id.to_string()));
        }
        let pinned: i64 = connection.query_row(
            "SELECT pinned FROM user_memories WHERE id = ?1",
            [id],
            |row| row.get(0),
        )?;
        Ok(pinned != 0)
    }

    pub fn user_memory_clear(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        Ok(connection.execute("DELETE FROM user_memories", [])?)
    }

    /// Mémoires à injecter (pinned puis importance/récence), sous un budget
    /// approximatif en caractères (~4 caractères par token).
    pub fn user_memories_for_prompt(
        &self,
        max_chars: usize,
    ) -> Result<Vec<UserMemory>, MemoryError> {
        let items = self.user_memory_list(None)?;
        let mut selected = Vec::new();
        let mut used = 0usize;
        for item in items {
            let length = item.content.chars().count() + 3;
            if !selected.is_empty() && used + length > max_chars {
                break;
            }
            used += length;
            selected.push(item);
        }
        Ok(selected)
    }

    pub fn touch_user_memories(&self, ids: &[String]) -> Result<(), MemoryError> {
        if ids.is_empty() {
            return Ok(());
        }
        let now = now_ms();
        let connection = self.lock()?;
        for id in ids {
            connection.execute(
                "UPDATE user_memories SET last_used_at = ?2 WHERE id = ?1",
                params![id, now],
            )?;
        }
        Ok(())
    }

    /// Stocke (ou remplace) l'embedding d'un souvenir utilisateur.
    pub fn user_memory_set_embedding(
        &self,
        id: &str,
        embed_model: &str,
        embedding: &[f32],
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE user_memories SET embedding = ?2, embed_model = ?3 WHERE id = ?1",
            params![id, vector_to_blob(embedding), embed_model],
        )?;
        if updated == 0 {
            return Err(MemoryError::MemoryNotFound(id.to_string()));
        }
        Ok(())
    }

    /// Vecteurs stockés, éventuellement filtrés par modèle d'embedding.
    pub fn user_memory_vectors(
        &self,
        model: Option<&str>,
    ) -> Result<Vec<UserMemoryVector>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, content, category, importance, pinned, source,
                    created_at, updated_at, last_used_at, embedding, embed_model
             FROM user_memories
             WHERE embedding IS NOT NULL
               AND (?1 IS NULL OR embed_model = ?1)
             ORDER BY pinned DESC, importance DESC, updated_at DESC",
        )?;
        let rows = statement.query_map([model], |row| {
            let blob: Vec<u8> = row.get(9)?;
            Ok(UserMemoryVector {
                memory: map_user_memory(row)?,
                embedding: blob_to_vector(&blob),
                embed_model: row.get::<_, Option<String>>(10)?.unwrap_or_default(),
            })
        })?;
        let mut vectors = Vec::new();
        for row in rows {
            vectors.push(row?);
        }
        Ok(vectors)
    }

    /// Souvenirs dont l'embedding est absent ou lié à un autre modèle.
    pub fn user_memory_ids_needing_embedding(
        &self,
        model: &str,
    ) -> Result<Vec<(String, String)>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, content FROM user_memories
             WHERE embedding IS NULL OR embed_model IS NULL OR embed_model != ?1
             ORDER BY updated_at DESC",
        )?;
        let rows = statement.query_map([model], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Identifiants classés par BM25 FTS5 sur le contenu des souvenirs.
    pub fn user_memory_search_fts(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<String>, MemoryError> {
        let Some(fts) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT m.id
             FROM user_memories_fts f JOIN user_memories m ON m.rowid = f.rowid
             WHERE user_memories_fts MATCH ?1
             ORDER BY bm25(user_memories_fts), m.rowid ASC LIMIT ?2",
        )?;
        let rows = statement.query_map(params![fts, limit], |row| row.get::<_, String>(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        Ok(ids)
    }

    /// Récupère des souvenirs dans l'ordre demandé (les identifiants absents
    /// sont ignorés).
    pub fn user_memory_by_ids(&self, ids: &[String]) -> Result<Vec<UserMemory>, MemoryError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, content, category, importance, pinned, source,
                    created_at, updated_at, last_used_at
             FROM user_memories",
        )?;
        let rows = statement.query_map([], map_user_memory)?;
        let mut by_id = HashMap::new();
        for row in rows {
            let item = row?;
            by_id.insert(item.id.clone(), item);
        }
        Ok(ids
            .iter()
            .filter_map(|id| by_id.remove(id))
            .collect::<Vec<_>>())
    }

    /// Remplace les sources auto-RAG d'un message assistant.
    pub fn save_message_rag_sources(
        &self,
        message_id: &str,
        sources: &[RagSource],
    ) -> Result<(), MemoryError> {
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM message_rag_sources WHERE message_id = ?1",
            [message_id],
        )?;
        for source in sources {
            transaction.execute(
                "INSERT OR REPLACE INTO message_rag_sources
                    (message_id, document_id, name, path, chunk_id, seq, page, section, score, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    message_id,
                    source.document_id,
                    source.name,
                    source.path,
                    source.chunk_id,
                    source.seq,
                    source.page.map(|value| value as i64),
                    source.section,
                    source.score,
                    now
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Sources auto-RAG des messages d'une session (ordre chronologique).
    pub fn list_message_rag_sources(
        &self,
        session_id: &str,
    ) -> Result<Vec<MessageRagSource>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT s.message_id, s.document_id, s.name, s.path, s.chunk_id,
                    s.seq, s.page, s.section, s.score
             FROM message_rag_sources s
             JOIN messages m ON m.id = s.message_id
             WHERE m.session_id = ?1
             ORDER BY m.seq ASC, s.seq ASC",
        )?;
        let rows = statement.query_map([session_id], |row| {
            Ok(MessageRagSource {
                message_id: row.get(0)?,
                source: RagSource {
                    document_id: row.get(1)?,
                    name: row.get(2)?,
                    path: row.get(3)?,
                    chunk_id: row.get(4)?,
                    seq: row.get(5)?,
                    page: row.get::<_, Option<i64>>(6)?.map(|value| value as u32),
                    section: row.get(7)?,
                    score: row.get(8)?,
                },
            })
        })?;
        let mut sources = Vec::new();
        for row in rows {
            sources.push(row?);
        }
        Ok(sources)
    }

    /// Compteurs de l'index mémoire utilisateur : (total, avec embedding).
    pub fn user_memory_index_stats(&self) -> Result<(u64, u64), MemoryError> {
        let connection = self.lock()?;
        let total: i64 =
            connection.query_row("SELECT COUNT(*) FROM user_memories", [], |row| row.get(0))?;
        let embedded: i64 = connection.query_row(
            "SELECT COUNT(*) FROM user_memories WHERE embedding IS NOT NULL",
            [],
            |row| row.get(0),
        )?;
        Ok((total as u64, embedded as u64))
    }

    /// Recherche plein texte dans l'historique des messages.
    pub fn search_messages(&self, query: &str, limit: u32) -> Result<Vec<Message>, MemoryError> {
        self.search_messages_scoped(query, limit, None, None, None)
    }

    /// Recherche FTS5 filtrée par session et/ou fenêtre temporelle (`since_ms`/`until_ms`).
    pub fn search_messages_scoped(
        &self,
        query: &str,
        limit: u32,
        session_id: Option<&str>,
        since_ms: Option<i64>,
        until_ms: Option<i64>,
    ) -> Result<Vec<Message>, MemoryError> {
        let Some(fts) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let session_id = session_id.map(str::trim).filter(|value| !value.is_empty());
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT m.id, m.session_id, m.role, m.content, m.reasoning, m.model,
                    m.tokens_in, m.tokens_out, m.created_at, m.seq, m.provider_id, m.cost_usd,
                    m.skills
             FROM messages_fts f JOIN messages m ON m.rowid = f.rowid
             WHERE messages_fts MATCH ?1
               AND (?3 IS NULL OR m.session_id = ?3)
               AND (?4 IS NULL OR m.created_at >= ?4)
               AND (?5 IS NULL OR m.created_at <= ?5)
             ORDER BY bm25(messages_fts) LIMIT ?2",
        )?;
        let rows = statement.query_map(
            params![fts, limit.clamp(1, 200), session_id, since_ms, until_ms],
            map_message,
        )?;
        let mut messages = Vec::new();
        for row in rows {
            messages.push(row?);
        }
        Ok(messages)
    }

    /// Variante hybride de `search_messages` : les candidats BM25 sont
    /// reréordonnés par cosinus d'un embedding local déterministe, puis fusion
    /// RRF. Aucun embedding de message n'est persisté et l'API existante reste
    /// inchangée.
    pub fn search_messages_hybrid(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<Message>, MemoryError> {
        self.search_messages_hybrid_scoped(query, limit, None, None, None)
    }

    pub fn search_messages_hybrid_scoped(
        &self,
        query: &str,
        limit: u32,
        session_id: Option<&str>,
        since_ms: Option<i64>,
        until_ms: Option<i64>,
    ) -> Result<Vec<Message>, MemoryError> {
        let candidates = self.search_messages_scoped(
            query,
            limit.saturating_mul(4).max(limit),
            session_id,
            since_ms,
            until_ms,
        )?;
        if candidates.is_empty() {
            return Ok(Vec::new());
        }
        let query_vector = local_embedding(query);
        let mut scored: Vec<(String, f32)> = candidates
            .iter()
            .map(|message| {
                (
                    message.id.clone(),
                    cosine_similarity(&query_vector, &local_embedding(&message.content)),
                )
            })
            .collect();
        scored.sort_by(|left, right| {
            right
                .1
                .partial_cmp(&left.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let fts_order: Vec<String> = candidates
            .iter()
            .map(|message| message.id.clone())
            .collect();
        let vector_order: Vec<String> = scored.into_iter().map(|(id, _)| id).collect();
        let fused = reciprocal_rank_fusion(&[fts_order, vector_order], limit as usize);
        let by_id: std::collections::HashMap<String, Message> = candidates
            .into_iter()
            .map(|message| (message.id.clone(), message))
            .collect();
        Ok(fused
            .into_iter()
            .filter_map(|(id, _)| by_id.get(&id).cloned())
            .collect())
    }
    // ---- Serveurs MCP ---------------------------------------------------
}
