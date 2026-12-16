//! Requêtes de la palette globale Ctrl+K.
//!
//! Aucun nouvel index n'est créé : la palette réutilise les tables SQLite
//! existantes (`sessions`, `messages_fts` + embeddings locaux, `documents` /
//! `document_chunks_fts`, `bots`, `prompts`, `automations`, `connections`) et
//! le dossier `skills/`.

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::{fts_query, map_message, Db, MemoryError, Message};

/// Document candidat de la palette (métadonnées seulement).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteDocument {
    pub id: String,
    pub name: String,
    pub title: Option<String>,
    pub updated_at: i64,
}

impl Db {
    /// Messages récemment ajoutés (état vide de la palette, récent d'abord).
    pub fn palette_recent_messages(&self, limit: u32) -> Result<Vec<Message>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, session_id, role, content, reasoning, model, tokens_in, tokens_out,
                    created_at, seq, provider_id, cost_usd, skills
             FROM messages ORDER BY created_at DESC, rowid DESC LIMIT ?1",
        )?;
        let rows = statement.query_map(params![limit], map_message)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Recherche des documents : FTS5 sur les extraits si une requête est
    /// fournie, sinon les documents récemment mis à jour.
    pub fn palette_documents(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<PaletteDocument>, MemoryError> {
        let connection = self.lock()?;
        let trimmed = query.trim();
        if trimmed.is_empty() {
            let mut statement = connection.prepare(
                "SELECT id, name, title, updated_at FROM documents
                 ORDER BY updated_at DESC, created_at DESC LIMIT ?1",
            )?;
            let rows = statement.query_map(params![limit], |row| {
                Ok(PaletteDocument {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    title: row.get(2)?,
                    updated_at: row.get(3)?,
                })
            })?;
            return rows.collect::<Result<Vec<_>, _>>().map_err(Into::into);
        }
        let Some(fts) = fts_query(trimmed) else {
            return Ok(Vec::new());
        };
        let mut statement = connection.prepare(
            "SELECT DISTINCT d.id, d.name, d.title, d.updated_at
             FROM document_chunks_fts f
             JOIN document_chunks c ON c.rowid = f.rowid
             JOIN documents d ON d.id = c.document_id
             WHERE document_chunks_fts MATCH ?1
             ORDER BY bm25(document_chunks_fts)
             LIMIT ?2",
        )?;
        let rows = statement.query_map(params![fts, limit], |row| {
            Ok(PaletteDocument {
                id: row.get(0)?,
                name: row.get(1)?,
                title: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }
}
