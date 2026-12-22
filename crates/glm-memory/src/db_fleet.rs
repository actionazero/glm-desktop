//! Flotte, missions, sous-agents et checkpoints.

use super::*;

impl Db {
    #[allow(clippy::too_many_arguments)]
    pub fn create_agent_run(
        &self,
        repo: &str,
        agent: &str,
        task: &str,
        worktree: &str,
        branch: &str,
        mode: &str,
    ) -> Result<AgentRun, MemoryError> {
        let now = now_ms();
        let run = AgentRun {
            id: uuid::Uuid::new_v4().to_string(),
            repo: repo.to_string(),
            agent: agent.to_string(),
            task: task.to_string(),
            worktree: worktree.to_string(),
            branch: branch.to_string(),
            mode: mode.to_string(),
            status: "queued".into(),
            exit_code: None,
            output: String::new(),
            diff: String::new(),
            files_changed: 0,
            insertions: 0,
            deletions: 0,
            provider_id: None,
            provider_name: None,
            model: None,
            cost_usd: 0.0,
            created_at: now,
            updated_at: now,
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO agent_runs
                (id, repo, agent, task, worktree, branch, mode, status, exit_code, output, diff,
                 files_changed, insertions, deletions, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'queued', NULL, '', '', 0, 0, 0, ?8, ?8)",
            params![
                run.id,
                run.repo,
                run.agent,
                run.task,
                run.worktree,
                run.branch,
                run.mode,
                now
            ],
        )?;
        Ok(run)
    }

