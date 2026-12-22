//! Bots compagnons.

use super::*;

impl Db {
    pub fn list_bots(&self) -> Result<Vec<Bot>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, persona, avatar_seed, avatar_palette, model, provider_id, tools, skills,
                    memory_scope, memory_enabled, temperature, max_tokens, top_p, voice_id,
                    status, is_preset, created_at, updated_at
             FROM bots ORDER BY is_preset DESC, created_at ASC, name ASC",
        )?;
        let rows = statement.query_map([], map_bot)?;
        let mut bots = Vec::new();
        for row in rows {
            bots.push(row?);
        }
        Ok(bots)
    }

    pub fn get_bot(&self, id: &str) -> Result<Option<Bot>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, persona, avatar_seed, avatar_palette, model, provider_id, tools, skills,
                    memory_scope, memory_enabled, temperature, max_tokens, top_p, voice_id,
                    status, is_preset, created_at, updated_at
                 FROM bots WHERE id = ?1",
                [id],
                map_bot,
            )
            .optional()?)
    }

    pub fn require_bot(&self, id: &str) -> Result<Bot, MemoryError> {
        self.get_bot(id)?
            .ok_or_else(|| MemoryError::BotNotFound(id.to_string()))
    }

    pub fn create_bot(
        &self,
        name: &str,
        persona: &str,
        avatar_seed: &str,
        model: Option<&str>,
    ) -> Result<Bot, MemoryError> {
        self.save_bot(&BotInput {
            id: None,
            name: name.to_string(),
            persona: persona.to_string(),
            avatar_seed: Some(avatar_seed.to_string()),
            model: model.map(str::to_string),
            provider_id: None,
            tools: Vec::new(),
            skills: Vec::new(),
            memory_enabled: true,
            temperature: None,
            max_tokens: None,
            top_p: None,
            voice_id: None,
        })
    }

    pub fn update_bot(
        &self,
        id: &str,
        name: &str,
        persona: &str,
        avatar_seed: &str,
        model: Option<&str>,
    ) -> Result<Bot, MemoryError> {
        let current = self.require_bot(id)?;
        self.save_bot(&BotInput {
            id: Some(id.to_string()),
            name: name.to_string(),
            persona: persona.to_string(),
            avatar_seed: Some(avatar_seed.to_string()),
            model: model.map(str::to_string),
            provider_id: current.provider_id,
            tools: current.tools,
            skills: current.skills,
            memory_enabled: current.memory_enabled,
            temperature: current.temperature,
            max_tokens: current.max_tokens,
            top_p: current.top_p,
            voice_id: current.voice_id,
        })
    }

    /// Crée ou met à jour un bot avec tous ses réglages (sans aucun secret).
    pub fn save_bot(&self, input: &BotInput) -> Result<Bot, MemoryError> {
        let name = input.name.trim();
        let persona = input.persona.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("nom de bot vide".into()));
        }
        if persona.is_empty() {
            return Err(MemoryError::Invalid("persona vide".into()));
        }
        if persona.chars().count() > 16_000 {
            return Err(MemoryError::Invalid(
                "persona trop longue (16 000 caractères maximum)".into(),
            ));
        }
        let temperature = input.temperature;
        if let Some(value) = temperature {
            if !(0.0..=2.0).contains(&value) {
                return Err(MemoryError::Invalid(
                    "température bornée entre 0 et 2".into(),
                ));
            }
        }
        let top_p = input.top_p;
        if let Some(value) = top_p {
            if !(0.0..=1.0).contains(&value) {
                return Err(MemoryError::Invalid("top_p borné entre 0 et 1".into()));
            }
        }
        if let Some(value) = input.max_tokens {
            if !(1..=200_000).contains(&value) {
                return Err(MemoryError::Invalid(
                    "max_tokens borné entre 1 et 200 000".into(),
                ));
            }
        }
        let provider_id = input
            .provider_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let model = input
            .model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let voice_id = input
            .voice_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let tools = glm_core::normalize_allowlist(&input.tools);
        let skills = glm_core::normalize_allowlist(&input.skills);
        let now = now_ms();
        let connection = self.lock()?;
        let existing = match input.id.as_deref() {
            Some(id) => connection
                .query_row(
                    "SELECT id, avatar_seed, avatar_palette, memory_scope, status,
                            is_preset, created_at
                     FROM bots WHERE id = ?1",
                    [id],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, String>(4)?,
                            row.get::<_, i64>(5)? != 0,
                            row.get::<_, i64>(6)?,
                        ))
                    },
                )
                .optional()?,
            None => None,
        };
        let (id, avatar_seed, avatar_palette, memory_scope, status, is_preset, created_at) =
            match existing {
                Some((id, seed, palette, scope, status, is_preset, created_at)) => (
                    id,
                    input
                        .avatar_seed
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(str::to_string)
                        .unwrap_or(seed),
                    palette,
                    scope,
                    status,
                    is_preset,
                    created_at,
                ),
                None => (
                    input
                        .id
                        .clone()
                        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
                    input
                        .avatar_seed
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .unwrap_or("dot")
                        .to_string(),
                    None,
                    "session".to_string(),
                    "active".to_string(),
                    false,
                    now,
                ),
            };
        let tools_json = serde_json::to_string(&tools).unwrap_or_else(|_| "[]".into());
        let skills_json = serde_json::to_string(&skills).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT INTO bots
                (id, name, persona, avatar_seed, avatar_palette, model, provider_id,
                 tools, skills, memory_scope, memory_enabled, temperature, max_tokens,
                 top_p, voice_id, status, is_preset, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                     ?16, ?17, ?18, ?19)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                persona = excluded.persona,
                avatar_seed = excluded.avatar_seed,
                model = excluded.model,
                provider_id = excluded.provider_id,
                tools = excluded.tools,
                skills = excluded.skills,
                memory_enabled = excluded.memory_enabled,
                temperature = excluded.temperature,
                max_tokens = excluded.max_tokens,
                top_p = excluded.top_p,
                voice_id = excluded.voice_id,
                updated_at = excluded.updated_at",
            params![
                id,
                name,
                persona,
                avatar_seed,
                avatar_palette,
                model,
                provider_id,
                tools_json,
                skills_json,
                memory_scope,
                if input.memory_enabled { 1 } else { 0 },
                temperature,
                input.max_tokens.map(|value| value as i64),
                top_p,
                voice_id,
                status,
                if is_preset { 1 } else { 0 },
                created_at,
                now
            ],
        )?;
        drop(connection);
        self.require_bot(&id)
    }

    pub fn delete_bot(&self, id: &str) -> Result<(), MemoryError> {
        let _ = self.require_bot(id)?;
        let connection = self.lock()?;
        let fallback: String = connection
            .query_row(
                "SELECT id FROM bots WHERE id != ?1
                 ORDER BY (id = ?2) DESC, is_preset DESC, created_at ASC LIMIT 1",
                params![id, glm_core::DEFAULT_BOT_ID],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or_else(|| glm_core::DEFAULT_BOT_ID.to_string());
        connection.execute(
            "UPDATE sessions SET bot_id = ?2 WHERE bot_id = ?1",
            params![id, fallback],
        )?;
        connection.execute("DELETE FROM memories WHERE bot_id = ?1", [id])?;
        connection.execute("DELETE FROM bots WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Statistiques agrégées d'un bot (messages, tokens, coût, providers),
    /// incluant les missions exécutées comme sous-agent (`delegate_to_bot`).
    pub fn bot_stats(&self, bot_id: &str) -> Result<BotStats, MemoryError> {
        let connection = self.lock()?;
        let mut stats = {
            let mut statement = connection.prepare(
                "SELECT COUNT(m.id),
                        COALESCE(SUM(m.tokens_in), 0),
                        COALESCE(SUM(m.tokens_out), 0),
                        COALESCE(SUM(m.cost_usd), 0.0),
                        MAX(m.created_at),
                        GROUP_CONCAT(DISTINCT COALESCE(p.name, m.provider_id))
                 FROM sessions s
                 LEFT JOIN messages m ON m.session_id = s.id
                 LEFT JOIN providers p ON p.id = m.provider_id
                 WHERE s.bot_id = ?1",
            )?;
            statement.query_row([bot_id], |row| {
                let providers: Option<String> = row.get(5)?;
                Ok(BotStats {
                    bot_id: bot_id.to_string(),
                    messages: row.get(0)?,
                    tokens_in: row.get(1)?,
                    tokens_out: row.get(2)?,
                    cost_usd: row.get(3)?,
                    last_used_at: row.get(4)?,
                    providers: providers
                        .map(|value| {
                            let mut list: Vec<String> = value
                                .split(',')
                                .map(str::trim)
                                .filter(|entry| !entry.is_empty())
                                .map(str::to_string)
                                .collect();
                            list.sort();
                            list.dedup();
                            list
                        })
                        .unwrap_or_default(),
                })
            })?
        };
        let template_id = format!("{}{bot_id}", crate::SUBAGENT_BOT_PREFIX);
        let mut statement = connection.prepare(
            "SELECT COUNT(*),
                    COALESCE(SUM(r.tokens_in), 0),
                    COALESCE(SUM(r.tokens_out), 0),
                    COALESCE(SUM(r.cost_usd), 0.0),
                    MAX(r.created_at),
                    GROUP_CONCAT(DISTINCT COALESCE(p.name, r.provider_id))
             FROM subagent_runs r
             LEFT JOIN providers p ON p.id = r.provider_id
             WHERE r.template_id = ?1",
        )?;
        let (runs, tokens_in, tokens_out, cost_usd, last_used_at, providers): (
            i64,
            i64,
            i64,
            f64,
            Option<i64>,
            Option<String>,
        ) = statement.query_row([template_id], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        })?;
        stats.messages += runs;
        stats.tokens_in += tokens_in;
        stats.tokens_out += tokens_out;
        stats.cost_usd += cost_usd;
        stats.last_used_at = match (stats.last_used_at, last_used_at) {
            (Some(left), Some(right)) => Some(left.max(right)),
            (left, right) => left.or(right),
        };
        if let Some(joined) = providers {
            for provider in joined
                .split(',')
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
            {
                if !stats.providers.iter().any(|existing| existing == provider) {
                    stats.providers.push(provider.to_string());
                }
            }
            stats.providers.sort();
        }
        Ok(stats)
    }

    pub fn bot_stats_list(&self) -> Result<Vec<BotStats>, MemoryError> {
        let bots = self.list_bots()?;
        let mut stats = Vec::with_capacity(bots.len());
        for bot in bots {
            stats.push(self.bot_stats(&bot.id)?);
        }
        Ok(stats)
    }

    pub fn set_session_bot(&self, session_id: &str, bot_id: &str) -> Result<Session, MemoryError> {
        self.require_bot(bot_id)?;
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE sessions SET bot_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![session_id, bot_id, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::SessionNotFound(session_id.to_string()));
        }
        drop(connection);
        self.require_session(session_id)
    }

    // ---- Mémoire --------------------------------------------------------
}
