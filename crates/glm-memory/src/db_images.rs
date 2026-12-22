//! Galerie et jobs d'images.

use super::*;

impl Db {
    /// Enregistre une image générée (métadonnées seulement, pas de secret).
    #[allow(clippy::too_many_arguments)]
    pub fn insert_image(
        &self,
        path: &str,
        prompt: &str,
        provider: &str,
        model: &str,
        width: u32,
        height: u32,
        bytes: u64,
    ) -> Result<GalleryImage, MemoryError> {
        self.insert_image_with_metadata(
            path, prompt, provider, model, width, height, bytes, None, None, None, None, None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_image_with_metadata(
        &self,
        path: &str,
        prompt: &str,
        provider: &str,
        model: &str,
        width: u32,
        height: u32,
        bytes: u64,
        preset_id: Option<&str>,
        platform: Option<&str>,
        prompt_used: Option<&str>,
        source_image_id: Option<&str>,
        group_id: Option<&str>,
    ) -> Result<GalleryImage, MemoryError> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO images
                (id, path, prompt, provider, model, width, height, bytes, favorite, created_at,
                 preset_id, platform, prompt_used, source_image_id, group_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(path) DO UPDATE SET
                prompt = excluded.prompt,
                provider = excluded.provider,
                model = excluded.model,
                width = excluded.width,
                height = excluded.height,
                bytes = excluded.bytes,
                preset_id = excluded.preset_id,
                platform = excluded.platform,
                prompt_used = excluded.prompt_used,
                source_image_id = excluded.source_image_id,
                group_id = excluded.group_id",
            params![
                id,
                path,
                prompt,
                provider,
                model,
                width as i64,
                height as i64,
                bytes as i64,
                now,
                preset_id,
                platform,
                prompt_used,
                source_image_id,
                group_id
            ],
        )?;
        connection
            .query_row(
                &format!("SELECT {IMAGE_COLUMNS} FROM images WHERE path = ?1"),
                [path],
                map_image,
            )
            .map_err(Into::into)
    }

    pub fn list_images(&self, provider: Option<&str>) -> Result<Vec<GalleryImage>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {IMAGE_COLUMNS} FROM images
             WHERE (?1 IS NULL OR provider = ?1)
             ORDER BY favorite DESC, created_at DESC, rowid DESC"
        ))?;
        let rows = statement.query_map([provider], map_image)?;
        let mut images = Vec::new();
        for row in rows {
            images.push(row?);
        }
        Ok(images)
    }

    pub fn get_image(&self, id: &str) -> Result<Option<GalleryImage>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {IMAGE_COLUMNS} FROM images WHERE id = ?1"),
                [id],
                map_image,
            )
            .optional()?)
    }

    pub fn image_by_path(&self, path: &str) -> Result<Option<GalleryImage>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {IMAGE_COLUMNS} FROM images WHERE path = ?1"),
                [path],
                map_image,
            )
            .optional()?)
    }

    pub fn delete_image(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM images WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn set_image_favorite(&self, id: &str, favorite: bool) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE images SET favorite = ?2 WHERE id = ?1",
            params![id, favorite as i64],
        )?;
        Ok(())
    }

    // ---- Jobs de déclinaison d'images ----------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn create_image_job(
        &self,
        source_image_id: Option<&str>,
        prompt: &str,
        chat_provider_id: Option<&str>,
        chat_model: Option<&str>,
        items: &[NewImageJobItem],
    ) -> Result<(ImageJob, Vec<ImageJobItem>), MemoryError> {
        if items.is_empty() {
            return Err(MemoryError::Invalid(
                "un job de déclinaison exige au moins un preset".into(),
            ));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let group_id = id.clone();
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO image_jobs
                (id, kind, status, source_image_id, prompt, group_id, total, completed,
                 chat_provider_id, chat_model, created_at, updated_at)
             VALUES (?1, 'derivation', 'queued', ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8, ?8)",
            params![
                id,
                source_image_id,
                prompt.trim(),
                group_id,
                items.len() as i64,
                chat_provider_id,
                chat_model,
                now
            ],
        )?;
        for (position, item) in items.iter().enumerate() {
            let item_id = uuid::Uuid::new_v4().to_string();
            transaction.execute(
                "INSERT INTO image_job_items
                    (id, job_id, preset_id, platform, strategy, width, height, anchor,
                     status, position, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'queued', ?9, ?10, ?10)",
                params![
                    item_id,
                    id,
                    item.preset_id,
                    item.platform,
                    item.strategy,
                    item.width as i64,
                    item.height as i64,
                    item.anchor,
                    position as i64,
                    now
                ],
            )?;
        }
        transaction.commit()?;
        drop(connection);
        let job = self
            .get_image_job(&id)?
            .ok_or_else(|| MemoryError::Invalid("job d'images introuvable".into()))?;
        let items = self.list_image_job_items(&id)?;
        Ok((job, items))
    }

    pub fn get_image_job(&self, id: &str) -> Result<Option<ImageJob>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, kind, status, source_image_id, prompt, group_id, total, completed,
                        error, chat_provider_id, chat_model, created_at, updated_at, finished_at
                 FROM image_jobs WHERE id = ?1",
                [id],
                map_image_job,
            )
            .optional()?)
    }

    pub fn list_image_jobs(&self) -> Result<Vec<ImageJob>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, kind, status, source_image_id, prompt, group_id, total, completed,
                    error, chat_provider_id, chat_model, created_at, updated_at, finished_at
             FROM image_jobs ORDER BY created_at DESC, id DESC LIMIT 50",
        )?;
        let rows = statement.query_map([], map_image_job)?;
        let mut jobs = Vec::new();
        for row in rows {
            jobs.push(row?);
        }
        Ok(jobs)
    }

    pub fn list_image_job_items(&self, job_id: &str) -> Result<Vec<ImageJobItem>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, job_id, preset_id, platform, strategy, width, height, anchor,
                    prompt_used, status, image_id, error, position, created_at, updated_at,
                    finished_at
             FROM image_job_items WHERE job_id = ?1 ORDER BY position ASC, id ASC",
        )?;
        let rows = statement.query_map([job_id], map_image_job_item)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn get_image_job_item(&self, id: &str) -> Result<Option<ImageJobItem>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, job_id, preset_id, platform, strategy, width, height, anchor,
                        prompt_used, status, image_id, error, position, created_at, updated_at,
                        finished_at
                 FROM image_job_items WHERE id = ?1",
                [id],
                map_image_job_item,
            )
            .optional()?)
    }

    pub fn set_image_job_status(
        &self,
        id: &str,
        status: &str,
        error: Option<&str>,
    ) -> Result<(), MemoryError> {
        if !matches!(
            status,
            "queued" | "running" | "done" | "failed" | "canceled" | "interrupted"
        ) {
            return Err(MemoryError::Invalid(format!(
                "statut de job inconnu : {status}"
            )));
        }
        let now = now_ms();
        let finished = matches!(status, "done" | "failed" | "canceled" | "interrupted");
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE image_jobs
             SET status = ?2, error = ?3, updated_at = ?4,
                 finished_at = CASE WHEN ?5 = 1 THEN ?4 ELSE finished_at END
             WHERE id = ?1",
            params![id, status, error, now, finished as i64],
        )?;
        if updated == 0 {
            return Err(MemoryError::Invalid("job d'images introuvable".into()));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_image_job_item_status(
        &self,
        item_id: &str,
        status: &str,
        image_id: Option<&str>,
        error: Option<&str>,
        prompt_used: Option<&str>,
    ) -> Result<(), MemoryError> {
        if !matches!(
            status,
            "queued" | "running" | "done" | "failed" | "canceled" | "interrupted"
        ) {
            return Err(MemoryError::Invalid(format!(
                "statut d'élément inconnu : {status}"
            )));
        }
        let now = now_ms();
        let finished = matches!(status, "done" | "failed" | "canceled" | "interrupted");
        let connection = self.lock()?;
        let job_id: Option<String> = connection
            .query_row(
                "SELECT job_id FROM image_job_items WHERE id = ?1",
                [item_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(job_id) = job_id else {
            return Err(MemoryError::Invalid("élément de job introuvable".into()));
        };
        connection.execute(
            "UPDATE image_job_items
             SET status = ?2, image_id = COALESCE(?3, image_id), error = ?4,
                 prompt_used = COALESCE(?5, prompt_used), updated_at = ?6,
                 finished_at = CASE WHEN ?7 = 1 THEN ?6 ELSE finished_at END
             WHERE id = ?1",
            params![
                item_id,
                status,
                image_id,
                error,
                prompt_used,
                now,
                finished as i64
            ],
        )?;
        let completed: i64 = connection.query_row(
            "SELECT COUNT(*) FROM image_job_items WHERE job_id = ?1 AND status = 'done'",
            [&job_id],
            |row| row.get(0),
        )?;
        connection.execute(
            "UPDATE image_jobs SET completed = ?2, updated_at = ?3 WHERE id = ?1",
            params![job_id, completed, now],
        )?;
        Ok(())
    }

    /// Annule globalement un job et tous ses éléments encore en attente.
    pub fn cancel_image_job(&self, id: &str) -> Result<(), MemoryError> {
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let updated = transaction.execute(
            "UPDATE image_jobs
             SET status = 'canceled', error = 'annulé', updated_at = ?2, finished_at = ?2
             WHERE id = ?1 AND status NOT IN ('done', 'failed', 'canceled')",
            params![id, now],
        )?;
        if updated == 0 {
            let exists: Option<String> = transaction
                .query_row("SELECT status FROM image_jobs WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .optional()?;
            return match exists {
                None => Err(MemoryError::Invalid("job d'images introuvable".into())),
                Some(_) => Ok(()),
            };
        }
        transaction.execute(
            "UPDATE image_job_items
             SET status = 'canceled', error = 'annulé', updated_at = ?2, finished_at = ?2
             WHERE job_id = ?1 AND status NOT IN ('done', 'failed', 'canceled')",
            params![id, now],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Au redémarrage, marque les jobs et éléments `running` comme interrompus.
    pub fn mark_running_image_jobs_interrupted(&self) -> Result<usize, MemoryError> {
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let count = transaction.execute(
            "UPDATE image_jobs
             SET status = 'interrupted', error = 'interrompu au redémarrage',
                 updated_at = ?1, finished_at = ?1
             WHERE status = 'running'",
            [now],
        )?;
        transaction.execute(
            "UPDATE image_job_items
             SET status = 'interrupted', error = 'interrompu au redémarrage',
                 updated_at = ?1, finished_at = ?1
             WHERE status = 'running'",
            [now],
        )?;
        transaction.commit()?;
        Ok(count)
    }

    pub fn list_active_image_job_ids(&self) -> Result<Vec<String>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id FROM image_jobs WHERE status IN ('queued', 'running', 'interrupted')
             ORDER BY created_at ASC, id ASC",
        )?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        Ok(ids)
    }

    // ---- Profils de sous-agents (M13) ----------------------------------
}
