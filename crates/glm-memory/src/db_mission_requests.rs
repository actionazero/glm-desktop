//! File des demandes de mission créées par l'API headless (`glm serve`).

use serde::{Deserialize, Serialize};

use super::*;

/// Demande de mission mise en file par un backend sans scheduler (glm serve).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionRequest {
    pub id: String,
    pub repo: String,
    pub goal: String,
    pub acceptance: String,
    pub verify_command: Option<String>,
    pub budget_usd: Option<f64>,
    /// `queued`, `accepted` ou `failed`.
    pub status: String,
    pub mission_id: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub processed_at: Option<i64>,
}

impl Db {
    /// Met une nouvelle demande de mission en file (`status = queued`).
    pub fn enqueue_mission_request(
        &self,
        repo: &str,
        goal: &str,
        acceptance: &str,
        verify_command: Option<&str>,
        budget_usd: Option<f64>,
    ) -> Result<MissionRequest, MemoryError> {
        let connection = self.lock()?;
        let id = uuid::Uuid::new_v4().to_string();
        let created_at = now_ms();
        connection.execute(
            "INSERT INTO mission_requests
                (id, repo, goal, acceptance, verify_command, budget_usd, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'queued', ?7)",
            params![
                id,
                repo,
                goal,
                acceptance,
                verify_command,
                budget_usd,
                created_at
            ],
        )?;
        Ok(MissionRequest {
            id,
            repo: repo.to_string(),
            goal: goal.to_string(),
            acceptance: acceptance.to_string(),
            verify_command: verify_command.map(str::to_string),
            budget_usd,
            status: "queued".to_string(),
            mission_id: None,
            error: None,
            created_at,
            processed_at: None,
        })
    }

    pub fn get_mission_request(&self, id: &str) -> Result<Option<MissionRequest>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, repo, goal, acceptance, verify_command, budget_usd, status,
                        mission_id, error, created_at, processed_at
                 FROM mission_requests WHERE id = ?1",
                [id],
                map_mission_request,
            )
            .optional()?)
    }

    /// Demandes encore en file, dans l'ordre d'arrivée.
    pub fn list_pending_mission_requests(
        &self,
        limit: u32,
    ) -> Result<Vec<MissionRequest>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, repo, goal, acceptance, verify_command, budget_usd, status,
                    mission_id, error, created_at, processed_at
             FROM mission_requests
             WHERE status = 'queued'
             ORDER BY created_at ASC, rowid ASC
             LIMIT ?1",
        )?;
        let rows = statement.query_map([limit.clamp(1, 100) as i64], map_mission_request)?;
        let mut requests = Vec::new();
        for row in rows {
            requests.push(row?);
        }
        Ok(requests)
    }

    /// Clôture une demande (`accepted` avec mission_id ou `failed` avec erreur).
    pub fn finish_mission_request(
        &self,
        id: &str,
        status: &str,
        mission_id: Option<&str>,
        error: Option<&str>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE mission_requests
             SET status = ?2, mission_id = ?3, error = ?4, processed_at = ?5
             WHERE id = ?1",
            params![id, status, mission_id, error, now_ms()],
        )?;
        Ok(())
    }
}

fn map_mission_request(row: &rusqlite::Row<'_>) -> rusqlite::Result<MissionRequest> {
    Ok(MissionRequest {
        id: row.get(0)?,
        repo: row.get(1)?,
        goal: row.get(2)?,
        acceptance: row.get(3)?,
        verify_command: row.get(4)?,
        budget_usd: row.get(5)?,
        status: row.get(6)?,
        mission_id: row.get(7)?,
        error: row.get(8)?,
        created_at: row.get(9)?,
        processed_at: row.get(10)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mission_requests_are_queued_processed_and_pruned_from_pending() {
        let db = Db::open_in_memory().expect("db");
        let first = db
            .enqueue_mission_request(
                "/repo/a",
                "Corriger",
                "tests verts",
                Some("cargo test"),
                Some(2.5),
            )
            .expect("enqueue");
        let second = db
            .enqueue_mission_request("/repo/b", "Documenter", "", None, None)
            .expect("enqueue 2");
        assert_eq!(first.status, "queued");
        let pending = db.list_pending_mission_requests(10).expect("pending");
        assert_eq!(pending.len(), 2);
        assert_eq!(pending[0].id, first.id);
        db.finish_mission_request(&first.id, "accepted", Some("mission-1"), None)
            .expect("accept");
        db.finish_mission_request(&second.id, "failed", None, Some("dépôt introuvable"))
            .expect("fail");
        assert!(db
            .list_pending_mission_requests(10)
            .expect("pending")
            .is_empty());
        let accepted = db
            .get_mission_request(&first.id)
            .expect("get")
            .expect("present");
        assert_eq!(accepted.status, "accepted");
        assert_eq!(accepted.mission_id.as_deref(), Some("mission-1"));
        assert!(accepted.processed_at.is_some());
        let failed = db
            .get_mission_request(&second.id)
            .expect("get")
            .expect("present");
        assert_eq!(failed.status, "failed");
        assert_eq!(failed.error.as_deref(), Some("dépôt introuvable"));
    }
}
