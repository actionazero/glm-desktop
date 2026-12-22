//! Réglages et épingles de modèles.

use super::*;

impl Db {
    pub fn get_setting(&self, key: &str) -> Result<Option<String>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, now_ms()],
        )?;
        Ok(())
    }

    pub fn all_settings(&self) -> Result<std::collections::BTreeMap<String, String>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare("SELECT key, value FROM settings")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut settings = std::collections::BTreeMap::new();
        for row in rows {
            let (key, value) = row?;
            settings.insert(key, value);
        }
        Ok(settings)
    }

    pub fn toggle_model_pin(&self, provider_id: &str, model: &str) -> Result<bool, MemoryError> {
        let connection = self.lock()?;
        let deleted = connection.execute(
            "DELETE FROM model_pins WHERE provider_id = ?1 AND model = ?2",
            params![provider_id, model],
        )?;
        if deleted > 0 {
            return Ok(false);
        }
        connection.execute(
            "INSERT INTO model_pins (provider_id, model, created_at) VALUES (?1, ?2, ?3)",
            params![provider_id, model, now_ms()],
        )?;
        Ok(true)
    }

    pub fn list_model_pins(&self) -> Result<Vec<(String, String)>, MemoryError> {
        let connection = self.lock()?;
        let mut statement =
            connection.prepare("SELECT provider_id, model FROM model_pins ORDER BY created_at")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut pins = Vec::new();
        for row in rows {
            pins.push(row?);
        }
        Ok(pins)
    }
}
