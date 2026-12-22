//! Coûts, usage et fiabilité des agents.

use super::*;

impl Db {
    /// Met à jour le provider, le coût et les tokens d'un message terminé.
    pub fn set_message_usage(
        &self,
        id: &str,
        provider_id: Option<&str>,
        cost_usd: Option<f64>,
        tokens_in: Option<u32>,
        tokens_out: Option<u32>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE messages SET provider_id = ?2, cost_usd = ?3, tokens_in = ?4, tokens_out = ?5
             WHERE id = ?1",
            params![id, provider_id, cost_usd, tokens_in, tokens_out],
        )?;
        if updated == 0 {
            return Err(MemoryError::MessageNotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn cost_since(&self, timestamp: i64) -> Result<f64, MemoryError> {
        let connection = self.lock()?;
        Ok(connection.query_row(
            "SELECT COALESCE(SUM(cost_usd), 0) FROM messages WHERE created_at >= ?1",
            [timestamp],
            |row| row.get(0),
        )?)
    }

    /// Dépenses depuis `timestamp` toutes sources confondues : chat, flotte,
    /// sous-agents et orchestration LLM. Sert au plafond quotidien.
    pub fn cost_since_all(&self, timestamp: i64) -> Result<f64, MemoryError> {
        let connection = self.lock()?;
        Ok(connection.query_row(
            "SELECT COALESCE(SUM(cost), 0) FROM (
                SELECT cost_usd AS cost FROM messages
                WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
                UNION ALL
                SELECT cost_usd AS cost FROM agent_runs
                WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
                UNION ALL
                SELECT cost_usd AS cost FROM subagent_runs
                WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
                UNION ALL
                SELECT cost_usd AS cost FROM orchestration_calls
                WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
             )",
            [timestamp],
            |row| row.get(0),
        )?)
    }

    /// Enregistre un appel LLM d'orchestration (planificateur, vérificateur,
    /// replan, revue de merge) dans le registre unifié.
    #[allow(clippy::too_many_arguments)]
    pub fn record_orchestration_call(
        &self,
        kind: &str,
        mission_id: Option<&str>,
        session_id: Option<&str>,
        provider_id: &str,
        model: &str,
        prompt_tokens: u32,
        eval_tokens: u32,
        cost_usd: f64,
        duration_ms: Option<u64>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO orchestration_calls
                (id, kind, mission_id, session_id, provider_id, model,
                 prompt_tokens, eval_tokens, cost_usd, duration_ms, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                uuid::Uuid::new_v4().to_string(),
                kind,
                mission_id,
                session_id,
                provider_id,
                model,
                prompt_tokens as i64,
                eval_tokens as i64,
                cost_usd,
                duration_ms.map(|value| value as i64),
                now_ms()
            ],
        )?;
        Ok(())
    }

    /// Consommation d'orchestration agrégée pour une mission.
    pub fn orchestration_totals_for_mission(
        &self,
        mission_id: &str,
    ) -> Result<OrchestrationTotals, MemoryError> {
        let connection = self.lock()?;
        Ok(connection.query_row(
            "SELECT
                COALESCE(SUM(cost_usd), 0.0),
                COALESCE(SUM(CASE WHEN kind = 'planner' THEN cost_usd ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN kind = 'verifier' THEN cost_usd ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN kind = 'replan' THEN cost_usd ELSE 0.0 END), 0.0),
                COALESCE(SUM(prompt_tokens), 0),
                COALESCE(SUM(eval_tokens), 0),
                COUNT(*)
             FROM orchestration_calls WHERE mission_id = ?1",
            [mission_id],
            |row| {
                let total: f64 = row.get(0)?;
                let planner: f64 = row.get(1)?;
                let verifier: f64 = row.get(2)?;
                let replan: f64 = row.get(3)?;
                Ok(OrchestrationTotals {
                    total_usd: total,
                    planner_usd: planner,
                    verifier_usd: verifier,
                    replan_usd: replan,
                    other_usd: (total - planner - verifier - replan).max(0.0),
                    prompt_tokens: row.get::<_, i64>(4)?.max(0) as u64,
                    eval_tokens: row.get::<_, i64>(5)?.max(0) as u64,
                    calls: row.get::<_, i64>(6)?.max(0) as u64,
                })
            },
        )?)
    }

    /// Consommation agrégée des sous-agents d'une mission.
    pub fn subagent_usage_for_ids(&self, ids: &[String]) -> Result<SubagentUsage, MemoryError> {
        if ids.is_empty() {
            return Ok(SubagentUsage::default());
        }
        let connection = self.lock()?;
        let placeholders = vec!["?"; ids.len()].join(", ");
        let sql = format!(
            "SELECT COALESCE(SUM(cost_usd), 0.0),
                    COALESCE(SUM(tokens_in), 0),
                    COALESCE(SUM(tokens_out), 0),
                    COUNT(*)
             FROM subagent_runs WHERE id IN ({placeholders})"
        );
        Ok(
            connection.query_row(&sql, rusqlite::params_from_iter(ids.iter()), |row| {
                Ok(SubagentUsage {
                    total_usd: row.get(0)?,
                    prompt_tokens: row.get::<_, i64>(1)?.max(0) as u64,
                    eval_tokens: row.get::<_, i64>(2)?.max(0) as u64,
                    runs: row.get::<_, i64>(3)?.max(0) as u64,
                })
            })?,
        )
    }

    /// Rapport de coûts agrégé sur une fenêtre glissante (30 jours par défaut).
    pub fn cost_report(
        &self,
        now_ms: i64,
        window_days: u32,
    ) -> Result<costs::CostReport, MemoryError> {
        let connection = self.lock()?;
        costs::build_cost_report(&connection, now_ms, window_days)
    }

    /// Fiabilité par agent (`agent_runs`) sur une fenêtre glissante.
    pub fn agent_reliability(
        &self,
        now_ms: i64,
        window_days: u32,
    ) -> Result<Vec<costs::AgentReliability>, MemoryError> {
        let connection = self.lock()?;
        costs::build_agent_reliability(&connection, now_ms, window_days)
    }
}