    pub fn list_agent_runs(&self) -> Result<Vec<AgentRun>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, repo, agent, task, worktree, branch, mode, status, exit_code, output, diff,
                    files_changed, insertions, deletions, created_at, updated_at,
                    provider_id, provider_name, model, cost_usd
             FROM agent_runs ORDER BY created_at DESC",
        )?;
        let rows = statement.query_map([], map_agent_run)?;
        let mut runs = Vec::new();
        for row in rows {
            runs.push(row?);
        }
        Ok(runs)
    }

    pub fn get_agent_run(&self, id: &str) -> Result<Option<AgentRun>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, repo, agent, task, worktree, branch, mode, status, exit_code, output, diff,
                        files_changed, insertions, deletions, created_at, updated_at,
                        provider_id, provider_name, model, cost_usd
                 FROM agent_runs WHERE id = ?1",
                [id],
                map_agent_run,
            )
            .optional()?)
    }

    pub fn set_agent_run_worktree(
        &self,
        id: &str,
        worktree: &str,
        branch: &str,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_runs SET worktree = ?2, branch = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, worktree, branch, now_ms()],
        )?;
        Ok(())
    }

    /// Enregistre le fournisseur et le modèle effectifs d'un run (badge kanban).
    pub fn set_agent_run_endpoint(
        &self,
        id: &str,
        provider_id: Option<&str>,
        provider_name: Option<&str>,
        model: Option<&str>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_runs
             SET provider_id = ?2, provider_name = ?3, model = ?4, updated_at = ?5
             WHERE id = ?1",
            params![id, provider_id, provider_name, model, now_ms()],
        )?;
        Ok(())
    }

    pub fn set_agent_run_status(&self, id: &str, status: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_runs SET status = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, status, now_ms()],
        )?;
        Ok(())
    }

    pub fn update_agent_run_output(&self, id: &str, output: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_runs SET output = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, output, now_ms()],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn finish_agent_run(
        &self,
        id: &str,
        status: &str,
        exit_code: Option<i32>,
        output: &str,
        diff: &str,
        files_changed: u32,
        insertions: u32,
        deletions: u32,
        cost_usd: f64,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_runs
             SET status = ?2, exit_code = ?3, output = ?4, diff = ?5,
                 files_changed = ?6, insertions = ?7, deletions = ?8,
                 cost_usd = ?9, updated_at = ?10
             WHERE id = ?1",
            params![
                id,
                status,
                exit_code,
                output,
                diff,
                files_changed as i64,
                insertions as i64,
                deletions as i64,
                cost_usd.max(0.0),
                now_ms()
            ],
        )?;
        Ok(())
    }

    pub fn delete_agent_run(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM agent_runs WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Résumés de sessions ---------------------------------------------

    pub fn save_session_summary(&self, session_id: &str, summary: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO session_summaries (session_id, summary, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(session_id) DO UPDATE SET
                summary = excluded.summary, updated_at = excluded.updated_at",
            params![session_id, summary, now_ms()],
        )?;
        Ok(())
    }

    pub fn get_session_summary(&self, session_id: &str) -> Result<Option<String>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT summary FROM session_summaries WHERE session_id = ?1",
                [session_id],
                |row| row.get(0),
            )
            .optional()?)
    }

    // ---- Tâches de flotte planifiées (DAG) ------------------------------

    pub fn insert_fleet_task(&self, input: &FleetTaskInput) -> Result<FleetTask, MemoryError> {
        let now = now_ms();
        let depends_on = serde_json::to_string(&input.depends_on)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;
        let files_scope = serde_json::to_string(&input.files_scope)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;
        let connection = self.lock()?;
        connection.execute(
            "INSERT OR REPLACE INTO fleet_tasks
                (run_id, task_id, agent_id, status, depends_on, prompt, result_summary,
                 diff, files_scope, acceptance, agent_run_id, position, repo, mode,
                 created_at, updated_at)
             VALUES (?1, ?2, ?3, 'pending', ?4, ?5, '', '', ?6, ?7, NULL, ?8, ?9, ?10, ?11, ?11)",
            params![
                input.run_id,
                input.task_id,
                input.agent_id,
                depends_on,
                input.prompt,
                files_scope,
                input.acceptance,
                input.position,
                input.repo,
                input.mode,
                now
            ],
        )?;
        drop(connection);
        self.get_fleet_task(&input.run_id, &input.task_id)?
            .ok_or_else(|| MemoryError::Invalid("tâche de flotte introuvable".into()))
    }

    pub fn list_fleet_tasks(&self, run_id: Option<&str>) -> Result<Vec<FleetTask>, MemoryError> {
        let connection = self.lock()?;
        let mut tasks = Vec::new();
        if let Some(run_id) = run_id {
            let mut statement = connection.prepare(
                "SELECT run_id, task_id, agent_id, status, depends_on, prompt, result_summary,
                        diff, files_scope, acceptance, agent_run_id, position, repo, mode,
                        created_at, updated_at
                 FROM fleet_tasks WHERE run_id = ?1 ORDER BY position ASC, created_at ASC",
            )?;
            let rows = statement.query_map([run_id], map_fleet_task)?;
            for row in rows {
                tasks.push(row?);
            }
        } else {
            let mut statement = connection.prepare(
                "SELECT run_id, task_id, agent_id, status, depends_on, prompt, result_summary,
                        diff, files_scope, acceptance, agent_run_id, position, repo, mode,
                        created_at, updated_at
                 FROM fleet_tasks ORDER BY created_at ASC, run_id ASC, position ASC",
            )?;
            let rows = statement.query_map([], map_fleet_task)?;
            for row in rows {
                tasks.push(row?);
            }
        }
        Ok(tasks)
    }

    pub fn get_fleet_task(
        &self,
        run_id: &str,
        task_id: &str,
    ) -> Result<Option<FleetTask>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT run_id, task_id, agent_id, status, depends_on, prompt, result_summary,
                        diff, files_scope, acceptance, agent_run_id, position, repo, mode,
                        created_at, updated_at
                 FROM fleet_tasks WHERE run_id = ?1 AND task_id = ?2",
                [run_id, task_id],
                map_fleet_task,
            )
            .optional()?)
    }

    pub fn set_fleet_task_running(
        &self,
        run_id: &str,
        task_id: &str,
        agent_run_id: Option<&str>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE fleet_tasks
             SET status = 'running', agent_run_id = COALESCE(?3, agent_run_id),
                 result_summary = '', diff = '', updated_at = ?4
             WHERE run_id = ?1 AND task_id = ?2",
            params![run_id, task_id, agent_run_id, now_ms()],
        )?;
        Ok(())
    }

    pub fn finish_fleet_task(
        &self,
        run_id: &str,
        task_id: &str,
        status: &str,
        result_summary: &str,
        diff: &str,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE fleet_tasks
             SET status = ?3, result_summary = ?4, diff = ?5, updated_at = ?6
             WHERE run_id = ?1 AND task_id = ?2",
            params![run_id, task_id, status, result_summary, diff, now_ms()],
        )?;
        Ok(())
    }

    pub fn clear_fleet_tasks(&self, run_id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM fleet_tasks WHERE run_id = ?1", [run_id])?;
        Ok(())
    }

    /// Enregistre un replan adaptatif de mission (historique FleetView).
    pub fn add_fleet_replan(
        &self,
        run_id: &str,
        failed_task_id: &str,
        error: &str,
        tasks: &[FleetReplanTask],
    ) -> Result<FleetReplan, MemoryError> {
        let now = now_ms();
        let id = uuid::Uuid::new_v4().to_string();
        let tasks_json = serde_json::to_string(tasks)
            .map_err(|failure| MemoryError::Invalid(format!("replan : {failure}")))?;
        let error_short = error.chars().take(2_000).collect::<String>();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO fleet_replans
                (id, run_id, failed_task_id, error, tasks, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, run_id, failed_task_id, error_short, tasks_json, now],
        )?;
        Ok(FleetReplan {
            id,
            run_id: run_id.to_string(),
            failed_task_id: failed_task_id.to_string(),
            error: error_short,
            tasks: tasks.to_vec(),
            created_at: now,
        })
    }

    pub fn list_fleet_replans(
        &self,
        run_id: Option<&str>,
    ) -> Result<Vec<FleetReplan>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, run_id, failed_task_id, error, tasks, created_at
             FROM fleet_replans
             WHERE (?1 IS NULL OR run_id = ?1)
             ORDER BY created_at ASC",
        )?;
        let rows = statement.query_map([run_id], |row| {
            let tasks_json: String = row.get(4)?;
            Ok(FleetReplan {
                id: row.get(0)?,
                run_id: row.get(1)?,
                failed_task_id: row.get(2)?,
                error: row.get(3)?,
                tasks: serde_json::from_str(&tasks_json).unwrap_or_default(),
                created_at: row.get(5)?,
            })
        })?;
        let mut replans = Vec::new();
        for row in rows {
            replans.push(row?);
        }
        Ok(replans)
    }

    // ---- Sous-agents persistés -------------------------------------------

    pub fn save_subagent_run(&self, run: &SubagentRun) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO subagent_runs
                (id, parent_session_id, task, worktree, branch, template_id,
                 template_name, template_icon, profile_id, profile_name, status, output,
                 reasoning, logs, report, diff, files_changed, insertions, deletions,
                 budget_used, budget_total, budget_exhausted, tokens_in, tokens_out,
                 cost_usd, provider_id, model, error, created_at, updated_at, started_at,
                 finished_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                     ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28,
                     ?29, ?30, ?31, ?32)
             ON CONFLICT(id) DO UPDATE SET
                parent_session_id = excluded.parent_session_id,
                task = excluded.task,
                worktree = excluded.worktree,
                branch = excluded.branch,
                template_id = excluded.template_id,
                template_name = excluded.template_name,
                template_icon = excluded.template_icon,
                profile_id = excluded.profile_id,
                profile_name = excluded.profile_name,
                status = excluded.status,
                output = excluded.output,
                reasoning = excluded.reasoning,
                logs = excluded.logs,
                report = excluded.report,
                diff = excluded.diff,
                files_changed = excluded.files_changed,
                insertions = excluded.insertions,
                deletions = excluded.deletions,
                budget_used = excluded.budget_used,
                budget_total = excluded.budget_total,
                budget_exhausted = excluded.budget_exhausted,
                tokens_in = excluded.tokens_in,
                tokens_out = excluded.tokens_out,
                cost_usd = excluded.cost_usd,
                provider_id = excluded.provider_id,
                model = excluded.model,
                error = excluded.error,
                updated_at = excluded.updated_at,
                started_at = excluded.started_at,
                finished_at = excluded.finished_at",
            params![
                run.id,
                run.parent_session_id,
                run.task,
                run.worktree,
                run.branch,
                run.template_id,
                run.template_name,
                run.template_icon,
                run.profile_id,
                run.profile_name,
                run.status,
                run.output,
                run.reasoning,
                run.logs,
                run.report,
                run.diff,
                run.files_changed as i64,
                run.insertions as i64,
                run.deletions as i64,
                run.budget_used as i64,
                run.budget_total as i64,
                run.budget_exhausted as i64,
                run.tokens_in as i64,
                run.tokens_out as i64,
                run.cost_usd,
                run.provider_id,
                run.model,
                run.error,
                run.created_at,
                run.updated_at,
                run.started_at,
                run.finished_at
            ],
        )?;
        Ok(())
    }

    pub fn list_subagent_runs(&self) -> Result<Vec<SubagentRun>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, parent_session_id, task, worktree, branch, template_id, template_name,
                    template_icon, profile_id, profile_name, status, output, reasoning, logs,
                    report, diff, files_changed, insertions, deletions, budget_used,
                    budget_total, budget_exhausted, tokens_in, tokens_out, cost_usd,
                    provider_id, model, error, created_at, updated_at, started_at, finished_at
             FROM subagent_runs ORDER BY created_at ASC",
        )?;
        let rows = statement.query_map([], map_subagent_run)?;
        let mut runs = Vec::new();
        for row in rows {
            runs.push(row?);
        }
        Ok(runs)
    }

    pub fn get_subagent_run(&self, id: &str) -> Result<Option<SubagentRun>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, parent_session_id, task, worktree, branch, template_id, template_name,
                        template_icon, profile_id, profile_name, status, output, reasoning, logs,
                        report, diff, files_changed, insertions, deletions, budget_used,
                        budget_total, budget_exhausted, tokens_in, tokens_out, cost_usd,
                        provider_id, model, error, created_at, updated_at, started_at,
                        finished_at
                 FROM subagent_runs WHERE id = ?1",
                [id],
                map_subagent_run,
            )
            .optional()?)
    }

    pub fn mark_interrupted_subagent_runs(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let now = now_ms();
        let updated = connection.execute(
            "UPDATE subagent_runs
             SET status = 'interrupted', updated_at = ?1,
                 finished_at = COALESCE(finished_at, ?1)
             WHERE status IN ('queued', 'running')",
            [now],
        )?;
        Ok(updated)
    }

    // ---- Missions internes (scheduler du chat) --------------------------

    pub fn save_mission_state(&self, id: &str, state: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO missions (id, state, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET state = excluded.state, updated_at = excluded.updated_at",
            params![id, state, now_ms()],
        )?;
        Ok(())
    }

    pub fn get_mission_state(&self, id: &str) -> Result<Option<String>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row("SELECT state FROM missions WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn list_mission_states(&self) -> Result<Vec<String>, MemoryError> {
        let connection = self.lock()?;
        let mut statement =
            connection.prepare("SELECT state FROM missions ORDER BY updated_at DESC")?;
        let rows = statement.query_map([], |row| row.get(0))?;
        let mut states = Vec::new();
        for row in rows {
            states.push(row?);
        }
        Ok(states)
    }

    pub fn delete_mission_state(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM missions WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Agents personnalisés -------------------------------------------

    pub fn list_custom_agents(&self) -> Result<Vec<CustomAgent>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, avatar_seed, detection_command, command_template,
                    output_format, env, doc_url, created_at, updated_at
             FROM custom_agents ORDER BY created_at ASC",
        )?;
        let rows = statement.query_map([], map_custom_agent)?;
        let mut agents = Vec::new();
        for row in rows {
            agents.push(row?);
        }
        Ok(agents)
    }

    pub fn get_custom_agent(&self, id: &str) -> Result<Option<CustomAgent>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, avatar_seed, detection_command, command_template,
                        output_format, env, doc_url, created_at, updated_at
                 FROM custom_agents WHERE id = ?1",
                [id],
                map_custom_agent,
            )
            .optional()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_custom_agent(
        &self,
        id: Option<&str>,
        name: &str,
        avatar_seed: &str,
        detection_command: &str,
        command_template: &str,
        output_format: &str,
        env: &str,
        doc_url: &str,
    ) -> Result<CustomAgent, MemoryError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("Nom d'agent vide.".into()));
        }
        if command_template.trim().is_empty() {
            return Err(MemoryError::Invalid(
                "Template d'appel headless vide.".into(),
            ));
        }
        let now = now_ms();
        let connection = self.lock()?;
        let existing = match id {
            Some(id) => connection
                .query_row(
                    "SELECT created_at FROM custom_agents WHERE id = ?1",
                    [id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?,
            None => None,
        };
        let id = id
            .map(str::to_string)
            .unwrap_or_else(|| format!("custom-{}", uuid::Uuid::new_v4()));
        let created_at = existing.unwrap_or(now);
        connection.execute(
            "INSERT INTO custom_agents
                (id, name, avatar_seed, detection_command, command_template,
                 output_format, env, doc_url, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                avatar_seed = excluded.avatar_seed,
                detection_command = excluded.detection_command,
                command_template = excluded.command_template,
                output_format = excluded.output_format,
                env = excluded.env,
                doc_url = excluded.doc_url,
                updated_at = excluded.updated_at",
            params![
                id,
                name,
                avatar_seed,
                detection_command,
                command_template,
                output_format,
                env,
                doc_url,
                created_at,
                now
            ],
        )?;
        drop(connection);
        self.get_custom_agent(&id)?
            .ok_or_else(|| MemoryError::Invalid("agent personnalisé introuvable".into()))
    }

    pub fn delete_custom_agent(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM custom_agents WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Checkpoints Git -------------------------------------------------

    pub fn create_agent_checkpoint(
        &self,
        session_id: &str,
        message_id: &str,
        repo: &str,
        commit_sha: &str,
    ) -> Result<AgentCheckpoint, MemoryError> {
        let checkpoint = AgentCheckpoint {
            id: uuid::Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            message_id: message_id.to_string(),
            repo: repo.to_string(),
            commit_sha: commit_sha.to_string(),
            created_at: now_ms(),
            rolled_back: false,
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO agent_checkpoints
                (id, session_id, message_id, repo, commit_sha, created_at, rolled_back)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
            params![
                checkpoint.id,
                checkpoint.session_id,
                checkpoint.message_id,
                checkpoint.repo,
                checkpoint.commit_sha,
                checkpoint.created_at
            ],
        )?;
        Ok(checkpoint)
    }

    pub fn latest_agent_checkpoint(
        &self,
        session_id: &str,
    ) -> Result<Option<AgentCheckpoint>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, session_id, message_id, repo, commit_sha, created_at, rolled_back
                 FROM agent_checkpoints
                 WHERE session_id = ?1 ORDER BY created_at DESC LIMIT 1",
                [session_id],
                map_agent_checkpoint,
            )
            .optional()?)
    }

    pub fn checkpoint_for_message(
        &self,
        message_id: &str,
        repo: &str,
    ) -> Result<Option<AgentCheckpoint>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, session_id, message_id, repo, commit_sha, created_at, rolled_back
                 FROM agent_checkpoints
                 WHERE message_id = ?1 AND repo = ?2 ORDER BY created_at DESC LIMIT 1",
                params![message_id, repo],
                map_agent_checkpoint,
            )
            .optional()?)
    }

    pub fn mark_checkpoint_rolled_back(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_checkpoints SET rolled_back = 1 WHERE id = ?1",
            [id],
        )?;
        Ok(())
    }

    // ---- Providers ------------------------------------------------------
}
