//! Missions planifiées : exécution différée d'un plan validé.

use super::*;

const SELECT_MISSION: &str = "SELECT id, goal, repo, acceptance, verify_command, budget_usd,
    plan_json, critique_json, run_at, status, mission_id, error, created_at, updated_at
    FROM scheduled_missions";

fn map_scheduled(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScheduledMissionRecord> {
    Ok(ScheduledMissionRecord {
        id: row.get(0)?,
        goal: row.get(1)?,
        repo: row.get(2)?,
        acceptance: row.get(3)?,
        verify_command: row.get(4)?,
        budget_usd: row.get(5)?,
        plan_json: row.get(6)?,
        critique_json: row.get(7)?,
        run_at: row.get(8)?,
        status: row.get(9)?,
        mission_id: row.get(10)?,
        error: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

impl Db {
    #[allow(clippy::too_many_arguments)]
    pub fn create_scheduled_mission(
        &self,
        goal: &str,
        repo: &str,
        acceptance: &str,
        verify_command: Option<&str>,
        budget_usd: Option<f64>,
        plan_json: &str,
        critique_json: Option<&str>,
        run_at: i64,
    ) -> Result<ScheduledMissionRecord, MemoryError> {
        let goal = goal.trim();
        let repo = repo.trim();
        if goal.is_empty() || repo.is_empty() {
            return Err(MemoryError::Invalid(
                "objectif et dépôt requis pour planifier une mission".into(),
            ));
        }
        if plan_json.trim().is_empty() {
            return Err(MemoryError::Invalid("plan vide".into()));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO scheduled_missions
                (id, goal, repo, acceptance, verify_command, budget_usd, plan_json,
                 critique_json, run_at, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'pending', ?10, ?10)",
            params![
                id,
                goal,
                repo,
                acceptance.trim(),
                verify_command
                    .map(str::trim)
                    .filter(|value| !value.is_empty()),
                budget_usd.filter(|value| value.is_finite() && *value > 0.0),
                plan_json,
                critique_json,
                run_at,
                now
            ],
        )?;
        drop(connection);
        self.get_scheduled_mission(&id)?
            .ok_or_else(|| MemoryError::Invalid("mission planifiée introuvable".into()))
    }

    pub fn list_scheduled_missions(&self) -> Result<Vec<ScheduledMissionRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(&format!(
            "{SELECT_MISSION} ORDER BY CASE status WHEN 'pending' THEN 0 ELSE 1 END,
             run_at ASC, created_at DESC"
        ))?;
        let rows = statement.query_map([], map_scheduled)?;
        let mut missions = Vec::new();
        for row in rows {
            missions.push(row?);
        }
        Ok(missions)
    }

    pub fn get_scheduled_mission(
        &self,
        id: &str,
    ) -> Result<Option<ScheduledMissionRecord>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                &format!("{SELECT_MISSION} WHERE id = ?1"),
                [id],
                map_scheduled,
            )
            .optional()?)
    }

    pub fn cancel_scheduled_mission(
        &self,
        id: &str,
    ) -> Result<ScheduledMissionRecord, MemoryError> {
        let connection = self.lock()?;
        let changed = connection.execute(
            "UPDATE scheduled_missions SET status = 'canceled', updated_at = ?2
             WHERE id = ?1 AND status = 'pending'",
            params![id, now_ms()],
        )?;
        if changed == 0 {
            let exists: Option<String> = connection
                .query_row(
                    "SELECT status FROM scheduled_missions WHERE id = ?1",
                    [id],
                    |row| row.get(0),
                )
                .optional()?;
            return Err(MemoryError::Invalid(match exists {
                Some(status) => format!("mission planifiée déjà traitée ({status})"),
                None => format!("mission planifiée inconnue : {id}"),
            }));
        }
        drop(connection);
        self.get_scheduled_mission(id)?
            .ok_or_else(|| MemoryError::Invalid("mission planifiée introuvable".into()))
    }

    pub fn reschedule_scheduled_mission(
        &self,
        id: &str,
        run_at: i64,
    ) -> Result<ScheduledMissionRecord, MemoryError> {
        let connection = self.lock()?;
        let changed = connection.execute(
            "UPDATE scheduled_missions SET run_at = ?2, updated_at = ?3
             WHERE id = ?1 AND status = 'pending'",
            params![id, run_at, now_ms()],
        )?;
        if changed == 0 {
            return Err(MemoryError::Invalid(
                "seule une mission planifiée en attente peut être reportée".into(),
            ));
        }
        drop(connection);
        self.get_scheduled_mission(id)?
            .ok_or_else(|| MemoryError::Invalid("mission planifiée introuvable".into()))
    }

    pub fn due_scheduled_missions(
        &self,
        now: i64,
    ) -> Result<Vec<ScheduledMissionRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(&format!(
            "{SELECT_MISSION} WHERE status = 'pending' AND run_at <= ?1 ORDER BY run_at ASC"
        ))?;
        let rows = statement.query_map([now], map_scheduled)?;
        let mut missions = Vec::new();
        for row in rows {
            missions.push(row?);
        }
        Ok(missions)
    }

    pub fn mark_scheduled_mission_launched(
        &self,
        id: &str,
        mission_id: &str,
    ) -> Result<ScheduledMissionRecord, MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE scheduled_missions SET status = 'launched', mission_id = ?2, error = NULL,
                    updated_at = ?3 WHERE id = ?1",
            params![id, mission_id, now_ms()],
        )?;
        drop(connection);
        self.get_scheduled_mission(id)?
            .ok_or_else(|| MemoryError::Invalid("mission planifiée introuvable".into()))
    }

    pub fn mark_scheduled_mission_failed(
        &self,
        id: &str,
        error: &str,
    ) -> Result<ScheduledMissionRecord, MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE scheduled_missions SET status = 'failed', error = ?2, updated_at = ?3
             WHERE id = ?1",
            params![id, error, now_ms()],
        )?;
        drop(connection);
        self.get_scheduled_mission(id)?
            .ok_or_else(|| MemoryError::Invalid("mission planifiée introuvable".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduled_missions_lifecycle_and_due() {
        let db = Db::open_in_memory().expect("base");
        let record = db
            .create_scheduled_mission(
                "Corriger",
                "/repo/demo",
                "tests verts",
                Some("cargo test"),
                Some(2.5),
                r#"{"tasks":[]}"#,
                None,
                1_000,
            )
            .expect("création");
        assert_eq!(record.status, "pending");
        assert_eq!(record.budget_usd, Some(2.5));
        assert!(db.due_scheduled_missions(999).expect("dûes").is_empty());
        assert_eq!(db.due_scheduled_missions(1_000).expect("dûes").len(), 1);
        let rescheduled = db
            .reschedule_scheduled_mission(&record.id, 2_000)
            .expect("report");
        assert_eq!(rescheduled.run_at, 2_000);
        assert!(db.due_scheduled_missions(1_500).expect("dûes").is_empty());
        assert_eq!(db.due_scheduled_missions(2_000).expect("dûes").len(), 1);
        let launched = db
            .mark_scheduled_mission_launched(&record.id, "mission-1")
            .expect("lancée");
        assert_eq!(launched.status, "launched");
        assert_eq!(launched.mission_id.as_deref(), Some("mission-1"));
        assert!(db.cancel_scheduled_mission(&record.id).is_err());
        assert!(db.reschedule_scheduled_mission(&record.id, 3_000).is_err());

        let second = db
            .create_scheduled_mission("Autre", "/repo", "", None, None, "{}", None, 5_000)
            .expect("seconde");
        let canceled = db.cancel_scheduled_mission(&second.id).expect("annulation");
        assert_eq!(canceled.status, "canceled");
        assert!(db.due_scheduled_missions(5_000).expect("dûes").is_empty());
        let failed = db
            .create_scheduled_mission("Échec", "/repo", "", None, None, "{}", None, 1)
            .expect("troisième");
        let marked = db
            .mark_scheduled_mission_failed(&failed.id, "dépôt supprimé")
            .expect("échec");
        assert_eq!(marked.status, "failed");
        assert_eq!(marked.error.as_deref(), Some("dépôt supprimé"));
    }

    #[test]
    fn rejects_invalid_scheduled_inputs() {
        let db = Db::open_in_memory().expect("base");
        assert!(db
            .create_scheduled_mission("", "/repo", "", None, None, "{}", None, 1)
            .is_err());
        assert!(db
            .create_scheduled_mission("But", "", "", None, None, "{}", None, 1)
            .is_err());
        assert!(db
            .create_scheduled_mission("But", "/repo", "", None, None, "  ", None, 1)
            .is_err());
        assert!(db.cancel_scheduled_mission("inconnue").is_err());
    }
}
