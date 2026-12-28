//! Index syntaxique du code (symboles, imports, appels) et leçons de missions.

use super::*;

/// Symbole extrait par l'indexeur AST/Tree-sitter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeSymbolRecord {
    pub file_path: String,
    pub language: String,
    /// `function`, `method`, `struct`, `class`, `enum`, `trait`, `interface`,
    /// `module`, `type`, `constant`, `macro`…
    pub kind: String,
    pub name: String,
    pub qualified_name: String,
    pub line: u32,
    pub end_line: u32,
    pub signature: String,
    /// Commentaire/docstring associé au symbole (utilisé pour l'embedding).
    #[serde(default)]
    pub doc: String,
}

/// Import extrait d'un fichier de code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeImportRecord {
    pub file_path: String,
    pub language: String,
    pub module: String,
    pub alias: String,
    pub line: u32,
}

/// Appel de fonction/méthode extrait d'un fichier de code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeCallRecord {
    pub file_path: String,
    pub language: String,
    pub caller: String,
    pub callee: String,
    pub line: u32,
}

/// Occurrence d'un identifiant extraite par Tree-sitter (usage ou définition).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeReferenceRecord {
    pub file_path: String,
    pub language: String,
    pub name: String,
    /// Symbole englobant (qualifié) ou vide au niveau du fichier.
    pub container: String,
    pub line: u32,
}

/// Fichier déjà indexé pour un dépôt (permet l'indexation incrémentale).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeFileRecord {
    pub path: String,
    pub language: String,
    pub mtime: i64,
    pub size: i64,
    pub symbol_count: u32,
}

/// Leçon courte apprise d'un échec de mission puis d'une correction réussie.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionLesson {
    pub id: i64,
    pub repo: String,
    pub signature: String,
    pub lesson: String,
    pub source_mission: Option<String>,
    pub created_at: i64,
}

fn symbol_embedding_haystack(symbol: &CodeSymbolRecord) -> String {
    format!(
        "{} {} {} {} {}",
        symbol.qualified_name, symbol.name, symbol.kind, symbol.signature, symbol.doc
    )
}

fn symbol_embedding_blob(symbol: &CodeSymbolRecord) -> Vec<u8> {
    vector_to_blob(&local_embedding(&symbol_embedding_haystack(symbol)))
}

