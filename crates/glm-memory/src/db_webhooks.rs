//! Journal des livraisons webhook locales.

use serde::{Deserialize, Serialize};

use super::*;

/// Résultat d'une requête HTTP reçue par le serveur webhook local.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookDelivery {
    pub id: i64,
    pub automation_id: String,
    pub status_code: u16,
    pub ok: bool,
    pub run_id: Option<String>,
    pub error: Option<String>,
    pub duration_ms: i64,
    pub payload_bytes: i64,
    /// Payload JSON assaini et borné (absent pour les requêtes rejetées avant lecture).
    #[serde(default)]
    pub payload: Option<String>,
    /// Motif d'ignorance par condition de déclenchement (`None` si traité).
    #[serde(default)]
    pub skipped_reason: Option<String>,
    pub created_at: i64,
}

const WEBHOOK_DELIVERIES_KEEP: i64 = 200;

impl Db {
    /// Enregistre une livraison webhook et conserve les 200 dernières par
    /// automatisation.
    #[allow(clippy::too_many_arguments)]
    pub fn record_webhook_delivery(
        &self,
        automation_id: &str,
        status_code: u16,
        ok: bool,
        run_id: Option<&str>,
        error: Option<&str>,
        duration_ms: i64,
        payload_bytes: i64,
        payload: Option<&str>,
        skipped_reason: Option<&str>,
    ) -> Result<WebhookDelivery, MemoryError> {
        let connection = self.lock()?;
        let created_at = now_ms();
        let error = error.map(glm_core::secrets::redact_sensitive);
        connection.execute(
            "INSERT INTO webhook_deliveries
                (automation_id, status_code, ok, run_id, error, duration_ms, payload_bytes, payload, skipped_reason, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                automation_id,
                status_code as i64,
                if ok { 1i64 } else { 0i64 },
                run_id,
                error,
                duration_ms.max(0),
                payload_bytes.max(0),
                payload.map(glm_core::secrets::redact_sensitive),
                skipped_reason,
                created_at
            ],
        )?;
        let id = connection.last_insert_rowid();
        connection.execute(
            "DELETE FROM webhook_deliveries WHERE automation_id = ?1 AND id NOT IN (
                SELECT id FROM webhook_deliveries WHERE automation_id = ?1
                ORDER BY created_at DESC, id DESC LIMIT ?2
             )",
            params![automation_id, WEBHOOK_DELIVERIES_KEEP],
        )?;
        Ok(WebhookDelivery {
            id,
            automation_id: automation_id.to_string(),
            status_code,
            ok,
            run_id: run_id.map(str::to_string),
            error,
            duration_ms: duration_ms.max(0),
            payload_bytes: payload_bytes.max(0),
            payload: payload.map(glm_core::secrets::redact_sensitive),
            skipped_reason: skipped_reason.map(str::to_string),
            created_at,
        })
    }

    /// Récupère une livraison webhook par identifiant.
    pub fn get_webhook_delivery(&self, id: i64) -> Result<Option<WebhookDelivery>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, automation_id, status_code, ok, run_id, error, duration_ms, payload_bytes, payload, skipped_reason, created_at
                 FROM webhook_deliveries WHERE id = ?1",
                [id],
                |row| {
                    Ok(WebhookDelivery {
                        id: row.get(0)?,
                        automation_id: row.get(1)?,
                        status_code: row.get::<_, i64>(2)? as u16,
                        ok: row.get::<_, i64>(3)? != 0,
                        run_id: row.get(4)?,
                        error: row.get(5)?,
                        duration_ms: row.get(6)?,
                        payload_bytes: row.get(7)?,
                        payload: row.get(8)?,
                        skipped_reason: row.get(9)?,
                        created_at: row.get(10)?,
                    })
                },
            )
            .optional()?)
    }

    /// Dernières livraisons webhook d'une automatisation, plus récentes d'abord.
    pub fn list_webhook_deliveries(
        &self,
        automation_id: &str,
        limit: u32,
    ) -> Result<Vec<WebhookDelivery>, MemoryError> {
        self.list_webhook_deliveries_filtered(automation_id, limit, None, None)
    }

    /// Livraisons filtrées par succès/échec et date minimale (`since_ms`).
    pub fn list_webhook_deliveries_filtered(
        &self,
        automation_id: &str,
        limit: u32,
        ok: Option<bool>,
        since_ms: Option<i64>,
    ) -> Result<Vec<WebhookDelivery>, MemoryError> {
        let connection = self.lock()?;
        let ok_value = ok.map(|value| if value { 1i64 } else { 0i64 });
        let mut statement = connection.prepare(
            "SELECT id, automation_id, status_code, ok, run_id, error, duration_ms, payload_bytes, payload, skipped_reason, created_at
             FROM webhook_deliveries
             WHERE automation_id = ?1
               AND (?3 IS NULL OR ok = ?3)
               AND (?4 IS NULL OR created_at >= ?4)
             ORDER BY created_at DESC, id DESC
             LIMIT ?2",
        )?;
        let rows = statement.query_map(
            params![
                automation_id,
                limit.clamp(1, 200) as i64,
                ok_value,
                since_ms
            ],
            |row| {
                Ok(WebhookDelivery {
                    id: row.get(0)?,
                    automation_id: row.get(1)?,
                    status_code: row.get::<_, i64>(2)? as u16,
                    ok: row.get::<_, i64>(3)? != 0,
                    run_id: row.get(4)?,
                    error: row.get(5)?,
                    duration_ms: row.get(6)?,
                    payload_bytes: row.get(7)?,
                    payload: row.get(8)?,
                    skipped_reason: row.get(9)?,
                    created_at: row.get(10)?,
                })
            },
        )?;
        let mut deliveries = Vec::new();
        for row in rows {
            deliveries.push(row?);
        }
        Ok(deliveries)
    }

    /// Purge les livraisons d'une automatisation avant `before_ms` (ou toutes
    /// si `None`).
    pub fn prune_webhook_deliveries(
        &self,
        automation_id: &str,
        before_ms: Option<i64>,
    ) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let removed = match before_ms {
            Some(cutoff) => connection.execute(
                "DELETE FROM webhook_deliveries WHERE automation_id = ?1 AND created_at < ?2",
                params![automation_id, cutoff],
            )?,
            None => connection.execute(
                "DELETE FROM webhook_deliveries WHERE automation_id = ?1",
                [automation_id],
            )?,
        };
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webhook_deliveries_are_recorded_pruned_and_redacted() {
        let db = Db::open_in_memory().expect("db");
        let first = db
            .record_webhook_delivery(
                "auto-1",
                202,
                true,
                Some("run-1"),
                None,
                12,
                42,
                Some("{\"event\":\"push\"}"),
                None,
            )
            .expect("delivery");
        assert_eq!(first.status_code, 202);
        assert!(first.ok);
        let failed = db
            .record_webhook_delivery(
                "auto-1",
                401,
                false,
                None,
                Some("jeton sk-secret-1234567890 invalide"),
                3,
                10,
                None,
                None,
            )
            .expect("failed");
        assert!(!failed.ok);
        assert!(!failed
            .error
            .as_deref()
            .unwrap_or("")
            .contains("sk-secret-1234567890"));
        db.record_webhook_delivery("auto-2", 202, true, Some("run-2"), None, 5, 1, None, None)
            .expect("autre");
        let list = db.list_webhook_deliveries("auto-1", 10).expect("liste");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].status_code, 401);
        assert_eq!(list[1].run_id.as_deref(), Some("run-1"));
        assert_eq!(list[1].payload.as_deref(), Some("{\"event\":\"push\"}"));
        let fetched = db
            .get_webhook_delivery(list[1].id)
            .expect("get")
            .expect("present");
        assert_eq!(fetched.payload.as_deref(), Some("{\"event\":\"push\"}"));
        for index in 0..210 {
            db.record_webhook_delivery(
                "auto-1",
                202,
                true,
                Some(&format!("r{index}")),
                None,
                1,
                1,
                None,
                None,
            )
            .expect("rafale");
        }
        let list = db.list_webhook_deliveries("auto-1", 500).expect("liste");
        assert_eq!(list.len(), 200);
        assert_eq!(
            db.list_webhook_deliveries("auto-2", 10)
                .expect("autre")
                .len(),
            1
        );
        // Filtres succès/échec et date, puis purge ciblée.
        db.record_webhook_delivery(
            "auto-1",
            500,
            false,
            None,
            Some("panne test"),
            2,
            1,
            Some("{\"event\":\"fail\"}"),
            None,
        )
        .expect("échec");
        let ok_only = db
            .list_webhook_deliveries_filtered("auto-1", 200, Some(true), None)
            .expect("ok");
        assert!(ok_only.iter().all(|delivery| delivery.ok));
        let errors = db
            .list_webhook_deliveries_filtered("auto-1", 200, Some(false), None)
            .expect("errors");
        assert!(!errors.is_empty());
        let future = now_ms() + 60_000;
        assert!(db
            .list_webhook_deliveries_filtered("auto-1", 200, None, Some(future))
            .expect("future")
            .is_empty());
        let removed = db
            .prune_webhook_deliveries("auto-1", Some(future))
            .expect("prune");
        assert_eq!(removed, 200);
        assert!(db
            .list_webhook_deliveries("auto-1", 10)
            .expect("empty")
            .is_empty());
        assert_eq!(
            db.list_webhook_deliveries("auto-2", 10)
                .expect("autre conservé")
                .len(),
            1
        );
    }
}
