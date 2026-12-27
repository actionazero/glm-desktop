//! Modèles de plans de mission réutilisables (aperçu édité).

use serde::{Deserialize, Serialize};

use super::*;

/// Modèle de plan sauvegardé depuis l'aperçu de mission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionTemplateRecord {
    pub id: String,
    pub name: String,
    pub goal: String,
    pub acceptance: String,
    pub requires_verification: bool,
    pub plan_json: String,
    pub critique_json: Option<String>,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub usage_count: i64,
    pub last_used_at: Option<i64>,
}

impl Db {
    #[allow(clippy::too_many_arguments)]
    pub fn save_mission_template(
        &self,
        name: &str,
        goal: &str,
        acceptance: &str,
        requires_verification: bool,
        plan_json: &str,
        critique_json: Option<&str>,
        tags: &[String],
    ) -> Result<MissionTemplateRecord, MemoryError> {
        let connection = self.lock()?;
        let id = uuid::Uuid::new_v4().to_string();
        let created_at = now_ms();
        let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT INTO mission_templates
                (id, name, goal, acceptance, requires_verification, plan_json, critique_json,
                 tags, created_at, updated_at, usage_count, last_used_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, 0, NULL)",
            params![
                id,
                name,
                goal,
                acceptance,
                requires_verification as i64,
                plan_json,
                critique_json,
                tags_json,
                created_at
            ],
        )?;
        Ok(MissionTemplateRecord {
            id,
            name: name.to_string(),
            goal: goal.to_string(),
            acceptance: acceptance.to_string(),
            requires_verification,
            plan_json: plan_json.to_string(),
            critique_json: critique_json.map(str::to_string),
            tags: tags.to_vec(),
            created_at,
            updated_at: created_at,
            usage_count: 0,
            last_used_at: None,
        })
    }

    pub fn list_mission_templates(&self) -> Result<Vec<MissionTemplateRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, goal, acceptance, requires_verification, plan_json,
                    critique_json, tags, created_at, updated_at, usage_count, last_used_at
             FROM mission_templates
             ORDER BY updated_at DESC, created_at DESC, rowid DESC",
        )?;
        let rows = statement.query_map([], map_mission_template)?;
        let mut templates = Vec::new();
        for row in rows {
            templates.push(row?);
        }
        Ok(templates)
    }

    pub fn get_mission_template(
        &self,
        id: &str,
    ) -> Result<Option<MissionTemplateRecord>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, goal, acceptance, requires_verification, plan_json,
                        critique_json, tags, created_at, updated_at, usage_count, last_used_at
                 FROM mission_templates WHERE id = ?1",
                [id],
                map_mission_template,
            )
            .optional()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_mission_template(
        &self,
        id: &str,
        name: &str,
        goal: &str,
        acceptance: &str,
        requires_verification: bool,
        plan_json: &str,
        critique_json: Option<&str>,
        tags: &[String],
    ) -> Result<Option<MissionTemplateRecord>, MemoryError> {
        let connection = self.lock()?;
        let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".into());
        let updated = connection.execute(
            "UPDATE mission_templates
             SET name = ?2, goal = ?3, acceptance = ?4, requires_verification = ?5,
                 plan_json = ?6, critique_json = ?7, tags = ?8, updated_at = ?9
             WHERE id = ?1",
            params![
                id,
                name,
                goal,
                acceptance,
                requires_verification as i64,
                plan_json,
                critique_json,
                tags_json,
                now_ms()
            ],
        )?;
        if updated == 0 {
            return Ok(None);
        }
        drop(connection);
        self.get_mission_template(id)
    }

    /// Incrémente le compteur d'utilisation et met à jour la dernière utilisation.
    pub fn mark_mission_template_used(
        &self,
        id: &str,
    ) -> Result<Option<MissionTemplateRecord>, MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE mission_templates
             SET usage_count = usage_count + 1, last_used_at = ?2
             WHERE id = ?1",
            params![id, now_ms()],
        )?;
        if updated == 0 {
            return Ok(None);
        }
        drop(connection);
        self.get_mission_template(id)
    }

    pub fn delete_mission_template(&self, id: &str) -> Result<bool, MemoryError> {
        let connection = self.lock()?;
        let removed = connection.execute("DELETE FROM mission_templates WHERE id = ?1", [id])?;
        Ok(removed > 0)
    }
}

fn map_mission_template(row: &rusqlite::Row<'_>) -> rusqlite::Result<MissionTemplateRecord> {
    Ok(MissionTemplateRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        goal: row.get(2)?,
        acceptance: row.get(3)?,
        requires_verification: row.get::<_, i64>(4)? != 0,
        plan_json: row.get(5)?,
        critique_json: row.get(6)?,
        tags: row
            .get::<_, String>(7)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
            .unwrap_or_default(),
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
        usage_count: row.get(10)?,
        last_used_at: row.get(11)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mission_templates_are_saved_updated_used_and_deleted() {
        let db = Db::open_in_memory().expect("db");
        let first = db
            .save_mission_template(
                "Correctif",
                "Corriger",
                "tests verts",
                true,
                "{\"tasks\":[]}",
                None,
                &["rust".to_string(), "bug".to_string()],
            )
            .expect("save");
        let second = db
            .save_mission_template(
                "Doc",
                "Documenter",
                "",
                false,
                "{\"tasks\":[]}",
                Some("{}"),
                &[],
            )
            .expect("save 2");
        let list = db.list_mission_templates().expect("list");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, second.id);
        assert_eq!(list[1].id, first.id);
        assert!(list[1].requires_verification);
        assert_eq!(list[1].tags, vec!["rust".to_string(), "bug".to_string()]);
        let renamed = db
            .update_mission_template(
                &first.id,
                "Correctif renommé",
                "Corriger",
                "tests verts",
                true,
                "{\"tasks\":[{\"id\":\"t1\"}]}",
                None,
                &["renomme".to_string()],
            )
            .expect("update")
            .expect("present");
        assert_eq!(renamed.name, "Correctif renommé");
        assert_eq!(renamed.tags, vec!["renomme".to_string()]);
        assert!(renamed.updated_at >= renamed.created_at);
        let used = db
            .mark_mission_template_used(&first.id)
            .expect("used")
            .expect("present");
        assert_eq!(used.usage_count, 1);
        assert!(used.last_used_at.is_some());
        assert!(db
            .update_mission_template("inconnu", "x", "x", "", false, "{}", None, &[])
            .expect("missing")
            .is_none());
        assert!(db
            .mark_mission_template_used("inconnu")
            .expect("missing use")
            .is_none());
        assert!(db.delete_mission_template(&first.id).expect("delete"));
        assert!(!db
            .delete_mission_template("inconnu")
            .expect("delete missing"));
        assert_eq!(db.list_mission_templates().expect("list").len(), 1);
    }
}
