//! Profils et modèles de sous-agents.

use super::*;

impl Db {
    pub fn list_subagent_profiles(&self) -> Result<Vec<SubagentProfile>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, description, avatar_seed, provider_id, model,
                    system_prompt, tools, max_iterations, temperature, active,
                    sort_order, created_at, updated_at
             FROM subagent_profiles
             ORDER BY active DESC, sort_order, name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], map_subagent_profile)?;
        let mut profiles = Vec::new();
        for row in rows {
            profiles.push(row?);
        }
        Ok(profiles)
    }

    pub fn get_subagent_profile(&self, id: &str) -> Result<Option<SubagentProfile>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, description, avatar_seed, provider_id, model,
                        system_prompt, tools, max_iterations, temperature, active,
                        sort_order, created_at, updated_at
                 FROM subagent_profiles WHERE id = ?1",
                [id],
                map_subagent_profile,
            )
            .optional()?)
    }

    pub fn save_subagent_profile(
        &self,
        input: &SubagentProfileInput,
    ) -> Result<SubagentProfile, MemoryError> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("Nom de profil vide.".into()));
        }
        if input.system_prompt.chars().count() > SUBAGENT_PROMPT_MAX_CHARS {
            return Err(MemoryError::Invalid(format!(
                "Prompt système limité à {SUBAGENT_PROMPT_MAX_CHARS} caractères."
            )));
        }
        if !(SUBAGENT_ITERATIONS_MIN..=SUBAGENT_ITERATIONS_MAX).contains(&input.max_iterations) {
            return Err(MemoryError::Invalid(format!(
                "Budget d'itérations borné entre {SUBAGENT_ITERATIONS_MIN} et {SUBAGENT_ITERATIONS_MAX}."
            )));
        }
        if let Some(temperature) = input.temperature {
            if !(0.0..=2.0).contains(&temperature) {
                return Err(MemoryError::Invalid(
                    "Température bornée entre 0 et 2.".into(),
                ));
            }
        }
        let mut tools: Vec<String> = input
            .tools
            .iter()
            .map(|tool| tool.trim().to_string())
            .filter(|tool| !tool.is_empty())
            .collect();
        tools.sort();
        tools.dedup();
        let tools_json = serde_json::to_string(&tools)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;

        let now = now_ms();
        let connection = self.lock()?;
        let conflict: Option<String> = connection
            .query_row(
                "SELECT id FROM subagent_profiles WHERE name = ?1 COLLATE NOCASE",
                [name],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(existing) = conflict {
            if input.id.as_deref() != Some(existing.as_str()) {
                return Err(MemoryError::Invalid(format!(
                    "Un profil nommé « {name} » existe déjà."
                )));
            }
        }
        let existing = match input.id.as_deref() {
            Some(id) => connection
                .query_row(
                    "SELECT created_at FROM subagent_profiles WHERE id = ?1",
                    [id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?,
            None => None,
        };
        let id = input
            .id
            .clone()
            .unwrap_or_else(|| format!("profil-{}", uuid::Uuid::new_v4()));
        let created_at = existing.unwrap_or(now);
        connection.execute(
            "INSERT INTO subagent_profiles
                (id, name, description, avatar_seed, provider_id, model,
                 system_prompt, tools, max_iterations, temperature, active,
                 sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                avatar_seed = excluded.avatar_seed,
                provider_id = excluded.provider_id,
                model = excluded.model,
                system_prompt = excluded.system_prompt,
                tools = excluded.tools,
                max_iterations = excluded.max_iterations,
                temperature = excluded.temperature,
                active = excluded.active,
                sort_order = excluded.sort_order,
                updated_at = excluded.updated_at",
            params![
                id,
                name,
                input.description.trim(),
                input.avatar_seed.trim(),
                input.provider_id,
                input.model,
                input.system_prompt,
                tools_json,
                input.max_iterations as i64,
                input.temperature,
                input.active as i64,
                input.sort_order,
                created_at,
                now
            ],
        )?;
        drop(connection);
        self.get_subagent_profile(&id)?
            .ok_or_else(|| MemoryError::Invalid("profil de sous-agent introuvable".into()))
    }

    pub fn delete_subagent_profile(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM subagent_profiles WHERE id = ?1", [id])?;
        connection.execute(
            "UPDATE automations SET profile_id = NULL WHERE profile_id = ?1",
            [id],
        )?;
        Ok(())
    }

    // ---- Templates de sous-agents spécialisés (v2.6.0) -----------------

    /// Installe les 10 rôles prédéfinis manquants sans écraser l'existant.
    pub(crate) fn seed_subagent_templates(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let now = now_ms();
        let mut restored = 0usize;
        for preset in glm_core::SUBAGENT_ROLE_PRESETS {
            let tools_json = serde_json::to_string(&preset.tools)
                .map_err(|error| MemoryError::Invalid(error.to_string()))?;
            restored += connection.execute(
                "INSERT OR IGNORE INTO subagent_templates
                    (id, name, description, system_prompt, tools, max_iterations,
                     default_model, icon, is_preset, sort_order, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9, ?10, ?10)",
                params![
                    preset.id,
                    preset.name,
                    preset.description,
                    preset.system_prompt,
                    tools_json,
                    preset.max_iterations as i64,
                    preset.default_model,
                    preset.icon,
                    preset.sort_order,
                    now
                ],
            )?;
        }
        Ok(restored)
    }

    /// Restaure les rôles prédéfinis supprimés (sans écrasement).
    pub fn restore_builtin_subagent_templates(&self) -> Result<usize, MemoryError> {
        self.seed_subagent_templates()
    }

    pub fn list_subagent_templates(&self) -> Result<Vec<SubagentTemplate>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, description, system_prompt, tools, max_iterations,
                    default_model, icon, is_preset, sort_order, created_at, updated_at
             FROM subagent_templates
             ORDER BY is_preset DESC, sort_order, name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], map_subagent_template)?;
        let mut templates = Vec::new();
        for row in rows {
            templates.push(row?);
        }
        Ok(templates)
    }

    pub fn get_subagent_template(&self, id: &str) -> Result<Option<SubagentTemplate>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, description, system_prompt, tools, max_iterations,
                        default_model, icon, is_preset, sort_order, created_at, updated_at
                 FROM subagent_templates WHERE id = ?1",
                [id],
                map_subagent_template,
            )
            .optional()?)
    }

    pub fn save_subagent_template(
        &self,
        input: &SubagentTemplateInput,
    ) -> Result<SubagentTemplate, MemoryError> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("Nom de rôle vide.".into()));
        }
        if name.chars().count() > 80 {
            return Err(MemoryError::Invalid(
                "Nom de rôle limité à 80 caractères.".into(),
            ));
        }
        if input.description.chars().count() > 400 {
            return Err(MemoryError::Invalid(
                "Description limitée à 400 caractères.".into(),
            ));
        }
        if input.system_prompt.trim().is_empty() {
            return Err(MemoryError::Invalid("Prompt système vide.".into()));
        }
        if input.system_prompt.chars().count() > SUBAGENT_PROMPT_MAX_CHARS {
            return Err(MemoryError::Invalid(format!(
                "Prompt système limité à {SUBAGENT_PROMPT_MAX_CHARS} caractères."
            )));
        }
        if !(SUBAGENT_ITERATIONS_MIN..=SUBAGENT_ITERATIONS_MAX).contains(&input.max_iterations) {
            return Err(MemoryError::Invalid(format!(
                "Budget d'itérations borné entre {SUBAGENT_ITERATIONS_MIN} et {SUBAGENT_ITERATIONS_MAX}."
            )));
        }
        let mut tools: Vec<String> = input
            .tools
            .iter()
            .map(|tool| tool.trim().to_string())
            .filter(|tool| !tool.is_empty() && tool != glm_core::NONE_ALLOWLIST)
            .collect();
        tools.sort();
        tools.dedup();
        let tools_json = serde_json::to_string(&tools)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;
        let default_model = input
            .default_model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let icon = input.icon.trim();
        let icon = if icon.is_empty() { "bot" } else { icon };
        if icon.chars().count() > 32 {
            return Err(MemoryError::Invalid(
                "Icône limitée à 32 caractères.".into(),
            ));
        }

        let now = now_ms();
        let connection = self.lock()?;
        let conflict: Option<String> = connection
            .query_row(
                "SELECT id FROM subagent_templates WHERE name = ?1 COLLATE NOCASE",
                [name],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(existing) = conflict {
            if input.id.as_deref() != Some(existing.as_str()) {
                return Err(MemoryError::Invalid(format!(
                    "Un rôle nommé « {name} » existe déjà."
                )));
            }
        }
        let existing = match input.id.as_deref() {
            Some(id) => connection
                .query_row(
                    "SELECT created_at, is_preset FROM subagent_templates WHERE id = ?1",
                    [id],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)? != 0)),
                )
                .optional()?,
            None => None,
        };
        let (created_at, is_preset) = existing.unwrap_or((now, false));
        let id = input
            .id
            .clone()
            .unwrap_or_else(|| format!("role-{}", uuid::Uuid::new_v4()));
        connection.execute(
            "INSERT INTO subagent_templates
                (id, name, description, system_prompt, tools, max_iterations,
                 default_model, icon, is_preset, sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                system_prompt = excluded.system_prompt,
                tools = excluded.tools,
                max_iterations = excluded.max_iterations,
                default_model = excluded.default_model,
                icon = excluded.icon,
                sort_order = excluded.sort_order,
                updated_at = excluded.updated_at",
            params![
                id,
                name,
                input.description.trim(),
                input.system_prompt.trim(),
                tools_json,
                input.max_iterations as i64,
                default_model,
                icon,
                is_preset as i64,
                input.sort_order,
                created_at,
                now
            ],
        )?;
        drop(connection);
        self.get_subagent_template(&id)?
            .ok_or_else(|| MemoryError::Invalid("template de sous-agent introuvable".into()))
    }

    pub fn delete_subagent_template(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM subagent_templates WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Bibliothèque de prompts (M13) ---------------------------------
}
