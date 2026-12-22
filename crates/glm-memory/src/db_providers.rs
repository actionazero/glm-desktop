//! Providers et modèles.

use super::*;

impl Db {
    pub fn list_providers(&self) -> Result<Vec<Provider>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, protocol, base_url, enabled, is_builtin, created_at, updated_at
             FROM providers ORDER BY is_builtin DESC, created_at ASC, name ASC",
        )?;
        let rows = statement.query_map([], map_provider)?;
        let mut providers = Vec::new();
        for row in rows {
            providers.push(row?);
        }
        Ok(providers)
    }

    pub fn get_provider(&self, id: &str) -> Result<Option<Provider>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, protocol, base_url, enabled, is_builtin, created_at, updated_at
                 FROM providers WHERE id = ?1",
                [id],
                map_provider,
            )
            .optional()?)
    }

    pub fn require_provider(&self, id: &str) -> Result<Provider, MemoryError> {
        self.get_provider(id)?
            .ok_or_else(|| MemoryError::ProviderNotFound(id.to_string()))
    }

    /// Crée un nouveau provider sans jamais modifier une ligne existante.
    ///
    /// `suggested_id` est un identifiant stable facultatif (catalogue) ; s'il
    /// est déjà pris (ou vide), un identifiant unique est généré. L'insertion
    /// est pure : aucun `ON CONFLICT DO UPDATE`.
    pub fn create_provider(
        &self,
        suggested_id: Option<&str>,
        name: &str,
        protocol: &str,
        base_url: &str,
        enabled: bool,
    ) -> Result<Provider, MemoryError> {
        let name = name.trim();
        let base_url = base_url.trim();
        if name.is_empty() || base_url.is_empty() {
            return Err(MemoryError::Invalid("nom ou URL vide".into()));
        }
        let connection = self.lock()?;
        let base = suggested_id
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let mut id = base.clone();
        while provider_id_exists(&connection, &id)? {
            let suffix = uuid::Uuid::new_v4().simple().to_string();
            id = format!("{base}-{}", &suffix[..8]);
        }
        let now = now_ms();
        connection.execute(
            "INSERT INTO providers (id, name, protocol, base_url, enabled, is_builtin, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?6)",
            params![id, name, protocol, base_url, if enabled { 1 } else { 0 }, now],
        )?;
        drop(connection);
        self.require_provider(&id)
    }

    /// Met à jour un provider existant en conservant son identifiant et sa
    /// date de création. Refuse un identifiant inconnu (pas d'upsert caché).
    pub fn update_provider(
        &self,
        id: &str,
        name: &str,
        protocol: &str,
        base_url: &str,
        enabled: bool,
    ) -> Result<Provider, MemoryError> {
        let name = name.trim();
        let base_url = base_url.trim();
        if name.is_empty() || base_url.is_empty() {
            return Err(MemoryError::Invalid("nom ou URL vide".into()));
        }
        let now = now_ms();
        let connection = self.lock()?;
        let changed = connection.execute(
            "UPDATE providers
             SET name = ?2, protocol = ?3, base_url = ?4, enabled = ?5, updated_at = ?6
             WHERE id = ?1",
            params![
                id,
                name,
                protocol,
                base_url,
                if enabled { 1 } else { 0 },
                now
            ],
        )?;
        drop(connection);
        if changed == 0 {
            return Err(MemoryError::ProviderNotFound(id.to_string()));
        }
        self.require_provider(id)
    }

    /// Compatibilité interne (tests, CLI) : création si `id` est absent ou
    /// inconnu, mise à jour ciblée sinon. Le flux « Ajouter » de l'UI passe
    /// exclusivement par [`Db::create_provider`].
    pub fn save_provider(
        &self,
        id: Option<&str>,
        name: &str,
        protocol: &str,
        base_url: &str,
        enabled: bool,
    ) -> Result<Provider, MemoryError> {
        match id {
            Some(id) if self.get_provider(id)?.is_some() => {
                self.update_provider(id, name, protocol, base_url, enabled)
            }
            _ => self.create_provider(id, name, protocol, base_url, enabled),
        }
    }

    pub fn delete_provider(&self, id: &str) -> Result<(), MemoryError> {
        let provider = self.require_provider(id)?;
        if provider.is_builtin {
            return Err(MemoryError::Invalid(
                "le provider local intégré ne peut pas être supprimé".into(),
            ));
        }
        let connection = self.lock()?;
        connection.execute("DELETE FROM providers WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Réglages -------------------------------------------------------
}
