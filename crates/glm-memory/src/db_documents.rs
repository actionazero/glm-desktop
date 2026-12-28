//! Serveurs MCP, pièces jointes, documents et cache d'embeddings.

use super::*;

impl Db {
    pub fn list_mcp_servers(&self) -> Result<Vec<McpServer>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, command, args, env, transport, enabled, created_at
             FROM mcp_servers ORDER BY created_at ASC, name ASC",
        )?;
        let rows = statement.query_map([], map_mcp_server)?;
        let mut servers = Vec::new();
        for row in rows {
            servers.push(row?);
        }
        Ok(servers)
    }

    pub fn get_mcp_server(&self, id: &str) -> Result<Option<McpServer>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, command, args, env, transport, enabled, created_at
                 FROM mcp_servers WHERE id = ?1",
                [id],
                map_mcp_server,
            )
            .optional()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_mcp_server(
        &self,
        id: Option<&str>,
        name: &str,
        command: &str,
        args: &[String],
        env: &std::collections::BTreeMap<String, String>,
        transport: &str,
        enabled: bool,
    ) -> Result<McpServer, MemoryError> {
        let name = name.trim();
        let command = command.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("nom de serveur vide".into()));
        }
        if command.is_empty() {
            return Err(MemoryError::Invalid("commande vide".into()));
        }
        let id = id
            .map(str::to_string)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO mcp_servers (id, name, command, args, env, transport, enabled, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                command = excluded.command,
                args = excluded.args,
                env = excluded.env,
                transport = excluded.transport,
                enabled = excluded.enabled",
            params![
                id,
                name,
                command,
                serde_json::to_string(args).unwrap_or_else(|_| "[]".into()),
                serde_json::to_string(env).unwrap_or_else(|_| "{}".into()),
                transport,
                if enabled { 1 } else { 0 },
                now
            ],
        )?;
        drop(connection);
        self.get_mcp_server(&id)?
            .ok_or_else(|| MemoryError::Invalid("serveur introuvable".into()))
    }

    pub fn delete_mcp_server(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM mcp_servers WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Insère les deux serveurs par défaut s'ils n'existent pas.
    pub fn seed_mcp_defaults(&self, executable: &str, home: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let now = now_ms();
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('glm-builtin', 'GLM (intégré)', ?1, ?2, '{}', 'stdio', 1, ?3)",
            params![
                executable,
                serde_json::to_string(&["--mcp"]).unwrap_or_else(|_| "[]".into()),
                now
            ],
        )?;
        let args = serde_json::to_string(&["-y", "@modelcontextprotocol/server-filesystem", home])
            .unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('filesystem', 'Filesystem', 'npx', ?1, '{}', 'stdio', 1, ?2)",
            params![args, now],
        )?;
        let browser_args = serde_json::to_string(&["-y", "@playwright/mcp@latest"])
            .unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('playwright', 'Playwright (navigateur)', 'npx', ?1, '{}', 'stdio', 1, ?2)",
            params![browser_args, now],
        )?;
        let context7_args =
            serde_json::to_string(&["-y", "@upstash/context7-mcp"]).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('context7', 'Context7 (docs à jour)', 'npx', ?1, '{}', 'stdio', 1, ?2)",
            params![context7_args, now],
        )?;
        let sequential_thinking_args =
            serde_json::to_string(&["-y", "@modelcontextprotocol/server-sequential-thinking"])
                .unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('sequential-thinking', 'Sequential Thinking', 'npx', ?1, '{}', 'stdio', 1, ?2)",
            params![sequential_thinking_args, now],
        )?;
        let memory_args = serde_json::to_string(&["-y", "@modelcontextprotocol/server-memory"])
            .unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('memory', 'Memory (graphe)', 'npx', ?1, '{}', 'stdio', 1, ?2)",
            params![memory_args, now],
        )?;
        let fetch_args =
            serde_json::to_string(&["mcp-server-fetch"]).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('fetch', 'Fetch (lecture web)', 'uvx', ?1, '{}', 'stdio', 1, ?2)",
            params![fetch_args, now],
        )?;
        let git_args = serde_json::to_string(&["mcp-server-git"]).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('git', 'Git', 'uvx', ?1, '{}', 'stdio', 1, ?2)",
            params![git_args, now],
        )?;
        let time_args = serde_json::to_string(&["mcp-server-time"]).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('time', 'Time (fuseaux)', 'uvx', ?1, '{}', 'stdio', 1, ?2)",
            params![time_args, now],
        )?;
        Ok(())
    }

    // ---- Pièces jointes -------------------------------------------------

    pub fn add_attachment(
        &self,
        session_id: &str,
        name: &str,
        path: &str,
        kind: &str,
        size: u64,
        text: &str,
    ) -> Result<Attachment, MemoryError> {
        self.require_session(session_id)?;
        let attachment = Attachment {
            id: uuid::Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            name: name.to_string(),
            path: path.to_string(),
            kind: kind.to_string(),
            size,
            chars: text.chars().count() as u64,
            created_at: now_ms(),
        };
        let chunks = chunk_text(text);
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO attachments (id, session_id, name, path, kind, size, chars, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                attachment.id,
                attachment.session_id,
                attachment.name,
                attachment.path,
                attachment.kind,
                attachment.size as i64,
                attachment.chars as i64,
                attachment.created_at
            ],
        )?;
        for (seq, chunk) in chunks.iter().enumerate() {
            transaction.execute(
                "INSERT INTO attachment_chunks (id, attachment_id, seq, content)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    attachment.id,
                    seq as i64,
                    chunk
                ],
            )?;
        }
        transaction.commit()?;
        Ok(attachment)
    }

    pub fn list_attachments(&self, session_id: &str) -> Result<Vec<Attachment>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, session_id, name, path, kind, size, chars, created_at
             FROM attachments WHERE session_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = statement.query_map([session_id], map_attachment)?;
        let mut attachments = Vec::new();
        for row in rows {
            attachments.push(row?);
        }
        Ok(attachments)
    }

    pub fn delete_attachment(&self, id: &str) -> Result<(), MemoryError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM attachment_chunks WHERE attachment_id = ?1",
            [id],
        )?;
        transaction.execute("DELETE FROM attachments WHERE id = ?1", [id])?;
        transaction.commit()?;
        Ok(())
    }

    /// Texte complet d'une pièce jointe (concaténation des extraits).
    pub fn attachment_text(&self, id: &str) -> Result<String, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT content FROM attachment_chunks WHERE attachment_id = ?1 ORDER BY seq ASC",
        )?;
        let rows = statement.query_map([id], |row| row.get::<_, String>(0))?;
        let mut parts = Vec::new();
        for row in rows {
            parts.push(row?);
        }
        Ok(parts.join("\n"))
    }

    /// Recherche les extraits pertinents d'une session (RAG avec citation).
    pub fn search_attachment_chunks(
        &self,
        query: &str,
        session_id: &str,
        limit: u32,
    ) -> Result<Vec<ChunkHit>, MemoryError> {
        let Some(fts) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT a.id, a.name, c.content
             FROM attachment_chunks_fts f
             JOIN attachment_chunks c ON c.rowid = f.rowid
             JOIN attachments a ON a.id = c.attachment_id
             WHERE attachment_chunks_fts MATCH ?1 AND a.session_id = ?2
             ORDER BY bm25(attachment_chunks_fts) LIMIT ?3",
        )?;
        let rows = statement.query_map(params![fts, session_id, limit], |row| {
            Ok(ChunkHit {
                attachment_id: row.get(0)?,
                name: row.get(1)?,
                content: row.get(2)?,
            })
        })?;
        let mut hits = Vec::new();
        for row in rows {
            hits.push(row?);
        }
        Ok(hits)
    }

    // ---- Documents RAG ---------------------------------------------------

    pub fn list_documents(&self) -> Result<Vec<Document>, MemoryError> {
        let connection = self.lock()?;
        let mut documents = {
            let mut statement = connection.prepare(
                "SELECT id, name, path, kind, size, chars, pages, title, status, error,
                        chunk_count, embed_model, created_at, updated_at, indexed_at, source_url
                 FROM documents ORDER BY updated_at DESC, name ASC",
            )?;
            let rows = statement.query_map([], map_document)?;
            let mut documents = Vec::new();
            for row in rows {
                documents.push(row?);
            }
            documents
        };
        attach_document_tags(&connection, &mut documents)?;
        Ok(documents)
    }

    pub fn get_document(&self, id: &str) -> Result<Option<Document>, MemoryError> {
        let connection = self.lock()?;
        let mut document: Option<Document> = connection
            .query_row(
                "SELECT id, name, path, kind, size, chars, pages, title, status, error,
                        chunk_count, embed_model, created_at, updated_at, indexed_at, source_url
                 FROM documents WHERE id = ?1",
                [id],
                map_document,
            )
            .optional()?;
        if let Some(document) = document.as_mut() {
            document.tags = document_tags_for(&connection, &document.id)?;
        }
        Ok(document)
    }

    pub fn document_by_path(&self, path: &str) -> Result<Option<Document>, MemoryError> {
        let connection = self.lock()?;
        let mut document: Option<Document> = connection
            .query_row(
                "SELECT id, name, path, kind, size, chars, pages, title, status, error,
                        chunk_count, embed_model, created_at, updated_at, indexed_at, source_url
                 FROM documents WHERE path = ?1",
                [path],
                map_document,
            )
            .optional()?;
        if let Some(document) = document.as_mut() {
            document.tags = document_tags_for(&connection, &document.id)?;
        }
        Ok(document)
    }

    /// Collections/étiquettes d'un document.
    pub fn list_document_tags(&self, document_id: &str) -> Result<Vec<String>, MemoryError> {
        let connection = self.lock()?;
        document_tags_for(&connection, document_id)
    }

    /// Toutes les collections utilisées, triées.
    pub fn list_all_document_tags(&self) -> Result<Vec<String>, MemoryError> {
        let connection = self.lock()?;
        let mut statement =
            connection.prepare("SELECT DISTINCT tag FROM document_tags ORDER BY tag ASC")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        let mut tags = Vec::new();
        for row in rows {
            tags.push(row?);
        }
        Ok(tags)
    }

    /// Remplace les étiquettes d'un document.
    pub fn set_document_tags(
        &self,
        document_id: &str,
        tags: &[String],
    ) -> Result<Vec<String>, MemoryError> {
        let normalized = normalize_document_tags(tags);
        let mut connection = self.lock()?;
        let exists: Option<String> = connection
            .query_row(
                "SELECT id FROM documents WHERE id = ?1",
                [document_id],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Err(MemoryError::Invalid(format!(
                "document inconnu : {document_id}"
            )));
        }
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM document_tags WHERE document_id = ?1",
            [document_id],
        )?;
        let now = now_ms();
        for tag in &normalized {
            transaction.execute(
                "INSERT INTO document_tags (document_id, tag, created_at) VALUES (?1, ?2, ?3)",
                params![document_id, tag, now],
            )?;
        }
        transaction.commit()?;
        Ok(normalized)
    }

    /// Met à jour le nom affiché et l'URL source d'un document capturé.
    pub fn set_document_source_metadata(
        &self,
        document_id: &str,
        name: &str,
        source_url: Option<&str>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let changed = connection.execute(
            "UPDATE documents SET name = ?2, source_url = ?3, updated_at = ?4 WHERE id = ?1",
            params![document_id, name.trim(), source_url, now_ms()],
        )?;
        if changed == 0 {
            return Err(MemoryError::Invalid(format!(
                "document inconnu : {document_id}"
            )));
        }
        Ok(())
    }

    /// Statistiques du cache d'embeddings (nombre d'entrées, octets utiles).
    pub fn embedding_cache_stats(&self) -> Result<(u64, u64), MemoryError> {
        let connection = self.lock()?;
        let (count, bytes): (i64, i64) = connection.query_row(
            "SELECT COUNT(*), COALESCE(SUM(LENGTH(vector) + LENGTH(content_hash) + LENGTH(provider) + LENGTH(model) + 48), 0) FROM embedding_cache",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok((count.max(0) as u64, bytes.max(0) as u64))
    }

    /// Vide le cache d'embeddings (documents, symboles de code, routage d'outils).
    pub fn clear_embedding_cache(&self) -> Result<u64, MemoryError> {
        let connection = self.lock()?;
        let removed = connection.execute("DELETE FROM embedding_cache", [])?;
        Ok(removed as u64)
    }

    /// Chemins de toutes les pièces jointes enregistrées (pour le nettoyage des orphelins).
    pub fn all_attachment_paths(&self) -> Result<Vec<String>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare("SELECT path FROM attachments")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        let mut paths = Vec::new();
        for row in rows {
            paths.push(row?);
        }
        Ok(paths)
    }

    /// Ajoute des étiquettes à plusieurs documents (union, sans doublon).
    pub fn add_document_tags(
        &self,
        document_ids: &[String],
        tags: &[String],
    ) -> Result<usize, MemoryError> {
        let normalized = normalize_document_tags(tags);
        if normalized.is_empty() || document_ids.is_empty() {
            return Ok(0);
        }
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let now = now_ms();
        let mut affected = 0usize;
        for id in document_ids {
            let exists: Option<String> = transaction
                .query_row("SELECT id FROM documents WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .optional()?;
            if exists.is_none() {
                continue;
            }
            affected += 1;
            for tag in &normalized {
                transaction.execute(
                    "INSERT OR IGNORE INTO document_tags (document_id, tag, created_at)
                     VALUES (?1, ?2, ?3)",
                    params![id, tag, now],
                )?;
            }
        }
        transaction.commit()?;
        Ok(affected)
    }

    /// Retire des étiquettes de plusieurs documents.
    pub fn remove_document_tags(
        &self,
        document_ids: &[String],
        tags: &[String],
    ) -> Result<usize, MemoryError> {
        let normalized = normalize_document_tags(tags);
        if normalized.is_empty() || document_ids.is_empty() {
            return Ok(0);
        }
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let mut affected = 0usize;
        for id in document_ids {
            let mut removed = 0usize;
            for tag in &normalized {
                removed += transaction.execute(
                    "DELETE FROM document_tags WHERE document_id = ?1 AND tag = ?2",
                    params![id, tag],
                )?;
            }
            if removed > 0 {
                affected += 1;
            }
        }
        transaction.commit()?;
        Ok(affected)
    }

    /// Crée ou met à jour la fiche d'un document et efface ses anciens
    /// extraits (la réindexation repart d'un état propre).
    #[allow(clippy::too_many_arguments)]
    pub fn upsert_document(
        &self,
        path: &str,
        name: &str,
        kind: &str,
        size: u64,
        chars: u64,
        pages: Option<u32>,
        title: Option<&str>,
    ) -> Result<Document, MemoryError> {
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let existing: Option<(String, i64)> = transaction
            .query_row(
                "SELECT id, created_at FROM documents WHERE path = ?1",
                [path],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let (id, created_at) = match existing {
            Some((id, created_at)) => (id, created_at),
            None => (uuid::Uuid::new_v4().to_string(), now),
        };
        transaction.execute(
            "INSERT INTO documents
                (id, name, path, kind, size, chars, pages, title, status, error,
                 chunk_count, embed_model, created_at, updated_at, indexed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'indexing', NULL, 0, NULL, ?9, ?10, NULL)
             ON CONFLICT(path) DO UPDATE SET
                name = excluded.name,
                kind = excluded.kind,
                size = excluded.size,
                chars = excluded.chars,
                pages = excluded.pages,
                title = excluded.title,
                status = 'indexing',
                error = NULL,
                chunk_count = 0,
                embed_model = NULL,
                updated_at = excluded.updated_at,
                indexed_at = NULL",
            params![
                id,
                name,
                path,
                kind,
                size as i64,
                chars as i64,
                pages.map(|value| value as i64),
                title,
                created_at,
                now
            ],
        )?;
        transaction.execute("DELETE FROM document_chunks WHERE document_id = ?1", [&id])?;
        transaction.commit()?;
        Ok(Document {
            id,
            name: name.to_string(),
            path: path.to_string(),
            kind: kind.to_string(),
            size,
            chars,
            pages,
            title: title.map(str::to_string),
            status: "indexing".to_string(),
            error: None,
            chunk_count: 0,
            embed_model: None,
            created_at,
            updated_at: now,
            indexed_at: None,
            source_url: None,
            tags: Vec::new(),
        })
    }

    /// Remplace tous les extraits d'un document et le marque prêt.
    pub fn replace_document_chunks(
        &self,
        document_id: &str,
        drafts: &[DocumentChunkDraft],
        embed_model: Option<&str>,
    ) -> Result<(), MemoryError> {
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM document_chunks WHERE document_id = ?1",
            [document_id],
        )?;
        for (seq, draft) in drafts.iter().enumerate() {
            let blob = draft.embedding.as_deref().map(vector_to_blob);
            transaction.execute(
                "INSERT INTO document_chunks
                    (id, document_id, seq, content, section, page, chars,
                     content_hash, embedding, embed_model, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    document_id,
                    seq as i64,
                    draft.content,
                    draft.section,
                    draft.page.map(|value| value as i64),
                    draft.chars as i64,
                    draft.content_hash,
                    blob,
                    draft.embed_model,
                    now
                ],
            )?;
        }
        transaction.execute(
            "UPDATE documents SET status = 'ready', error = NULL, chunk_count = ?2,
                    embed_model = ?3, indexed_at = ?4, updated_at = ?4
             WHERE id = ?1",
            params![document_id, drafts.len() as i64, embed_model, now],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn fail_document(&self, document_id: &str, message: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let now = now_ms();
        connection.execute(
            "UPDATE documents SET status = 'failed', error = ?2, updated_at = ?3,
                    indexed_at = NULL WHERE id = ?1",
            params![document_id, message, now],
        )?;
        Ok(())
    }

    pub fn delete_document(&self, document_id: &str) -> Result<(), MemoryError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM document_chunks WHERE document_id = ?1",
            [document_id],
        )?;
        transaction.execute(
            "DELETE FROM document_tags WHERE document_id = ?1",
            [document_id],
        )?;
        transaction.execute("DELETE FROM documents WHERE id = ?1", [document_id])?;
        transaction.commit()?;
        Ok(())
    }

    /// Contenu d'un extrait précis d'un document (citation RAG).
    pub fn document_chunk_content(
        &self,
        document_id: &str,
        seq: u32,
    ) -> Result<Option<String>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT content FROM document_chunks WHERE document_id = ?1 AND seq = ?2",
                params![document_id, seq as i64],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Recherche plein texte (BM25) dans les extraits, tous documents confondus.
    pub fn search_document_chunks_fts(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<DocumentChunkRow>, MemoryError> {
        self.search_document_chunks_fts_filtered(query, limit, None)
    }

    /// Recherche plein texte (BM25), éventuellement limitée à un document.
    pub fn search_document_chunks_fts_filtered(
        &self,
        query: &str,
        limit: u32,
        document_id: Option<&str>,
    ) -> Result<Vec<DocumentChunkRow>, MemoryError> {
        self.search_document_chunks_fts_scoped(query, limit, document_id, None)
    }

    /// Recherche plein texte (BM25), filtrée par document et/ou type (`kind`).
    pub fn search_document_chunks_fts_scoped(
        &self,
        query: &str,
        limit: u32,
        document_id: Option<&str>,
        kind: Option<&str>,
    ) -> Result<Vec<DocumentChunkRow>, MemoryError> {
        self.search_document_chunks_fts_collection(query, limit, document_id, kind, None)
    }

    /// Recherche plein texte (BM25), filtrée par document, type et/ou collection.
    pub fn search_document_chunks_fts_collection(
        &self,
        query: &str,
        limit: u32,
        document_id: Option<&str>,
        kind: Option<&str>,
        tag: Option<&str>,
    ) -> Result<Vec<DocumentChunkRow>, MemoryError> {
        let Some(fts) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT c.id, d.id, d.name, d.path, c.seq, c.content, c.section, c.page,
                    bm25(document_chunks_fts)
             FROM document_chunks_fts f
             JOIN document_chunks c ON c.rowid = f.rowid
             JOIN documents d ON d.id = c.document_id
             WHERE document_chunks_fts MATCH ?1
               AND (?3 IS NULL OR c.document_id = ?3)
               AND (?4 IS NULL OR d.kind = ?4)
               AND (?5 IS NULL OR EXISTS (
                    SELECT 1 FROM document_tags dt WHERE dt.document_id = d.id AND dt.tag = ?5
               ))
             ORDER BY bm25(document_chunks_fts) LIMIT ?2",
        )?;
        let rows = statement.query_map(params![fts, limit, document_id, kind, tag], |row| {
            Ok(DocumentChunkRow {
                chunk_id: row.get(0)?,
                document_id: row.get(1)?,
                name: row.get(2)?,
                path: row.get(3)?,
                seq: row.get(4)?,
                content: row.get(5)?,
                section: row.get(6)?,
                page: row.get::<_, Option<i64>>(7)?.map(|value| value as u32),
                bm25: row.get::<_, f64>(8)? as f32,
            })
        })?;
        let mut hits = Vec::new();
        for row in rows {
            hits.push(row?);
        }
        Ok(hits)
    }

    /// Charge les extraits vectorisés (éventuellement filtrés par modèle).
    pub fn document_chunk_vectors(
        &self,
        model: Option<&str>,
    ) -> Result<Vec<DocumentVectorRow>, MemoryError> {
        self.document_chunk_vectors_filtered(model, None)
    }

    /// Charge les extraits vectorisés, éventuellement limités à un document.
    pub fn document_chunk_vectors_filtered(
        &self,
        model: Option<&str>,
        document_id: Option<&str>,
    ) -> Result<Vec<DocumentVectorRow>, MemoryError> {
        self.document_chunk_vectors_scoped(model, document_id, None)
    }

    /// Charge les extraits vectorisés, filtrés par document et/ou type (`kind`).
    pub fn document_chunk_vectors_scoped(
        &self,
        model: Option<&str>,
        document_id: Option<&str>,
        kind: Option<&str>,
    ) -> Result<Vec<DocumentVectorRow>, MemoryError> {
        self.document_chunk_vectors_collection(model, document_id, kind, None)
    }

    /// Charge les extraits vectorisés, filtrés par document, type et/ou collection.
    pub fn document_chunk_vectors_collection(
        &self,
        model: Option<&str>,
        document_id: Option<&str>,
        kind: Option<&str>,
        tag: Option<&str>,
    ) -> Result<Vec<DocumentVectorRow>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT c.id, d.id, d.name, d.path, c.seq, c.content, c.section, c.page,
                    c.embedding, c.embed_model
             FROM document_chunks c
             JOIN documents d ON d.id = c.document_id
             WHERE c.embedding IS NOT NULL
               AND (?1 IS NULL OR c.embed_model = ?1)
               AND (?2 IS NULL OR c.document_id = ?2)
               AND (?3 IS NULL OR d.kind = ?3)
               AND (?4 IS NULL OR EXISTS (
                    SELECT 1 FROM document_tags dt WHERE dt.document_id = d.id AND dt.tag = ?4
               ))
             ORDER BY c.document_id, c.seq",
        )?;
        let rows = statement.query_map(params![model, document_id, kind, tag], |row| {
            let blob: Vec<u8> = row.get(8)?;
            Ok(DocumentVectorRow {
                chunk_id: row.get(0)?,
                document_id: row.get(1)?,
                name: row.get(2)?,
                path: row.get(3)?,
                seq: row.get(4)?,
                content: row.get(5)?,
                section: row.get(6)?,
                page: row.get::<_, Option<i64>>(7)?.map(|value| value as u32),
                embedding: blob_to_vector(&blob),
                embed_model: row.get(9)?,
            })
        })?;
        let mut vectors = Vec::new();
        for row in rows {
            vectors.push(row?);
        }
        Ok(vectors)
    }

    /// Lit un vecteur du cache d'embeddings pour un provider et un modèle donnés.
    pub fn embedding_cache_get_scoped(
        &self,
        content_hash: &str,
        provider: &str,
        model: &str,
    ) -> Result<Option<Vec<f32>>, MemoryError> {
        let connection = self.lock()?;
        let blob: Option<Vec<u8>> = connection
            .query_row(
                "SELECT vector FROM embedding_cache
                 WHERE content_hash = ?1 AND provider = ?2 AND model = ?3",
                params![content_hash, provider, model],
                |row| row.get(0),
            )
            .optional()?;
        Ok(blob.map(|bytes| blob_to_vector(&bytes)))
    }

    /// Écrit un vecteur dans le cache avec provider + dimension (idempotent).
    pub fn embedding_cache_put_scoped(
        &self,
        content_hash: &str,
        provider: &str,
        model: &str,
        vector: &[f32],
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO embedding_cache (content_hash, provider, model, dim, vector, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(content_hash, provider, model) DO UPDATE SET
                dim = excluded.dim, vector = excluded.vector, created_at = excluded.created_at",
            params![
                content_hash,
                provider,
                model,
                vector.len() as i64,
                vector_to_blob(vector),
                now_ms()
            ],
        )?;
        Ok(())
    }

    /// Métadonnées (provider, dimension) d'une entrée du cache pour un modèle.
    pub fn embedding_cache_meta_for_model(
        &self,
        provider: &str,
        model: &str,
    ) -> Result<Option<(String, i64)>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT provider, dim FROM embedding_cache
                 WHERE provider = ?1 AND model = ?2 LIMIT 1",
                params![provider, model],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    /// Lit un vecteur du cache local (compatibilité API historique).
    pub fn embedding_cache_get(
        &self,
        content_hash: &str,
        model: &str,
    ) -> Result<Option<Vec<f32>>, MemoryError> {
        self.embedding_cache_get_scoped(content_hash, "local", model)
    }

    /// Écrit un vecteur dans le cache local (compatibilité API historique).
    pub fn embedding_cache_put(
        &self,
        content_hash: &str,
        model: &str,
        vector: &[f32],
    ) -> Result<(), MemoryError> {
        self.embedding_cache_put_scoped(content_hash, "local", model, vector)
    }

    pub fn document_stats(&self, quota_bytes: u64) -> Result<DocumentStats, MemoryError> {
        let connection = self.lock()?;
        let documents: i64 =
            connection.query_row("SELECT COUNT(*) FROM documents", [], |row| row.get(0))?;
        let chunks: i64 =
            connection.query_row("SELECT COUNT(*) FROM document_chunks", [], |row| row.get(0))?;
        let embedded: i64 = connection.query_row(
            "SELECT COUNT(*) FROM document_chunks WHERE embedding IS NOT NULL",
            [],
            |row| row.get(0),
        )?;
        let corpus_bytes: i64 =
            connection.query_row("SELECT COALESCE(SUM(size), 0) FROM documents", [], |row| {
                row.get(0)
            })?;
        Ok(DocumentStats {
            documents: documents as u64,
            chunks: chunks as u64,
            embedded_chunks: embedded as u64,
            corpus_bytes: corpus_bytes as u64,
            quota_bytes,
            database_bytes: 0,
        })
    }

    // ---- Galerie d'images ----------------------------------------------
}

