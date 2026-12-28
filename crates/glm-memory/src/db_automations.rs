//! Automatisations et file d'exécution.

use super::*;

impl Db {
    pub fn list_automations(&self) -> Result<Vec<Automation>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, description, prompt, profile_id, trigger_kind,
                    trigger_config, enabled, cursor, next_run_at, last_run_at,
                    created_at, updated_at, action_kind, action_config
             FROM automations ORDER BY enabled DESC, updated_at DESC",
        )?;
        let rows = statement.query_map([], map_automation)?;
        let mut automations = Vec::new();
        for row in rows {
            automations.push(row?);
        }
        Ok(automations)
    }

    pub fn get_automation(&self, id: &str) -> Result<Option<Automation>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, description, prompt, profile_id, trigger_kind,
                        trigger_config, enabled, cursor, next_run_at, last_run_at,
                        created_at, updated_at, action_kind, action_config
                 FROM automations WHERE id = ?1",
                [id],
                map_automation,
            )
            .optional()?)
    }

    pub fn save_automation(&self, input: &AutomationInput) -> Result<Automation, MemoryError> {
        let name = input.name.trim();
        let prompt = input.prompt.trim();
        let action_kind = if input.action_kind.trim().is_empty() {
            "prompt"
        } else {
            input.action_kind.trim()
        };
        if !matches!(action_kind, "prompt" | "mission" | "webhook") {
            return Err(MemoryError::Invalid(
                "Action inconnue (prompt, mission ou webhook).".into(),
            ));
        }
        if name.is_empty() || (prompt.is_empty() && action_kind == "prompt") {
            return Err(MemoryError::Invalid(
                "Le nom et le prompt de l'automatisation sont obligatoires.".into(),
            ));
        }
        if prompt.chars().count() > AUTOMATION_PROMPT_MAX_CHARS {
            return Err(MemoryError::Invalid(format!(
                "Prompt d'automatisation limité à {AUTOMATION_PROMPT_MAX_CHARS} caractères."
            )));
        }
        if !matches!(
            input.trigger_kind.as_str(),
            "cron" | "interval" | "connector" | "file" | "mission" | "webhook"
        ) {
            return Err(MemoryError::Invalid(
                "Déclencheur inconnu (cron, interval, connector, file, mission ou webhook).".into(),
            ));
        }
        if input.profile_id.is_some()
            && self
                .get_subagent_profile(input.profile_id.as_deref().unwrap_or_default())?
                .is_none()
        {
            return Err(MemoryError::Invalid(
                "Profil de sous-agent introuvable.".into(),
            ));
        }
        let trigger_config = serde_json::to_string(&input.trigger_config)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;
        let action_config = serde_json::to_string(&input.action_config)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;
        let now = now_ms();
        let connection = self.lock()?;
        let existing = match input.id.as_deref() {
            Some(id) => connection
                .query_row(
                    "SELECT created_at FROM automations WHERE id = ?1",
                    [id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?,
            None => None,
        };
        let id = input
            .id
            .clone()
            .unwrap_or_else(|| format!("auto-{}", uuid::Uuid::new_v4()));
        let created_at = existing.unwrap_or(now);
        connection.execute(
            "INSERT INTO automations
                (id, name, description, prompt, profile_id, trigger_kind,
                 trigger_config, enabled, cursor, next_run_at, last_run_at,
                 created_at, updated_at, action_kind, action_config)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9, NULL, ?10, ?11, ?12, ?13)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                prompt = excluded.prompt,
                profile_id = excluded.profile_id,
                trigger_kind = excluded.trigger_kind,
                trigger_config = excluded.trigger_config,
                enabled = excluded.enabled,
                next_run_at = excluded.next_run_at,
                updated_at = excluded.updated_at,
                action_kind = excluded.action_kind,
                action_config = excluded.action_config",
            params![
                id,
                name,
                input.description.trim(),
                prompt,
                input.profile_id,
                input.trigger_kind,
                trigger_config,
                input.enabled as i64,
                input.next_run_at,
                created_at,
                now,
                action_kind,
                action_config
            ],
        )?;
        drop(connection);
        self.get_automation(&id)?
            .ok_or_else(|| MemoryError::Invalid("automatisation introuvable".into()))
    }

    pub fn set_automation_enabled(&self, id: &str, enabled: bool) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automations SET enabled = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, enabled as i64, now_ms()],
        )?;
        Ok(())
    }

    pub fn delete_automation(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "DELETE FROM automation_queue WHERE automation_id = ?1",
            [id],
        )?;
        connection.execute("DELETE FROM automation_runs WHERE automation_id = ?1", [id])?;
        connection.execute("DELETE FROM automations WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn update_automation_schedule(
        &self,
        id: &str,
        cursor: Option<&str>,
        next_run_at: Option<i64>,
        last_run_at: Option<i64>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automations SET cursor = ?2, next_run_at = ?3, last_run_at = ?4
             WHERE id = ?1",
            params![id, cursor, next_run_at, last_run_at],
        )?;
        Ok(())
    }

    pub fn update_automation_cursor(
        &self,
        id: &str,
        cursor: Option<&str>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automations SET cursor = ?2 WHERE id = ?1",
            params![id, cursor],
        )?;
        Ok(())
    }

    /// Met à jour uniquement la date de dernière exécution (sans toucher au
    /// curseur ni à la prochaine échéance calculés par le démon).
    pub fn set_automation_last_run(&self, id: &str, last_run_at: i64) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automations SET last_run_at = ?2 WHERE id = ?1",
            params![id, last_run_at],
        )?;
        Ok(())
    }

    pub fn enqueue_automation(
        &self,
        automation_id: &str,
        trigger: &str,
        scheduled_for: i64,
    ) -> Result<AutomationQueueItem, MemoryError> {
        let id = format!("queue-{}", uuid::Uuid::new_v4());
        let connection = self.lock()?;
        connection.execute(
            "INSERT OR IGNORE INTO automation_queue
                (id, automation_id, trigger, scheduled_for, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, automation_id, trigger, scheduled_for, now_ms()],
        )?;
        connection
            .query_row(
                "SELECT id, automation_id, trigger, scheduled_for, created_at
                 FROM automation_queue
                 WHERE automation_id = ?1 AND scheduled_for = ?2",
                params![automation_id, scheduled_for],
                map_automation_queue_item,
            )
            .map_err(Into::into)
    }

    pub fn due_automation_queue(
        &self,
        now: i64,
        limit: usize,
    ) -> Result<Vec<AutomationQueueItem>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT q.id, q.automation_id, q.trigger, q.scheduled_for, q.created_at
             FROM automation_queue q
             JOIN automations a ON a.id = q.automation_id
             WHERE q.scheduled_for <= ?1 AND a.enabled = 1
             ORDER BY q.scheduled_for, q.created_at LIMIT ?2",
        )?;
        let rows = statement.query_map(params![now, limit as i64], map_automation_queue_item)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn remove_automation_queue_item(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM automation_queue WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn clear_automation_queue(&self, automation_id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "DELETE FROM automation_queue WHERE automation_id = ?1",
            [automation_id],
        )?;
        Ok(())
    }

    pub fn create_automation_run(
        &self,
        automation_id: &str,
        trigger: &str,
    ) -> Result<AutomationRun, MemoryError> {
        let id = format!("run-{}", uuid::Uuid::new_v4());
        let now = now_ms();
        let connection = self.lock()?;
        let name: String = connection
            .query_row(
                "SELECT name FROM automations WHERE id = ?1",
                [automation_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| MemoryError::Invalid("Automatisation introuvable.".into()))?;
        connection.execute(
            "INSERT INTO automation_runs
                (id, automation_id, trigger, status, summary, error,
                 started_at, ended_at, duration_ms, created_at)
             VALUES (?1, ?2, ?3, 'queued', '', NULL, NULL, NULL, NULL, ?4)",
            params![id, automation_id, trigger, now],
        )?;
        Ok(AutomationRun {
            id,
            automation_id: automation_id.to_string(),
            automation_name: name,
            trigger: trigger.to_string(),
            status: "queued".into(),
            summary: String::new(),
            error: None,
            started_at: None,
            ended_at: None,
            duration_ms: None,
            created_at: now,
        })
    }

    pub fn start_automation_run(&self, id: &str, started_at: i64) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automation_runs SET status = 'running', started_at = ?2 WHERE id = ?1",
            params![id, started_at],
        )?;
        Ok(())
    }

    pub fn finish_automation_run(
        &self,
        id: &str,
        status: &str,
        summary: &str,
        error: Option<&str>,
        ended_at: i64,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automation_runs
             SET status = ?2, summary = ?3, error = ?4, ended_at = ?5,
                 duration_ms = CASE
                     WHEN started_at IS NULL THEN NULL
                     ELSE ?5 - started_at
                 END
             WHERE id = ?1",
            params![id, status, summary, error, ended_at],
        )?;
        Ok(())
    }

    pub fn get_automation_run(&self, id: &str) -> Result<Option<AutomationRun>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT r.id, r.automation_id, a.name, r.trigger, r.status,
                        r.summary, r.error, r.started_at, r.ended_at,
                        r.duration_ms, r.created_at
                 FROM automation_runs r
                 LEFT JOIN automations a ON a.id = r.automation_id
                 WHERE r.id = ?1",
                [id],
                map_automation_run,
            )
            .optional()?)
    }

    pub fn list_automation_runs(
        &self,
        automation_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<AutomationRun>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT r.id, r.automation_id, a.name, r.trigger, r.status,
                    r.summary, r.error, r.started_at, r.ended_at,
                    r.duration_ms, r.created_at
             FROM automation_runs r
             LEFT JOIN automations a ON a.id = r.automation_id
             WHERE (?1 IS NULL OR r.automation_id = ?1)
             ORDER BY r.created_at DESC LIMIT ?2",
        )?;
        let rows = statement.query_map(
            params![automation_id, limit.clamp(1, 500) as i64],
            map_automation_run,
        )?;
        let mut runs = Vec::new();
        for row in rows {
            runs.push(row?);
        }
        Ok(runs)
    }

    pub fn count_running_automation_runs(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let count: i64 = connection.query_row(
            "SELECT COUNT(*) FROM automation_runs WHERE status IN ('queued', 'running')",
            [],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }

    /// Au démarrage : les exécutions laissées « running » ou « queued » sont
    /// marquées comme interrompues et la file reste intacte pour être rejouée.
    pub fn recover_automation_runs(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let changed = connection.execute(
            "UPDATE automation_runs
             SET status = 'failed', error = 'Interrompu au redémarrage.',
                 ended_at = ?1
             WHERE status IN ('running', 'queued')",
            [now_ms()],
        )?;
        Ok(changed)
    }
}