impl Db {
    /// Remplace atomiquement l'index d'un fichier de code.
    #[allow(clippy::too_many_arguments)]
    pub fn replace_code_file(
        &self,
        root: &str,
        path: &str,
        language: &str,
        mtime: i64,
        size: i64,
        symbols: &[CodeSymbolRecord],
        imports: &[CodeImportRecord],
        calls: &[CodeCallRecord],
        references: &[CodeReferenceRecord],
    ) -> Result<(), MemoryError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM code_files WHERE root = ?1 AND path = ?2",
            params![root, path],
        )?;
        transaction.execute(
            "INSERT INTO code_files (root, path, language, mtime, size, symbol_count, indexed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                root,
                path,
                language,
                mtime,
                size,
                symbols.len() as i64,
                now_ms()
            ],
        )?;
        let file_id = transaction.last_insert_rowid();
        for symbol in symbols {
            transaction.execute(
                "INSERT INTO code_symbols
                    (file_id, root, file_path, language, kind, name, qualified_name, line, end_line, signature, doc, embedding)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    file_id,
                    root,
                    path,
                    language,
                    symbol.kind,
                    symbol.name,
                    symbol.qualified_name,
                    symbol.line,
                    symbol.end_line,
                    symbol.signature,
                    symbol.doc,
                    symbol_embedding_blob(symbol)
                ],
            )?;
        }
        for import in imports {
            transaction.execute(
                "INSERT INTO code_imports
                    (file_id, root, file_path, language, module, alias, line)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    file_id,
                    root,
                    path,
                    language,
                    import.module,
                    import.alias,
                    import.line
                ],
            )?;
        }
        for call in calls {
            transaction.execute(
                "INSERT INTO code_calls
                    (file_id, root, file_path, language, caller, callee, line)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    file_id,
                    root,
                    path,
                    language,
                    call.caller,
                    call.callee,
                    call.line
                ],
            )?;
        }
        for reference in references {
            transaction.execute(
                "INSERT INTO code_references
                    (file_id, root, file_path, language, name, container, line)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    file_id,
                    root,
                    path,
                    language,
                    reference.name,
                    reference.container,
                    reference.line
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Nombre de références indexées pour une racine.
    pub fn code_reference_count(&self, root: &str) -> Result<i64, MemoryError> {
        let connection = self.lock()?;
        Ok(connection.query_row(
            "SELECT COUNT(*) FROM code_references WHERE root = ?1",
            [root],
            |row| row.get(0),
        )?)
    }

    /// Version de format d'index enregistrée pour une racine (0 si absente).
    pub fn code_index_version(&self, root: &str) -> Result<i64, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT index_version FROM code_index_meta WHERE root = ?1",
                [root],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0))
    }

    /// Enregistre la version de format d'index d'une racine après un indexage
    /// complet.
    pub fn mark_code_index_version(&self, root: &str, version: i64) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO code_index_meta (root, index_version, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(root) DO UPDATE SET
                index_version = excluded.index_version,
                updated_at = excluded.updated_at",
            params![root, version, now_ms()],
        )?;
        Ok(())
    }

    /// Occurrences d'un identifiant dans l'index (usages et définitions).
    pub fn code_references_for_symbol(
        &self,
        root: Option<&str>,
        symbol: &str,
        limit: u32,
    ) -> Result<Vec<CodeReferenceRecord>, MemoryError> {
        let needle = symbol.trim().to_lowercase();
        if needle.is_empty() {
            return Ok(Vec::new());
        }
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT file_path, language, name, container, line
             FROM code_references
             WHERE (?1 IS NULL OR root = ?1) AND lower(name) = ?2
             ORDER BY file_path, line, container
             LIMIT ?3",
        )?;
        let rows =
            statement.query_map(params![root, needle, limit.clamp(1, 500) as i64], |row| {
                Ok(CodeReferenceRecord {
                    file_path: row.get(0)?,
                    language: row.get(1)?,
                    name: row.get(2)?,
                    container: row.get(3)?,
                    line: row.get(4)?,
                })
            })?;
        let mut references = Vec::new();
        for row in rows {
            references.push(row?);
        }
        Ok(references)
    }

    pub fn code_files_for_root(&self, root: &str) -> Result<Vec<CodeFileRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT path, language, mtime, size, symbol_count
             FROM code_files WHERE root = ?1 ORDER BY path",
        )?;
        let rows = statement.query_map([root], |row| {
            Ok(CodeFileRecord {
                path: row.get(0)?,
                language: row.get(1)?,
                mtime: row.get(2)?,
                size: row.get(3)?,
                symbol_count: row.get(4)?,
            })
        })?;
        let mut files = Vec::new();
        for row in rows {
            files.push(row?);
        }
        Ok(files)
    }

    pub fn code_delete_file(&self, root: &str, path: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "DELETE FROM code_files WHERE root = ?1 AND path = ?2",
            params![root, path],
        )?;
        Ok(())
    }

    /// Recherche de symboles par nom, nom qualifié ou signature.
    pub fn code_search_symbols(
        &self,
        root: Option<&str>,
        query: &str,
        kind: Option<&str>,
        limit: u32,
    ) -> Result<Vec<CodeSymbolRecord>, MemoryError> {
        let connection = self.lock()?;
        let needle = query.trim().to_lowercase();
        let like = format!("%{needle}%");
        let mut statement = connection.prepare(
            "SELECT file_path, language, kind, name, qualified_name, line, end_line, signature, doc
             FROM code_symbols
             WHERE (?1 IS NULL OR root = ?1)
               AND (?2 = '' OR lower(name) LIKE ?3 OR lower(qualified_name) LIKE ?3
                    OR lower(signature) LIKE ?3 OR lower(doc) LIKE ?3)
               AND (?4 IS NULL OR lower(kind) = lower(?4))
             ORDER BY CASE WHEN lower(name) = ?2 THEN 0
                           WHEN lower(qualified_name) = ?2 THEN 1
                           WHEN lower(name) LIKE ?2 || '%' THEN 2
                           ELSE 3 END,
                      length(name), name, file_path, line
             LIMIT ?5",
        )?;
        let rows = statement.query_map(
            params![root, needle, like, kind, limit.clamp(1, 100) as i64],
            |row| {
                Ok(CodeSymbolRecord {
                    file_path: row.get(0)?,
                    language: row.get(1)?,
                    kind: row.get(2)?,
                    name: row.get(3)?,
                    qualified_name: row.get(4)?,
                    line: row.get(5)?,
                    end_line: row.get(6)?,
                    signature: row.get(7)?,
                    doc: row.get(8)?,
                })
            },
        )?;
        let mut symbols = Vec::new();
        for row in rows {
            symbols.push(row?);
        }
        Ok(symbols)
    }

    /// Racine indexée contenant un symbole (recherche sans racine).
    pub fn code_root_for_symbol(&self, symbol: &str) -> Result<Option<String>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT root FROM code_symbols
                 WHERE lower(name) = lower(?1) OR lower(qualified_name) = lower(?1)
                 ORDER BY CASE WHEN lower(qualified_name) = lower(?1) THEN 0 ELSE 1 END,
                          file_path, line LIMIT 1",
                [symbol.trim()],
                |row| row.get(0),
            )
            .optional()?)
    }

    fn escape_like(value: &str) -> String {
        value
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    }

    /// Fichiers indexés dont le chemin correspond à `query` (chemin exact,
    /// suffixe ou fragment), avec leur racine et leur langage.
    pub fn code_files_matching(
        &self,
        root: Option<&str>,
        query: &str,
        limit: u32,
    ) -> Result<Vec<(String, String, String)>, MemoryError> {
        let needle = query.trim();
        if needle.is_empty() {
            return Ok(Vec::new());
        }
        let escaped = Self::escape_like(needle);
        let exact = escaped.clone();
        let suffix = format!("%/{escaped}");
        let contains = format!("%{escaped}%");
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT root, path, language FROM code_files
             WHERE (?1 IS NULL OR root = ?1)
               AND (path = ?2 OR path LIKE ?3 ESCAPE '\\' OR path LIKE ?4 ESCAPE '\\')
             ORDER BY CASE
                 WHEN path = ?2 THEN 0
                 WHEN path LIKE ?3 ESCAPE '\\' THEN 1
                 ELSE 2
             END, length(path), path
             LIMIT ?5",
        )?;
        let rows = statement.query_map(
            params![root, exact, suffix, contains, limit.clamp(1, 50) as i64],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )?;
        let mut files = Vec::new();
        for row in rows {
            files.push(row?);
        }
        Ok(files)
    }

    /// Symboles d'un fichier indexé (plan de fichier).
    pub fn code_file_symbols(
        &self,
        root: Option<&str>,
        file_path: &str,
        limit: u32,
    ) -> Result<Vec<CodeSymbolRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT file_path, language, kind, name, qualified_name, line, end_line, signature, doc
             FROM code_symbols
             WHERE (?1 IS NULL OR root = ?1) AND file_path = ?2
             ORDER BY line, end_line
             LIMIT ?3",
        )?;
        let rows = statement.query_map(
            params![root, file_path, limit.clamp(1, 500) as i64],
            |row| {
                Ok(CodeSymbolRecord {
                    file_path: row.get(0)?,
                    language: row.get(1)?,
                    kind: row.get(2)?,
                    name: row.get(3)?,
                    qualified_name: row.get(4)?,
                    line: row.get(5)?,
                    end_line: row.get(6)?,
                    signature: row.get(7)?,
                    doc: row.get(8)?,
                })
            },
        )?;
        let mut symbols = Vec::new();
        for row in rows {
            symbols.push(row?);
        }
        Ok(symbols)
    }

    /// Imports d'un fichier indexé.
    pub fn code_file_imports(
        &self,
        root: Option<&str>,
        file_path: &str,
        limit: u32,
    ) -> Result<Vec<CodeImportRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT file_path, language, module, alias, line
             FROM code_imports
             WHERE (?1 IS NULL OR root = ?1) AND file_path = ?2
             ORDER BY line
             LIMIT ?3",
        )?;
        let rows = statement.query_map(
            params![root, file_path, limit.clamp(1, 500) as i64],
            |row| {
                Ok(CodeImportRecord {
                    file_path: row.get(0)?,
                    language: row.get(1)?,
                    module: row.get(2)?,
                    alias: row.get(3)?,
                    line: row.get(4)?,
                })
            },
        )?;
        let mut imports = Vec::new();
        for row in rows {
            imports.push(row?);
        }
        Ok(imports)
    }

    /// Appels extraits d'un fichier indexé.
    pub fn code_file_calls(
        &self,
        root: Option<&str>,
        file_path: &str,
        limit: u32,
    ) -> Result<Vec<CodeCallRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT file_path, language, caller, callee, line
             FROM code_calls
             WHERE (?1 IS NULL OR root = ?1) AND file_path = ?2
             ORDER BY line
             LIMIT ?3",
        )?;
        let rows = statement.query_map(
            params![root, file_path, limit.clamp(1, 500) as i64],
            |row| {
                Ok(CodeCallRecord {
                    file_path: row.get(0)?,
                    language: row.get(1)?,
                    caller: row.get(2)?,
                    callee: row.get(3)?,
                    line: row.get(4)?,
                })
            },
        )?;
        let mut calls = Vec::new();
        for row in rows {
            calls.push(row?);
        }
        Ok(calls)
    }

    /// Appelants (`direction = "callers"`) ou appelés (`"callees"`) d'un symbole.
    pub fn code_search_calls(
        &self,
        root: Option<&str>,
        symbol: &str,
        direction: &str,
        limit: u32,
    ) -> Result<Vec<CodeCallRecord>, MemoryError> {
        let connection = self.lock()?;
        let needle = symbol.trim().to_lowercase();
        let like = format!("%{needle}%");
        let (column, target) = match direction {
            "callees" => ("lower(caller)", needle.clone()),
            _ => ("lower(callee)", needle.clone()),
        };
        let sql = format!(
            "SELECT file_path, language, caller, callee, line
             FROM code_calls
             WHERE (?1 IS NULL OR root = ?1)
               AND ({column} = ?2 OR {column} LIKE ?3)
             ORDER BY file_path, line
             LIMIT ?4"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(
            params![root, target, like, limit.clamp(1, 100) as i64],
            |row| {
                Ok(CodeCallRecord {
                    file_path: row.get(0)?,
                    language: row.get(1)?,
                    caller: row.get(2)?,
                    callee: row.get(3)?,
                    line: row.get(4)?,
                })
            },
        )?;
        let mut calls = Vec::new();
        for row in rows {
            calls.push(row?);
        }
        Ok(calls)
    }

    /// Appelants exacts d'un symbole (comparaison insensible à la casse), pour
    /// l'analyse d'impact transitive.
    pub fn code_callers_exact(
        &self,
        root: Option<&str>,
        callee: &str,
        limit: u32,
    ) -> Result<Vec<CodeCallRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT file_path, language, caller, callee, line
             FROM code_calls
             WHERE (?1 IS NULL OR root = ?1)
               AND lower(callee) = lower(?2)
             ORDER BY file_path, line
             LIMIT ?3",
        )?;
        let rows = statement.query_map(
            params![root, callee.trim(), limit.clamp(1, 200) as i64],
            |row| {
                Ok(CodeCallRecord {
                    file_path: row.get(0)?,
                    language: row.get(1)?,
                    caller: row.get(2)?,
                    callee: row.get(3)?,
                    line: row.get(4)?,
                })
            },
        )?;
        let mut calls = Vec::new();
        for row in rows {
            calls.push(row?);
        }
        Ok(calls)
    }

    pub fn code_search_imports(
        &self,
        root: Option<&str>,
        query: &str,
        limit: u32,
    ) -> Result<Vec<CodeImportRecord>, MemoryError> {
        let connection = self.lock()?;
        let like = format!("%{}%", query.trim().to_lowercase());
        let mut statement = connection.prepare(
            "SELECT file_path, language, module, alias, line
             FROM code_imports
             WHERE (?1 IS NULL OR root = ?1)
               AND (lower(module) LIKE ?2 OR lower(alias) LIKE ?2)
             ORDER BY file_path, line
             LIMIT ?3",
        )?;
        let rows = statement.query_map(params![root, like, limit.clamp(1, 100) as i64], |row| {
            Ok(CodeImportRecord {
                file_path: row.get(0)?,
                language: row.get(1)?,
                module: row.get(2)?,
                alias: row.get(3)?,
                line: row.get(4)?,
            })
        })?;
        let mut imports = Vec::new();
        for row in rows {
            imports.push(row?);
        }
        Ok(imports)
    }

    /// Tous les symboles d'une racine (limités) pour un classement sémantique
    /// local côté application.
    pub fn code_symbols_for_root(
        &self,
        root: Option<&str>,
        limit: u32,
    ) -> Result<Vec<CodeSymbolRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT file_path, language, name, qualified_name, kind, signature, line, end_line, doc
             FROM code_symbols
             WHERE (?1 IS NULL OR root = ?1)
             ORDER BY file_path, line
             LIMIT ?2",
        )?;
        let rows = statement.query_map(params![root, limit.clamp(1, 5000) as i64], |row| {
            Ok(CodeSymbolRecord {
                file_path: row.get(0)?,
                language: row.get(1)?,
                name: row.get(2)?,
                qualified_name: row.get(3)?,
                kind: row.get(4)?,
                signature: row.get(5)?,
                line: row.get(6)?,
                end_line: row.get(7)?,
                doc: row.get(8)?,
            })
        })?;
        let mut symbols = Vec::new();
        for row in rows {
            symbols.push(row?);
        }
        Ok(symbols)
    }

    /// Recherche sémantique locale sur les embeddings persistés des symboles
    /// (repli sur un calcul à la volée si une ligne ancienne n'a pas d'embedding).
    pub fn code_semantic_symbols(
        &self,
        root: Option<&str>,
        query: &str,
        limit: u32,
    ) -> Result<Vec<(f32, CodeSymbolRecord)>, MemoryError> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let query_vector = local_embedding(query);
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT file_path, language, kind, name, qualified_name, line, end_line, signature, doc, embedding
             FROM code_symbols
             WHERE (?1 IS NULL OR root = ?1)",
        )?;
        let rows = statement.query_map([root], |row| {
            let symbol = CodeSymbolRecord {
                file_path: row.get(0)?,
                language: row.get(1)?,
                kind: row.get(2)?,
                name: row.get(3)?,
                qualified_name: row.get(4)?,
                line: row.get(5)?,
                end_line: row.get(6)?,
                signature: row.get(7)?,
                doc: row.get(8)?,
            };
            let blob: Option<Vec<u8>> = row.get(9)?;
            Ok((symbol, blob))
        })?;
        let mut scored: Vec<(f32, CodeSymbolRecord)> = Vec::new();
        for row in rows {
            let (symbol, blob) = row?;
            let vector = match blob {
                Some(bytes) if bytes.len() == LOCAL_EMBEDDING_DIM * 4 => blob_to_vector(&bytes),
                _ => local_embedding(&symbol_embedding_haystack(&symbol)),
            };
            let score = cosine_similarity(&query_vector, &vector);
            if score > 0.0 {
                scored.push((score, symbol));
            }
        }
        scored.sort_by(|left, right| {
            right
                .0
                .partial_cmp(&left.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| left.1.qualified_name.cmp(&right.1.qualified_name))
        });
        scored.truncate(limit.clamp(1, 100) as usize);
        Ok(scored)
    }

    /// Compteurs globaux de l'index de code (fichiers, symboles, imports, appels).
    pub fn code_index_stats(&self) -> Result<(i64, i64, i64, i64), MemoryError> {
        let connection = self.lock()?;
        let count = |table: &str| -> Result<i64, MemoryError> {
            Ok(
                connection.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })?,
            )
        };
        Ok((
            count("code_files")?,
            count("code_symbols")?,
            count("code_imports")?,
            count("code_calls")?,
        ))
    }

    /// Estimation de l'espace occupé par les tables d'index de code.
    pub fn code_index_storage_estimate(&self) -> Result<(i64, i64), MemoryError> {
        let connection = self.lock()?;
        let symbols: i64 =
            connection.query_row("SELECT COUNT(*) FROM code_symbols", [], |row| row.get(0))?;
        let bytes: i64 = connection.query_row(
            "SELECT
                (SELECT COALESCE(SUM(LENGTH(path) + LENGTH(language) + 64), 0) FROM code_files) +
                (SELECT COALESCE(SUM(LENGTH(name) + LENGTH(qualified_name) + LENGTH(signature) + COALESCE(LENGTH(doc), 0) + 96), 0) FROM code_symbols) +
                (SELECT COALESCE(SUM(LENGTH(module) + LENGTH(alias) + LENGTH(file_path) + 64), 0) FROM code_imports) +
                (SELECT COALESCE(SUM(LENGTH(caller) + LENGTH(callee) + LENGTH(file_path) + 64), 0) FROM code_calls)",
            [],
            |row| row.get(0),
        )?;
        Ok((symbols, bytes.max(0)))
    }

    /// Supprime tout l'index de code (fichiers, symboles, imports, appels, références, marqueurs).
    pub fn clear_code_index(&self) -> Result<u64, MemoryError> {
        let mut connection = self.lock()?;
        let files: i64 =
            connection.query_row("SELECT COUNT(*) FROM code_files", [], |row| row.get(0))?;
        let transaction = connection.transaction()?;
        for table in [
            "code_references",
            "code_calls",
            "code_imports",
            "code_symbols",
            "code_files",
            "code_index_meta",
        ] {
            transaction.execute(&format!("DELETE FROM {table}"), [])?;
        }
        transaction.commit()?;
        Ok(files.max(0) as u64)
    }

    /// Enregistre (ou remplace) une leçon courte pour un dépôt et une signature
    /// d'échec donnés.
    pub fn save_mission_lesson(
        &self,
        repo: &str,
        signature: &str,
        lesson: &str,
        source_mission: Option<&str>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO mission_lessons (repo, signature, lesson, source_mission, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(repo, signature) DO UPDATE SET
                lesson = excluded.lesson,
                source_mission = excluded.source_mission,
                created_at = excluded.created_at",
            params![repo, signature, lesson, source_mission, now_ms()],
        )?;
        Ok(())
    }

    /// Modifie le texte d'une leçon existante (retourne faux si absente).
    pub fn update_mission_lesson(&self, id: i64, lesson: &str) -> Result<bool, MemoryError> {
        let connection = self.lock()?;
        let changed = connection.execute(
            "UPDATE mission_lessons SET lesson = ?1 WHERE id = ?2",
            params![lesson, id],
        )?;
        Ok(changed > 0)
    }

    /// Supprime une leçon par identifiant (retourne faux si absente).
    pub fn delete_mission_lesson(&self, id: i64) -> Result<bool, MemoryError> {
        let connection = self.lock()?;
        let changed =
            connection.execute("DELETE FROM mission_lessons WHERE id = ?1", params![id])?;
        Ok(changed > 0)
    }

    /// Leçons les plus récentes pour un dépôt (ou globales si `repo` vide).
    pub fn mission_lessons_for_repo(
        &self,
        repo: &str,
        limit: u32,
    ) -> Result<Vec<MissionLesson>, MemoryError> {
        let connection = self.lock()?;
        let repo = repo.trim();
        let mut statement = connection.prepare(
            "SELECT id, repo, signature, lesson, source_mission, created_at
             FROM mission_lessons
             WHERE (?1 = '' OR repo = ?1 OR repo = '')
             ORDER BY created_at DESC
             LIMIT ?2",
        )?;
        let rows = statement.query_map(params![repo, limit.clamp(1, 50) as i64], |row| {
            Ok(MissionLesson {
                id: row.get(0)?,
                repo: row.get(1)?,
                signature: row.get(2)?,
                lesson: row.get(3)?,
                source_mission: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        let mut lessons = Vec::new();
        for row in rows {
            lessons.push(row?);
        }
        Ok(lessons)
    }
}
