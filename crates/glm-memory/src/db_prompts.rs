//! Bibliothèque de prompts.

use super::*;

impl Db {
    pub fn list_prompts(&self) -> Result<Vec<Prompt>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, title, content, tags, category, favorite, created_at, updated_at
             FROM prompts ORDER BY favorite DESC, updated_at DESC, title COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], map_prompt)?;
        let mut prompts = Vec::new();
        for row in rows {
            prompts.push(row?);
        }
        Ok(prompts)
    }

    pub fn get_prompt(&self, id: &str) -> Result<Option<Prompt>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, title, content, tags, category, favorite, created_at, updated_at
                 FROM prompts WHERE id = ?1",
                [id],
                map_prompt,
            )
            .optional()?)
    }

    pub fn save_prompt(&self, input: &PromptInput) -> Result<Prompt, MemoryError> {
        let title = input.title.trim();
        let content = input.content.trim();
        if title.is_empty() || content.is_empty() {
            return Err(MemoryError::Invalid(
                "Le titre et le contenu du prompt sont obligatoires.".into(),
            ));
        }
        if content.chars().count() > PROMPT_CONTENT_MAX_CHARS {
            return Err(MemoryError::Invalid(format!(
                "Prompt limité à {PROMPT_CONTENT_MAX_CHARS} caractères."
            )));
        }
        let mut tags: Vec<String> = input
            .tags
            .iter()
            .map(|tag| tag.trim().to_string())
            .filter(|tag| !tag.is_empty())
            .collect();
        tags.sort();
        tags.dedup();
        let tags_json = serde_json::to_string(&tags)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;
        let now = now_ms();
        let connection = self.lock()?;
        let existing = match input.id.as_deref() {
            Some(id) => connection
                .query_row(
                    "SELECT created_at FROM prompts WHERE id = ?1",
                    [id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?,
            None => None,
        };
        let id = input
            .id
            .clone()
            .unwrap_or_else(|| format!("prompt-{}", uuid::Uuid::new_v4()));
        let created_at = existing.unwrap_or(now);
        connection.execute(
            "INSERT INTO prompts
                (id, title, content, tags, category, favorite, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                content = excluded.content,
                tags = excluded.tags,
                category = excluded.category,
                favorite = excluded.favorite,
                updated_at = excluded.updated_at",
            params![
                id,
                title,
                content,
                tags_json,
                input.category.trim(),
                input.favorite as i64,
                created_at,
                now
            ],
        )?;
        drop(connection);
        self.get_prompt(&id)?
            .ok_or_else(|| MemoryError::Invalid("prompt introuvable".into()))
    }

    pub fn delete_prompt(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM prompts WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn duplicate_prompt(&self, id: &str) -> Result<Prompt, MemoryError> {
        let source = self
            .get_prompt(id)?
            .ok_or_else(|| MemoryError::Invalid("Prompt introuvable.".into()))?;
        let input = PromptInput {
            id: None,
            title: format!("{} (copie)", source.title),
            content: source.content,
            tags: source.tags,
            category: source.category,
            favorite: false,
        };
        self.save_prompt(&input)
    }

    /// Importe des prompts validés ; les identifiants fournis sont ignorés pour
    /// éviter d'écraser un prompt existant.
    pub fn import_prompts(&self, inputs: &[PromptInput]) -> Result<Vec<Prompt>, MemoryError> {
        let mut imported = Vec::new();
        for input in inputs.iter().take(500) {
            let clean = PromptInput {
                id: None,
                title: input.title.clone(),
                content: input.content.clone(),
                tags: input.tags.clone(),
                category: input.category.clone(),
                favorite: input.favorite,
            };
            imported.push(self.save_prompt(&clean)?);
        }
        Ok(imported)
    }

    // ---- Automatisations (M13) -----------------------------------------
}
