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
    pub created_at: i64,
}

impl Db {
    pub fn save_mission_template(
        &self,
        name: &str,
        goal: &str,
        acceptance: &str,
        requires_verification: bool,
        plan_json: &str,
        critique_json: Option<&str>,
    ) -> Result<MissionTemplateRecord, MemoryError> {
        let connection = self.lock()?;
        let id = uuid::Uuid::new_v4().to_string();
        let created_at = now_ms();
        connection.execute(
            "INSERT INTO mission_templates
                (id, name, goal, acceptance, requires_verification, plan_json, critique_json,
                 created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                name,
                goal,
                acceptance,
                requires_verification as i64,
                plan_json,
                critique_json,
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
            created_at,
        })
    }

    pub fn list_mission_templates(&self) -> Result<Vec<MissionTemplateRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, goal, acceptance, requires_verification, plan_json,
                    critique_json, created_at
             FROM mission_templates
             ORDER BY created_at DESC, rowid DESC",
        )?;
        let rows = statement.query_map([], map_mission_template)?;
        let mut templates = Vec::new();
        for row in rows {
            templates.push(row?);
        }
        Ok(templates)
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
        created_at: row.get(7)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mission_templates_are_saved_listed_and_deleted() {
        let db = Db::open_in_memory().expect("db");
        let first = db
            .save_mission_template(
                "Correctif",
                "Corriger",
                "tests verts",
                true,
                "{\"tasks\":[]}",
                None,
            )
            .expect("save");
        let second = db
            .save_mission_template("Doc", "Documenter", "", false, "{\"tasks\":[]}", Some("{}"))
            .expect("save 2");
        let list = db.list_mission_templates().expect("list");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, second.id);
        assert_eq!(list[1].id, first.id);
        assert!(list[1].requires_verification);
        assert!(db.delete_mission_template(&first.id).expect("delete"));
        assert!(!db
            .delete_mission_template("inconnu")
            .expect("delete missing"));
        assert_eq!(db.list_mission_templates().expect("list").len(), 1);
    }
}