fn document_tags_for(
    connection: &Connection,
    document_id: &str,
) -> Result<Vec<String>, MemoryError> {
    let mut statement = connection
        .prepare("SELECT tag FROM document_tags WHERE document_id = ?1 ORDER BY tag ASC")?;
    let rows = statement.query_map([document_id], |row| row.get::<_, String>(0))?;
    let mut tags = Vec::new();
    for row in rows {
        tags.push(row?);
    }
    Ok(tags)
}

fn attach_document_tags(
    connection: &Connection,
    documents: &mut [Document],
) -> Result<(), MemoryError> {
    for document in documents {
        document.tags = document_tags_for(connection, &document.id)?;
    }
    Ok(())
}

#[cfg(test)]
mod collection_tests {
    use super::*;

    #[test]
    fn document_tags_crud_and_cleanup() {
        let db = Db::open_in_memory().expect("base");
        let first = db
            .upsert_document("/tmp/a.md", "a.md", "text", 10, 10, None, None)
            .expect("doc")
            .id;
        let second = db
            .upsert_document("/tmp/b.md", "b.md", "text", 10, 10, None, None)
            .expect("doc")
            .id;
        db.add_document_tags(
            &[first.clone(), second.clone()],
            &["Travail".into(), "rust".into()],
        )
        .expect("ajout");
        assert_eq!(
            db.list_document_tags(&first).expect("tags"),
            vec!["rust".to_string(), "travail".to_string()]
        );
        assert_eq!(
            db.list_all_document_tags().expect("all"),
            vec!["rust".to_string(), "travail".to_string()]
        );
        let replaced = db
            .set_document_tags(&first, &["alpha".into()])
            .expect("remplacement");
        assert_eq!(replaced, vec!["alpha".to_string()]);
        db.remove_document_tags(&[second.clone(), first.clone()], &["travail".into()])
            .expect("retrait");
        let listed = db.list_documents().expect("liste");
        let first_doc = listed.iter().find(|doc| doc.id == first).expect("doc");
        assert_eq!(first_doc.tags, vec!["alpha".to_string()]);
        let second_doc = listed.iter().find(|doc| doc.id == second).expect("doc");
        assert_eq!(second_doc.tags, vec!["rust".to_string()]);
        db.delete_document(&first).expect("suppression");
        let connection = db.lock().expect("lock");
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM document_tags WHERE document_id = ?1",
                [&first],
                |row| row.get(0),
            )
            .expect("count");
        assert_eq!(count, 0);
    }

    #[test]
    fn search_filters_by_collection() {
        let db = Db::open_in_memory().expect("base");
        let doc = db
            .upsert_document("/tmp/rust.md", "rust.md", "text", 10, 10, None, None)
            .expect("doc");
        let drafts = vec![DocumentChunkDraft {
            content: "kangourou marsupial rust".into(),
            section: None,
            page: None,
            chars: 23,
            content_hash: "hash".into(),
            embedding: None,
            embed_model: None,
        }];
        db.replace_document_chunks(&doc.id, &drafts, None)
            .expect("chunks");
        db.set_document_tags(&doc.id, &["travail".into()])
            .expect("tag");
        let hits = db
            .search_document_chunks_fts_collection("kangourou", 5, None, None, Some("travail"))
            .expect("recherche");
        assert_eq!(hits.len(), 1);
        assert!(db
            .search_document_chunks_fts_collection("kangourou", 5, None, None, Some("perso"))
            .expect("recherche")
            .is_empty());
        assert_eq!(
            db.search_document_chunks_fts_collection("kangourou", 5, None, None, None)
                .expect("recherche")
                .len(),
            1
        );
    }

    #[test]
    fn normalizes_document_tags() {
        let normalized = normalize_document_tags(&[
            "  Rust ".into(),
            "rust".into(),
            "".into(),
            "un-tag-tres-long-qui-depasse-la-limite-de-trente-deux-caracteres".into(),
        ]);
        assert_eq!(normalized.len(), 2);
        assert_eq!(normalized[0], "rust");
        assert!(normalized[1].chars().count() <= 32);
    }
}
