# GLM Desktop

**Local-first, private-by-default AI workspace for Linux (Omarchy, BigLinux / KDE Plasma).**

[🇫🇷 Français](README.md) · [Website (EN)](https://actionazero.github.io/glm-desktop/index.en.html) · [Site FR](https://actionazero.github.io/glm-desktop/) · [Latest release](https://github.com/actionazero/glm-desktop/releases/latest) · [PDF manual (FR)](docs/GLM-Desktop-Mode-d-emploi-complet.pdf)

GLM Desktop is an MIT-licensed Linux desktop application built with **Tauri 2, Rust and React 19**.
It goes beyond chat: persistent missions, a fleet of headless CLI agents, supervised approvals,
local model VRAM tiers and a signed supply chain.

## What's new in 2.48.0 — Fast Core IV

- **Broader safe parallelism**: read-only MCP tools (`readOnlyHint`), read-only connectors, `ocr`,
  `http_request` and `list_processes` can run concurrently; mutations, shell and approvals stay serial.
- **Extended read caches**: `read_file_range`/`count_lines` share the mtime/size file cache;
  `list_files`, `find_file`, `directory_tree`, `git_log` and `code_search` are cached with short TTL and
  mutation invalidation.
- **Single-flight embeddings and model cache**: concurrent memory/RAG searches on the same query share one
  embedding computation; provider model lists are cached 5 minutes; recently used providers are prewarmed
  at startup.
- **Lower fixed cost per turn**: compacted core tool descriptions and agentic prompt; protocol-specific
  tool schemas are pre-serialized once per tool selection.
- **Off-thread SQLite writes**: streaming persistence, tool-call inserts and performance metrics run via
  blocking workers; final persistence is awaited before `done`.
- **Streaming and cache tuning**: grouped `thinking` deltas, cursor-based `LineBuffer` without per-line
  buffer shifting, adaptive Anthropic cache anchors (previous tool result + latest message) and optional
  1-hour cache TTL (`GLM_ANTHROPIC_CACHE_TTL=1h`).
- **Actionable A/B telemetry**: provider cache hit rate per turn, one-click “Replay A/B” of the last user
  task in the same session/model, visual regression/improvement highlighting, and JSON/CSV exports
  including deltas and cache rates.

### 2.47.0 — Fast Core III

- **Full Task Engine / subagent parity**: segmented parallel safe reads and grouped approvals now also apply
  to autonomous code tasks, with workspace-session scope disabled for shell, deletions and secrets.
- **HTTP/2 and connection prewarming**: the shared HTTP client negotiates HTTP/2 over ALPN (multiplexing,
  HPACK, adaptive windows, keep-alive pings); selecting a model prewarms the provider TLS/pool in the
  background with a 30-second debounce.
- **Zero hidden cache costs**: MCP and connector tool caches use generation counters instead of cloning
  tools or querying the keyring; provider fingerprints only read the settings relevant to their protocol;
  the summary fingerprint is checked before cloning old messages; short-lived per-query memory/RAG caches.
- **Faster streaming path**: SSE/NDJSON parsers use a reusable byte `LineBuffer` instead of decoding each
  whole chunk, and context token counts are maintained incrementally across tool turns.
- **Intent-based tool preselect**: the first turn exposes a minimal base plus code/web/RAG/consult tools
  matching the request, with `search_tools` as fallback; disable via `agent.toolPreselect=false` or
  `GLM_DISABLE_TOOL_PRESELECT=1` to restore the full 15-tool core.
- **Comparative telemetry**: Doctor shows the last turn, cumulative local cache hit rates, an A/B comparison
  of the last two turns, a 20-turn history and JSON/CSV export (`perf_report`, `perf_export`).
- **Latency polish**: lighter streaming SQLite persistence, no redundant `perf.lastTurn` writes, startup
  preload of the tool registry and static prompt.

### 2.46.0 — Fast Core II

- **Provider/key cache**: Secret Service is read once per provider; clients are reused until the provider,
  key or a relevant setting changes (explicit invalidation on save/delete).
- **Zero-copy history and tools**: `Arc<Vec<Message>>` / `Arc<Vec<ToolDefinition>>` shared across turns
  and retry attempts by the chat loop, Task Engine and subagents; providers serialize the request
  synchronously before spawning the network task.
- **Cached static prompt and tool registry**: per-session prompt cache keyed by bot/settings/`AGENTS.md`
  metadata; shared tool registry invalidated when skills, MCP servers or connectors change.
- **Anthropic conversation cache and cache metrics**: ephemeral `cache_control` on the last two messages
  (four breakpoints total with system and last tool); cached/cache-creation tokens read from Anthropic,
  OpenAI-compatible and Gemini usage and included in `perf.lastTurn`.
- **Non-blocking history summary**: deterministic compaction runs immediately (old tool outputs trimmed,
  oldest exchanges dropped on user boundaries); an optional short background summary (`max_tokens` 320,
  thinking off) runs only above 75% of the context budget, persisted for the next turn and fingerprinted
  so unchanged history is never re-summarized.
- **Grouped approvals and workspace scope**: one confirmation for all explicit tool calls in a batch;
  “workspace edits for this session” auto-approves safe file writes inside the configured workspace
  while shell, deletions, secrets, blacklisted and out-of-workspace paths still require confirmation.
- **Segmented parallelism and read caches**: leading safe reads run in parallel again after a write;
  `grep_search`, `list_directory`, `git_status` and `git_diff` are cached by arguments + root
  mtime/HEAD and invalidated by mutating tools.
- **Performance panel in Doctor**: preparation, keyring wait, approval wait, first token, LLM/tools time,
  context tokens, cached/write tokens, LLM calls and iterations.

### 2.45.0 — Fast Core

- **Shared HTTP connection pool** across all providers (keep-alive, TCP_NODELAY, 5-minute idle pool).
- **Stable cacheable system prefix**: dynamic memories/RAG/attachments/skills move into the last user
  message; Anthropic enables ephemeral `cache_control` on system and last tool; OpenAI-compatible and
  Gemini benefit from stable automatic prefix caching.
- **Compact 15-tool core** (files, search, edit, shell, web, RAG, memory, `consult_bot`); everything
  else (tasks, missions, worktrees, browser, MCP, connectors…) loads through `search_tools`.
- **Fail-fast tools**: deterministic errors return immediately; only network/timeout/rate-limit/5xx
  are retried with backoff.
- **Partial parallel tools**: leading safe reads run concurrently even in a mixed read+write batch;
  semantic tool discovery runs alongside tool execution; memory recall and auto-RAG run together.
- **Read cache per file** (validated by mtime/size), deterministic observation compaction on every
  tool turn, batched streaming events, lighter task updates and `perf.lastTurn` / `GLM_PERF` metrics.

### 2.44.0

- **Unified Task Engine**: one bounded engine for background code tasks and Dots roles. Dots are no
  longer autonomous sub-agents: `consult_bot` performs a single short tool-free call on the active
  model (30 s cap), while the main agent does the work directly.
- **Automatic delegation removed**: `delegate_to_bot` and forced multi-bot delegation are gone;
  safe read-only tool batches run in parallel inside tasks, default task budget is 10 iterations
  with a 120 s deadline and immediate cancellation.
- **Cleaner code-task UI**: the background panel is now “Code tasks” and Botothèque presents
  consultable expert roles.

### 2.43.1 fix

- The terminal shortcut (``Ctrl + ` ``) now works from every view (it switches back to chat) and on
  AZERTY keyboards through the physical Backquote key.

## What's new in 2.43.0

- **Supervised Studio Git commit**: stage/unstage files, staged diff preview, amend, sensitive files
  refused, Git hooks executed normally and never any automatic push.
- **Prompt variables**: `{{name}}` / `{{name|default}}` templates with a fill-in form at insertion,
  live final preview and last values remembered per prompt (search, tags, JSON export/import kept).
- **Complete conversation ZIP archive**: `transcript.md` + structured JSON (reasoning, tool calls,
  metadata, attachments) + files, duplicate-aware reimport restoring attachments into the session.
- **RSS / Atom connector** (16 connectors): feed URL, per-feed interval, secret-free test,
  deduplication and `read_feed` events usable by connector automation triggers.
- **Extended portable `.glmprofile` v2**: custom skills, mission templates and automations in
  addition to settings, bots, prompts and roles, with detailed preview, merge/replace choice and
  local secrets preserved.

### 2.42.0

- **Customizable keyboard shortcuts**: combination capture, conflict detection, reset and persistence.
- **Storage center**: disk usage breakdown, selective purge of embedding cache, code index and orphan
  attachments, copyable report.
- **Studio global search and replace**: text or regex, grouped preview, confirmation before write.
- **Web page capture in Documents**: local Markdown snapshot, openable source URL (SQLite schema **v50**).
- **“Pick up” home dashboard**: recent conversations, missions, documents, today’s spend and quick actions.

### 2.41.0

- **Application lock**: Secret Service passphrase, manual lock from sidebar/palette, automatic lock
  after configurable inactivity (1–120 min) and on startup.
- **Scheduled missions**: date/time from plan preview, persistent SQLite queue (schema **v49**),
  reschedule/cancel and dedicated panel.
- **Outgoing webhooks**: automation action with URL, Secret Service Bearer token, test and audit.
- **Document collections**: bulk tagging, library filter and collection-scoped RAG including
  auto-RAG (schema **v49**).
- **Model comparator**: side-by-side streaming, latency/tokens/cost stats and continue in a
  conversation.

### 2.40.0

- **Local Ollama model manager**: installed models with sizes/dates, streamed download with progress and
  cancel, quick test, deletion, disk usage and VRAM recommendations.
- **Project instructions (`AGENTS.md`)**: read/edit from the working directory, injected into chat and
  the mission planner.
- **Pinned/archived conversations**: active/archived filter, pinned section, search kept across
  archived conversations (SQLite schema **v48**).
- **Watched document folders**: automatic indexing of added/changed/removed files, startup scan then
  periodic scan with configurable interval.
- **Enhanced Doctor**: health checks, redacted Markdown/JSON support report, copy/export and document
  reindexing.
- **Dependencies up to date** and signed 2.40.0 release.

### 2.39.0

- **Maintenance snapshots**: list, inspect, restore, export and delete `glm-precompact-*` and
  `glm-pre-migration-*` snapshots from Settings → Data, with configurable retention (1–20 per prefix).
- **Data retention**: configurable retention days for sessions/messages, audit log, webhook
  deliveries, processed API requests and images, with preview, confirmed manual purge and automatic
  purge at application startup.
- **Documents selection & sorting**: per-document checkboxes, bulk reindex/delete actions, sorting
  (name/date/size/type) and status filter, preserving list virtualization.
- **Webhook trigger conditions**: JSON payload rules (path, equals/contains/startsWith/exists),
  skipped-delivery reason in the journal, condition editor in the automation sheet.
- **Tagged mission templates & shareable library**: template tags (SQLite schema v50), search and
  tag filter, whole-library JSON export/import and direct launch of a template.
- **Palette direct actions**: Run button on enabled automations, dynamic headless queue counter
  action opening the Missions API panel, and Clear Documents search history action.

### 2.38.0

- **Headless request retry & tracking**: `POST /v1/mission-requests/{id}/retry` (missions scope,
  failed/canceled → queued), status filter and mission link in the API requests panel.
- **Plan comparison & template management**: diff between original and edited plans (added, removed,
  changed tasks and fields), template update/rename/duplicate, usage count and last-used timestamp
  (SQLite schema v46).
- **Filterable webhook journal**: filter deliveries by HTTP status and period, bulk replay of failed
  deliveries with a summary, manual pruning (> 30 days) and copy ID/payload actions.
- **Documents by kind**: search filter by document type, results grouped by document, Markdown export
  and search history clearing.
- **Portable plugin storage**: export namespaced storage as JSON and import with merge or replace
  mode (key/value validation, 50,000-character quota).
- **Palette favorites & history**: pin/unpin quick actions, Favorites-only filter and Recent actions
  section, persisted locally.

### 2.37.0

- **Headless request control**: `GET /v1/mission-requests?status=&limit=` (read scope),
  `POST /v1/mission-requests/{id}/cancel` (missions scope, queued → canceled), automatic pruning of
  processed requests (last 200 / 30 days) and an API requests panel in the Missions view with
  cancellation and periodic refresh.
- **Reusable mission plan templates**: SQLite schema v45 (`mission_templates`), save/load/delete from
  the preview, JSON export/import, files scope editing, task duplication, live local DAG validation
  and reset to the original previewed plan.
- **Safer database compaction**: automatic pre-compaction snapshot (`glm-precompact-*.db`, last 5
  kept), WAL checkpoint, duration and detailed main/WAL/backup sizes in Settings → Data.
- **Editable plugin storage**: edit or add namespaced keys (10,000-char value limit, 50,000-char
  total quota) and purge storage namespaces left by uninstalled plugins.
- **Documents search**: scope search to the cited document, choose top-K (5/8/20), keep the last five
  searches, highlight terms in the cited excerpt and copy the full reference.
- **Palette quick actions**: toggle Essential/Advanced mode, switch FR/EN language, open Voice
  settings (plus existing Local server action).

### 2.36.0

- **Headless mission queue**: `glm serve` `POST /v1/missions` now queues the request in SQLite
  schema v44 (`mission_requests`) and returns `202 Accepted` with a `requestId`; the desktop app
  consumes queued requests at startup and on each scheduler tick, marking them `accepted` or
  `failed`, and `GET /v1/mission-requests/{id}` (read scope) reports progress.
- **Editable mission plan preview**: edit tasks (agent, prompt, acceptance, dependencies),
  add or remove tasks, then launch the exact edited plan after backend DAG/agent validation.
- **SQLite optimization**: `backup_compact` runs `VACUUM` + `ANALYZE` with integrity checks before
  and after; Settings → Data shows before/after sizes and freed space.
- **Per-key plugin storage**: list namespaced keys with sizes and delete individual keys from
  Settings → Plugins, in addition to clearing the whole plugin storage.
- **Readable Documents search**: query terms are highlighted in results, any result card selects
  its citation (open-external button kept) and each result has a Copy excerpt button.
- **Palette quick actions**: mission plan preview (opens Missions + preview modal), Settings:
  Plugins, Settings: Data and Toggle theme.

### 2.35.0

- **Exact plan preview launch**: `mission_start_with_plan` runs the previewed DAG and critique
  without another planner call (no double planning cost); the preview can re-run only the critique.
- **Webhook delivery replay**: bounded redacted JSON payloads are stored in `webhook_deliveries`
  (SQLite schema v43), shown in the sheet, and can be replayed with a real loopback request.
- **RAG citations & Documents search**: the citation banner fetches and displays the cited chunk
  excerpt with a Copy button; clicking a Documents search result selects its citation instead of
  opening an external app.
- **Installed Piper voices**: Settings → Voice lists detected `.onnx` voices with a refresh button
  and uses the selected voice for the sample.
- **Headless API**: `POST /v1/missions/{id}/resume` (missions scope; desktop only, explicit 501 in
  `glm serve`), `GET /v1/audit/verify` (sealed audit chain check), and `/health` now includes
  `schemaVersion`, mission and automation counts.
- **Sidebar search keyboard navigation**: ↑/↓ moves through message hits, Enter opens the selected
  message, result counter and Escape clear/close behavior.

### 2.34.0

- **Dry-run mission plan preview**: preview the planner output and LLM critique without creating a
  worktree or starting agents, then launch the mission directly from the preview modal.
- **Testable webhooks & traceable runs**: a Test webhook button sends a real loopback HTTP request
  with the stored token (delivery + audit recorded); mission automation runs expose an Open mission
  link in the history panel.
- **Plugin storage management**: Settings → Plugins shows namespaced storage usage per plugin and a
  Clear storage button.
- **API call audit**: every non-health API request is recorded in the sealed audit log
  (`category = "api"`, Security filter) and exposed by `GET /v1/audit?limit=` (read scope).
- **Voice & RAG UX**: voice settings sample playback with a stop button; RAG/document citations open
  the Documents view on the cited document and chunk with a highlighted citation banner.

### 2.33.0

- **Actionable message search**: clicking a result opens the session, scrolls to the matched message
  and highlights it; a Clear filters button resets period/session filters.
- **Missions 4.0 polish**: review and verification findings open Studio at `file:line`; a Remaining
  failures panel lists failed tasks with individual resume buttons.
- **Useful webhooks**: the JSON body is validated, sanitized, redacted, bounded and injected into the
  prompt or mission acceptance; every delivery is logged in the automation sheet and in the audit
  log (webhook category).
- **Headless API**: `glm serve` now shares all `code_search` relations (`snippet`, `file`, `ask`,
  `impact`, `context`, `references`, `semantic`), exposes `GET /v1/missions/{id}`,
  `POST /v1/missions/{id}/cancel`, `GET /v1/automations/{id}`, and persists `/v1/usage` counters in
  SQLite (`server.usage`). OpenAPI and curl docs updated.
- **Plugin UI v1**: 50,000-character total storage quota per plugin, `storage.clear()` command, and a
  documented example plugin (`docs/examples/plugin-ui-v1/`).
- **Code index schema v42**: docstrings persisted in `code_symbols.doc` and surfaced by code search;
  palette quick actions group (12 groups) with new chat, run automation, local server and audit log.

### 2.32.0

- **Complete Plugin UI API v1**: `window.glmPlugin.invoke` with the same permission allowlist,
  automatic purge of namespaced plugin storage on uninstall.
- **Missions 4.0 polish**: UI toggles for LLM plan critique and pre-merge diff review, accessible
  DAG legend and node focus, selective per-task resume (`mission_resume` with `taskId`).
- **Hardened webhooks**: 30 req/min sliding rate limit, 64 KiB body cap, server status banner,
  runtime error reporting and hot listen-port changes from the automation form.
- **Headless API**: `glm serve` runs prompt automations via `POST /v1/automations/{id}/run`,
  explicit `501 not_implemented` for mission creation/mission actions, per-token endpoint usage in
  `GET /v1/usage`, OpenAPI 3.1 spec (`docs/openapi.yaml`) and curl examples.
- **Code index schema v41**: per-root index format marker avoiding repeated forced reindexing of
  repositories with zero references.
- **Palette & search**: Git palette actions open the matching Studio section/diff, code symbols
  jump to `file:line`, message search filters persist and `Ctrl+Shift+S` focuses search.

### 2.31.0

- **Missions 4.0**: fail-open LLM plan critique before execution (single re-plan on rejection,
  `missions.planCritique` toggle), pre-merge diff review with blocking findings and manual re-run,
  targeted resume of failed tasks (`mission_resume`), dependency DAG graph, side-by-side diff and
  review panels in the Missions view.
- **Automations 2.0**: mission-end triggers (status filter, context injected into the prompt),
  secure local webhook trigger (`POST /webhook/<id>` on `127.0.0.1`, Secret Service token,
  `X-GLM-Token`/Bearer, configurable port) and mission action (repo, goal, acceptance, verify
  command, USD budget).
- **Scoped headless API**: `--scoped-token <scopes>:<token>` with `read`/`write`/`missions`
  scopes, per-token usage metrics, plus `/v1/code/search`, `/v1/rag/search`, `/v1/missions`,
  `/v1/automations`, `/v1/automations/{id}/run` and `/v1/usage`.
- **Agent tools (62 total)**: `git_commit`, `git_branch`, `git_stash`, multi-file `apply_patch`
  (dry-run/rollback) and `run_tests` (Cargo/go/npm/pytest detection and counter parsing),
  `code_search relation=references`, docstrings in embeddings and line-numbered code RAG chunks.
- **Chat, vault and plugins**: session/period-filtered message search; age key rotation for
  `.glmbackup` bundles and local/exported vaults; Plugin UI API v1 (`window.glmPlugin` namespaced
  storage and explicit `commands:<name>` permissions); 11-group Ctrl+K palette with code symbols
  and Git actions. SQLite schema v50.

### 2.30.0

- **Read-only Git tools for agents**: `git_status`, `git_diff` (staged, stat, validated ref range,
  path filter, bounded output) and `git_log` (limit, ref, path), 57 tools total. Direct `git`
  invocation without shell, option-injection-proof refs, `--no-ext-diff`/`--no-textconv`.
- **Code/RAG 3.1**: `code_search relation=snippet` returns bounded numbered source excerpts for the
  top symbols; `relation=file` returns a file outline (symbols, imports, calls) via
  `code_files_matching`, `code_file_symbols`, `code_file_imports` and `code_file_calls`.
- **Multi-recipient age encryption**: `backup.recipient` and vault exports accept several `age1…`
  keys (comma/semicolon/whitespace separated); every recipient can decrypt manual/automatic
  backups, sync snapshots and `.glmvault` vaults.

### 2.29.0

- **Plugin UI iframe sandbox**: signed UI bundles run in an opaque-origin
  `sandbox="allow-scripts allow-forms"` iframe (`/plugin-sandbox.html`), with a validated
  `postMessage` host bridge, host theme/CSS injection, auto-sized settings frame and a
  permission allowlist (`gallery`: `images_*`, `get_settings`, `list_providers`, `app_info`,
  `set_setting` restricted to `images.*`/`vision.*`, `plugin:dialog|save`; `read`: read-only).
- **Local age vault**: `.glmvault` age-encrypted exports (passphrase scrypt ≥ 8 chars or `age1…`
  recipient), local `vault.glmvault` with 0600 permissions, value-free inspection, filtered import
  into Secret Service (skips `signing/*`, `backup/*` and unknown accounts) from Settings → Data.

### 2.28.0

- **Multi-machine sync**: each machine publishes its own encrypted snapshot (`glm-sync-<machine>.glmbackup`)
  and a shared `glm-sync-index.json` index in the sync folder, with conflict state
  (`up_to_date`, `local_ahead`, `remote_ahead`, `diverged`) and merge/overwrite from Settings → Data.
- **Code/RAG 3.0**: local symbol embeddings persisted in SQLite schema v39 for fast incremental
  `code_search relation=semantic`, plus `relation=ask` ("Ask the repo": relevant symbols, callers/callees
  context and likely impacted tests).
- **Advanced observability**: tool call volume, failures/denials, average/p95/max latency, slowest tools,
  30-day cost and tokens in Settings → Audit log.
- **Richer mission PRs and auto-fix**: `mission_create_pr` now writes goal, acceptance criteria, tasks,
  report, verification excerpt, diff stat and impacted tests; configurable `missions.maxReplans`
  (0–5, default 2) and `{impacted_tests}` placeholder in `verify_command`.

## Why GLM Desktop

- **Supervised missions**: a planner builds a DAG, independent tasks run in parallel in
  isolated Git worktrees (bounded by the subagent parallelism setting and, in automatic mode,
  capped by detected VRAM: 1 task below 6 GB, 2 up to 12 GB, 3 up to 24 GB), dependencies are
  integrated on a mission branch under a per-mission lock, missions resume after restart and a
  deterministic verification command is required before the LLM verifier (fail-closed).
  Failed verification commands corrected by a replan store short per-repository lessons that
  are fed back to later planners (LLM-refined, validated and editable); missions also support
  per-mission USD budgets, clean cancellation, automatic task worktree cleanup, a timestamped
  execution timeline, shareable HTML reports, likely impacted-test suggestions, GitHub pull
  request creation, configurable auto-fix replans, `{impacted_tests}` verification expansion and
  VRAM-adaptive parallelism. Agents index repositories with Tree-sitter
  (`code_index`/`code_search`: symbols, imports, callers/callees, transitive `impact`,
  `context`, persisted-embedding `semantic` symbol search, `ask` repo synthesis, `snippet`
  bounded source excerpts and `file` outlines for Rust, Python, JS/TS/TSX, Go, Java, Ruby, C,
  C++, Bash) plus read-only `git_status`, `git_diff` and `git_log` agent tools.
- **Agent fleet**: 17 headless CLI agent adapters with provider/model routing, isolated
  worktrees, per-run cost metering through a local proxy (`glm-meter`) and a reproducible
  benchmark (`glm benchmark agents`).
- **Local models made practical**: VRAM tiers select models that fit the machine; validated
  planner capability is tracked per model; thinking can be set to Auto / Disabled / Enabled.
  `gemma4:e2b` and `lfm3:1.7b` both pass the 5-goal planner benchmark on a 16 GB RAM / 6 GB VRAM
  test machine (GTX 1660 Ti).
- **Rich local toolbox**: 36 skills, 62 tools, 9 MCP servers, a read-only MCP gateway
  (`glm-desktop --mcp`), hybrid tool routing (BM25 + `nomic-embed-text` embeddings through
  Ollama with local deterministic fallback, RRF), Tree-sitter code index, 16 service
  connectors (including secret-free RSS / Atom feeds with per-feed interval and automation events),
  hybrid RAG, Piper/Whisper voice, Wayland Computer Use, optional gallery plugin
  (`plugins-optionnels/gallery`, with its gallery UI/settings shipped as a Minisign-signed
  dynamically loaded ES bundle from `plugins-ui/gallery`, sandboxed in an opaque-origin iframe
  with a permission allowlist and managed from Settings → Plugins) and age-encrypted `.glmbackup`
  backups (passphrase or `age1…` recipient, automatic scheduled with rotation, optional encrypted
  sync folder and multi-machine snapshots with conflict detection and merge/overwrite) plus a
  local age vault (`.glmvault` export/import, `vault.glmvault` 0600) and multi-recipient age
  encryption (comma-separated `age1…` keys). The document search adds a deterministic
  local reranker.
- **Local performance**: Ollama speculative decoding (separate `lfm3:1.7b` draft model via a
  cached `glm-spec-*` derived model, `draft_num_predict`) and 30-minute `keep_alive` to keep
  the model and KV/prompt cache warm across mission turns.
- **Headless daemon**: `glm serve` runs without the UI, with repeatable Bearer tokens
  (`--token`, `GLM_SERVER_TOKENS`) for zero-downtime rotation and optional TLS
  (`--tls-cert`/`--tls-key`); a systemd user unit
  (`packaging/glm-desktop-server.service`) and SSH-tunnel workflow are documented.
- **Verified ecosystem**: signed local catalog for MCP servers, skills and bots with declared
  permissions, signed releases (GPG + Minisign) and a deterministic CycloneDX 1.5 SBOM
  published with each release.
- **Audit log**: filterable local journal of catalog installs, approvals, tool calls and
  connector events, sealed by a verifiable SHA-256 hash chain (`audit_verify`), with automatic
  redaction of API keys, tokens, age identities and Bearer headers in reports and audit data
  (Settings → Audit log).
- **Portable profiles**: `.glmprofile` v2 export/preview/import for non-sensitive settings, custom
  bots, prompts, subagent roles, custom skills, mission templates and automations (never secrets or
  conversations), with merge/replace modes preserving local secrets from Settings → Data.
- **Prompt library & archives**: reusable prompts with `{{name|default}}` variables, preview and
  remembered values; Markdown/HTML/PDF exports plus complete `.zip` conversation archives with
  reasoning, tool calls and attachments restored on reimport.
- **Supervised Studio Git commit**: stage/unstage, staged diff preview, amend, sensitive-path
  refusal, Git hooks and clear errors without any automatic push.
- **16 service connectors** including RSS / Atom feed watching (URL, interval, test, deduplication
  and automation trigger events).
- **Per-project tool policy**: `.glm/tool-policy.json` (`deny_tools`,
  `deny_shell_patterns`, `allowed_paths`) enforced before every tool call.
- **Privacy**: no telemetry, secrets in Secret Service, cloud disabled unless explicitly
  configured, approval-gated tools and sandboxes (`bwrap`).

## Install

### One command (Arch, Omarchy, BigLinux/KDE Plasma)

```bash
curl -fsSL https://raw.githubusercontent.com/actionazero/glm-desktop/main/scripts/install.sh | bash
```

The script installs system dependencies, Ollama, local models (`gemma4:e2b` as default planner
and worker, `lfm3:1.7b`, `nomic-embed-text`), GLM Desktop, OpenCode for the fleet, Whisper/Piper
voice models and the initial configuration.

Options: `--dry-run`, `--skip-models`, `--skip-voice`, `--skip-agent`, `--configure-only`,
`--force-config`, `--appimage`, `--version x.y.z`.

### Manual installation

Official channels: **local Arch package** and **x86_64 AppImage** (glibc ≥ 2.39).
A **Flathub** submission is prepared under `packaging/flathub/` (offline manifest,
AppStream metadata, desktop entry, generated Cargo/pnpm sources) and verified
with a local Flatpak build.

```bash
git clone https://github.com/actionazero/glm-desktop.git
cd glm-desktop
makepkg -f --nodeps
pkexec pacman -U glm-desktop-2.48.0-1-x86_64.pkg.tar.zst
glm --version
glm doctor
```

Or download the latest AppImage from the releases page.

### Requirements

- Arch / BigLinux: `base-devel rust nodejs pnpm gtk3 webkit2gtk-4.1 libsoup3`, `bubblewrap`,
  `wl-clipboard`, `tesseract`, `poppler`, `ollama`, `whisper-cpp`, `gnome-keyring`.
- Screenshots: `spectacle` + `xdg-desktop-portal-kde` (KDE Plasma) or `grim` + `slurp` (Hyprland).
- Computer Use: `ydotool` + `ydotoold` (KDE) or `wtype` + `wlrctl` (wlroots).
- TTS: `uv tool install piper-tts` (≥ 1.3 required for Piper 1.5 voices).

## Quick start

1. Launch GLM Desktop and check the model selector (`gemma4:e2b` is the default local planner/worker).
2. Open Settings → Models & Providers to configure cloud providers (keys stay in Secret Service).
3. Open Settings → Fleet → Planner to choose the planner and its thinking mode, and run the
   5-goal capability validation.
4. Open Work → Missions, pick a Git folder, describe a verifiable goal and its test command.
5. Use `Ctrl+K` to reach sessions, messages, documents, bots, skills, connectors, automations,
   prompts and settings.

## Quality

- **742 Rust tests** (26 ignored), **360 frontend tests / 82 files**, **41 Playwright E2E tests**
  (including the iframe-sandboxed gallery and local age vault).
- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, ESLint, Prettier,
  TypeScript typecheck, `cargo audit`, `cargo deny` and `pnpm audit` in CI.
- Releases signed with GPG and Minisign, with updater signature verification.

## Documentation (French)

- [MODULES](docs/MODULES.md) — scope and support levels
- [BENCHMARK](docs/BENCHMARK.md) — benchmarks and local model measurements
- [PROVIDERS](docs/PROVIDERS.md) — providers and connectors
- [ADAPTERS](docs/ADAPTERS.md) — 17 fleet adapters
- [ARCHITECTURE](docs/ARCHITECTURE.md) — crates and data flow
- [CHANGELOG](docs/CHANGELOG.md) — release history
- [SECURITY](SECURITY.md) — vulnerability reporting
- [REPRODUCIBLE](docs/REPRODUCIBLE.md) — CycloneDX SBOM, timestamps and build verification (FR)

## License

MIT — Action Azero.
