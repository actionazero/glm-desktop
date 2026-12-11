# Architecture

## Vue d'ensemble

Monorepo pnpm + Cargo. L'UI ne parle jamais directement au réseau ni aux fichiers :
elle passe par des **commandes Tauri** et reçoit des **événements** streamés.

```
UI React → commande Tauri → glm-core
  → routeur (local Ollama / cloud opt-in / agent externe)
  → assemblage prompt (persona + mémoire RAG + outils + skills)
  → glm-llm  ou  glm-agents (adaptateur CLI)
  → événements streamés (token, tool_use, file_change, cost, status)
  → UI (append-only, sans re-render global)
```

La boucle d'outils est bornée à **8 itérations** par message. Tout est persisté :
sessions, traces, coûts, tokens, diffs.

## Crates Rust

| Crate | Rôle | Jalon |
|---|---|---|
| `glm-core` | Domaine : bots, sessions, messages, routage, chemins de données | M0 |
| `glm-llm` | Providers (Ollama, OpenAI-compatible, Anthropic, Google), streaming, tool-calling normalisé | M1 |
| `glm-agents` | Adaptateurs de CLIs, flotte, worktrees git isolés | M4 |
| `glm-mcp` | Client MCP stdio + serveur MCP intégré (`--mcp`) | M3 |
| `glm-memory` | SQLite (WAL), FTS5, bots, mémoire, RAG | M1–M2 |
| `glm-voice` | STT (whisper-cli / commande) et TTS (Piper) — adaptateurs | M5 |
| `glm-tools` | Outils sandboxés via `bwrap` (primitives) | M2 |
| `glm-avatars` | Générateur procédural de Dots, export PNG/SVG | M2 (rendu UI) |
| `glm-cli` | Binaire `glm` : diagnostic et benchmark | M6 |

`apps/desktop/src-tauri` est le seul binaire graphique. Il expose les commandes
Tauri et délègue au domaine.

## Données

Tout vit dans `~/.local/share/glm-desktop/` (respect de `XDG_DATA_HOME`) :

```
glm-desktop/
├── glm.db              # SQLite (WAL, FTS5, bots, mémoire)
├── skills/<nom>/SKILL.md
├── glm.db              # + bots, mémoires, MCP, pièces jointes
├── bots/               # packs importés
├── artifacts/          # exports locaux
└── logs/               # journal d'audit local
```

Aucun secret dans SQLite : keyring Secret Service, sinon vault `age` chiffré.

## IPC

- Commandes : `invoke("app_info")` au démarrage (M0) ; chat, bots, flotte ensuite.
- Événements (constantes dans `packages/shared/src/index.ts`) :
  `chat://token`, `chat://thinking`, `chat://done`, `chat://error`,
  `fleet://update`, `agent://status`.
- Commandes M1 : `list_sessions`, `create_session`, `rename_session`,
  `delete_session`, `list_messages`, `branch_session`, `send_message`,
  `stop_generation`, `regenerate`, `edit_message`, `ollama_models`,
  `export_session`, `list_bots`, `create_bot`, `update_bot`, `delete_bot`,
  `set_session_bot`, `list_memories`, `add_memory`, `delete_memory`,
  `search_memories`, `search_messages`, `hardware_info`, `list_skills`,
  `create_skill`, `delete_skill`, `web_search`, `web_fetch`, `list_mcp_servers`,
  `connect_mcp_server`, `disconnect_mcp_server`, `call_mcp_tool`,
  `save_mcp_server`, `delete_mcp_server`, `ingest_attachment`,
  `list_attachments`, `delete_attachment`, `attachment_text`, `detect_agents`,
  `start_fleet`, `list_agent_runs`, `get_agent_run`, `stop_agent_run`,
  `delete_agent_run`, `paste_clipboard_image`, `save_text_file`, `voice_status`,
  `dictate`, `speak`, `list_providers`, `save_provider`, `delete_provider`,
  `test_provider`, `list_provider_models`, `list_all_models`, `get_settings`,
  `set_setting`, `db_stats`, `run_doctor`, `run_benchmark`, `export_data`,
  `purge_attachments`, `cleanup_fleet_worktrees`.
- Streaming : channels Tauri, append-only côté UI (pas de re-render global).

## Démarrage

1. `main.rs` → `glm_desktop_lib::run()`.
2. Tauri force `GDK_BACKEND=wayland` si `WAYLAND_DISPLAY` est présent et que
   l'utilisateur n'a rien imposé.
3. La fenêtre charge l'UI Vite (dev) ou `dist/` (production).
4. L'UI applique le thème persistant, appelle `app_info`, affiche le shell.

## Sécurité

- Sandbox `bwrap` pour tout outil exécutant du code ; réseau coupé sauf outil web.
- Chemins hors du répertoire personnel interdits par défaut.
- Permissions par bot (allowlist d'outils) ; shell/web/fichiers derrière approbation.
- Agents CLI confinés au dépôt choisi ; confirmation avant le premier appel d'un
  serveur MCP.
