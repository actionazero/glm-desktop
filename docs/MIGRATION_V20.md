> **Document historique (archivé)** — ce plan décrit la migration **v19 → v20**
> livrée avec la v2.5.0. Le schéma courant est **v30** (`SCHEMA_VERSION = 30` :
> tâches de flotte DAG v25, cache d'embeddings scopé v26, sous-agents persistés
> v27, classe d'erreur des outils v28, résumés de sessions v29, embeddings et
> FTS5 des souvenirs, anti-injection, coûts flotte, replans et sources auto-RAG
> v30). Voir `crates/glm-memory/src/lib.rs` pour les migrations v21–v30.

# Plan de migration unique de la mission Botothèque + sous-agents spécialisés

État constaté au démarrage (2026-12-15, v2.4.1) : `SCHEMA_VERSION = 19`
(colonnes `provider_id`, `provider_name`, `model` sur `agent_runs`, livrées en
v2.4.0). La mission parle de « v18→v19 » ; la migration unique de toute la
mission est donc **v19 → v20**, planifiée ici AVANT le code et livrée en une
seule fois au Jalon 1 (v2.5.0), puis réutilisée telle quelle par le Jalon 2
(v2.6.0) sans deuxième migration.

## Schéma v20

### `bots` — colonnes ajoutées (idempotent : vérification `PRAGMA table_info`)

| Colonne | Type | Défaut | Rôle |
| --- | --- | --- | --- |
| `provider_id` | TEXT | NULL | Provider choisi pour le bot (`NULL` = provider actif) |
| `memory_enabled` | INTEGER | 1 | Mémoire du bot activée/désactivée (distincte de la mémoire utilisateur) |
| `temperature` | REAL | NULL | Paramètre de génération (défaut neutre) |
| `max_tokens` | INTEGER | NULL | Paramètre de génération (défaut neutre) |
| `top_p` | REAL | NULL | Paramètre de génération (défaut neutre) |
| `voice_id` | TEXT | NULL | Voix Piper assignée (`NULL` = voix globale) |
| `status` | TEXT | `'active'` | Statut du bot (`active`) |

Les colonnes existantes `model`, `tools` (JSON allowlist), `skills` (JSON
allowlist), `memory_scope`, `is_preset`, `persona`, `avatar_seed` sont
conservées. Convention d'allowlist : liste vide = tout autorisé ;
`["__none__"]` = rien ; sinon seuls les identifiants listés sont autorisés.

### `memories` — colonnes ajoutées

| Colonne | Type | Défaut | Rôle |
| --- | --- | --- | --- |
| `pinned` | INTEGER | 0 | Épinglage des faits mémorisés par les bots |
| `updated_at` | INTEGER | created_at | Édition d'un fait (backfill des lignes existantes) |

Aucune fusion avec `user_memories` (mémoire utilisateur M-user-memory).

### `subagent_templates` — table créée (Jalon 2, planifiée dès le Jalon 1)

```sql
CREATE TABLE IF NOT EXISTS subagent_templates (
    id             TEXT PRIMARY KEY,
    name           TEXT NOT NULL,
    description    TEXT NOT NULL DEFAULT '',
    system_prompt  TEXT NOT NULL,
    tools          TEXT NOT NULL DEFAULT '[]',
    max_iterations INTEGER NOT NULL DEFAULT 12,
    default_model  TEXT,
    icon           TEXT NOT NULL DEFAULT 'bot',
    is_preset      INTEGER NOT NULL DEFAULT 0,
    sort_order     INTEGER NOT NULL DEFAULT 0,
    created_at     INTEGER NOT NULL,
    updated_at     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_subagent_templates_order
    ON subagent_templates(is_preset DESC, sort_order, name COLLATE NOCASE);
```

## Idempotence et données

- Les `ALTER TABLE ADD COLUMN` sont conditionnels (`column_exists`).
- `CREATE TABLE/INDEX IF NOT EXISTS` ; backfill `updated_at` conditionnel.
- Les bots prédéfinis absents sont réinsérés (`INSERT OR IGNORE`) : 12 bots,
  sans jamais écraser une ligne existante modifiée par l'utilisateur.
- Aucun secret dans le schéma ni dans les exports (clés au trousseau).
- Test sur copie de la base réelle : version 20, données providers/sessions/
  messages/réglages conservées, migration rejouable sans erreur.

## Utilisation au Jalon 2 (v2.6.0)

La même migration v20 est réutilisée sans aucune migration supplémentaire :
`subagent_templates` stocke les 10 rôles prédéfinis (insérés par
`INSERT OR IGNORE`, donc sans écraser une personnalisation) et les templates
personnalisés créés dans l'interface. Le schéma reste en version 20 ; les tests
de migration idempotente et de persistance couvrent la présence des 10 rôles.
