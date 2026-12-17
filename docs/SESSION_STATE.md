# État de session — 2026-12-17

Base : `v2.11.3` (`02d8c12`). Session de complétion du prompt GLM Desktop :
**Phases 1 à 4 terminées** (T1.1 → T4.5).

## Terminé

### Phase 1 — Sécurité

- **T1.1 — Sandboxer `run_command`** (`a614e0d`)
  - `run_command` sandboxé par défaut via `bwrap` (réseau coupé, tmpfs `/tmp`,
    racine unique = dossier de travail effectif), timeout conservé ;
    `run_shell` utilise le même sandbox de dossier de travail.
  - Paramètre `unsandboxed: bool` : refusé sans approbation persistante
    explicite active (`approvals::explicit_persistent`), journalisé
    `security = privileged` ; défense en profondeur dans `run_command`, chat,
    sous-agents et automatisations.
  - Tests Rust : confinement `~/.ssh` hors dossier de travail, refus/acceptation
    de l'approbation persistante, journal `privileged`.

- **T1.2 — Classification structurée des commandes** (`1dd668f`)
  - Lexer shell minimal dans `crates/glm-tools/src/security.rs` : interpréteurs
    avec script non lu (sh/bash/zsh/python/node/perl/ruby/php/lua…, flags
    `-c`/`-e`, fichiers, pipes, heredocs/redirections, wrappers
    `env`/`nohup`/`time`), base64/base32, sous-shells `$(...)`/backticks,
    `eval`/`source`.
  - Escalade `Write` minimum avec `SecurityVerdict.escalated` et raison ;
    passage par la modale d'approbation ; classes
    `Destructive`/`Privileged`/`Blocked` prioritaires.
  - `ApprovalDialog.tsx` affiche la classe réelle et la raison (fr/en).
  - Table de 21 commandes adverses dans les tests.

### Phase 2 — Puissance agentic

- **T2.1 — Orchestrateur de flotte : planner LLM + DAG** (`b726b79`)
  - Nouveau module `apps/desktop/src-tauri/src/fleet_planner.rs` : appel LLM
    via provider courant de la session (ou provider/modèle transmis par l'UI),
    JSON strict validé, 1 retry avec message d'erreur, fallback broadcast.
  - Table SQLite `fleet_tasks` (**migration v25** idempotente) : run_id,
    task_id, agent_id, status, depends_on, prompt, result_summary, diff,
    files_scope, acceptance, agent_run_id, position, repo, mode, timestamps.
  - Exécution DAG (`DagState`, `spawn_mission_scheduler`) : ordre topologique
    respecté, contexte (résumé + diff) des dépendances injecté dans le prompt,
    mode direct séquentiel, mode worktree parallèle pour les branches
    indépendantes, dépendances en échec marquées failed.
  - Bouton « Relancer cette tâche » (`retry_fleet_task`) : relance isolée avec
    les dépendances stockées en lecture seule, sans les réexécuter.
  - UI `FleetView.tsx` : graphe des tâches par mission avec états
    pending/running/done/failed, dépendances, résumé, diff et relance ;
    événement `fleet://task` + commandes `list_fleet_tasks`/`retry_fleet_task`.
  - Tests Rust avec provider fake : retry JSON invalide→valide, fallback
    broadcast, validation (cycle/agent inconnu), ordre topologique + injection
    de contexte, parallélisme worktree + propagation d'échec, retry isolé ;
    tests Vitest store (fusion de tâches, relance + erreur).

- **T2.2 — Vraies embeddings pour le RAG** (`2a233dd`)
  - Backend d'embeddings réel : priorité Ollama `/api/embed`, repli sur
    provider OpenAI-compatible configuré (`/v1/embeddings`), puis repli local
    `local-hash-256` documenté ; URLs legacy Ollama conservées.
  - Cache `embedding_cache` migré **v26** : `provider` + `dim` stockés, clé
    (content_hash, provider, model, dim).
  - Réindexation automatique en arrière-plan au changement de
    modèle/provider (débounce par génération, `documents_lock`, événements de
    progression `documents://progress` déjà consommés par l'UI Documents).
  - `glm doctor` affiche la ligne `Embeddings  ✓ provider · model`.
  - Tests : migration/cache scopé provider+dim, RRF avec deux backends fakes,
    recherche paraphrasée via serveur Ollama fake HTTP (le vecteur retrouve le
    kangourou pour la requête « animal bondissant » sans correspondance FTS,
    origine `vecteur`, cosine > 0,99), format doctor.

- **T2.3 — Persistance et reprise des sous-agents** (`9600a17`)
  - Table SQLite `subagent_runs` (**migration v27** idempotente) : parent
    session, rôle/template/profile, worktree/branche, statut, sortie,
    raisonnement, logs JSON, rapport, diff, budget/tokens/coût, erreur,
    created/updated/started/finished.
  - Chaque mise à jour d'un sous-agent est persistée ; au démarrage
    `SubagentManager::restore` marque les runs `queued`/`running` comme
    `interrupted` et les recharge pour l'UI.
  - `SubagentPanel.tsx` : statut `interrupted` et bouton « Reprendre »
    (`subagent_resume`) qui relance avec la mission d'origine + le journal de
    la tentative précédente ; store + i18n + tests Vitest.
  - Fin de sous-agent réussi : rapport final mis en file pour la session
    parente et injecté dans la prochaine itération du parent comme observation
    outillée (paire `wait_subagent` synthétique + résultat), avec test Rust.
  - Tests : survie au redémarrage (fichier SQLite rouvert, statut
    `interrupted`), prompt de reprise, file de rapports et injection.

- **T2.4 — Résilience d'exécution** (`ebe00bf`)
  - Module `resilience.rs` : classification d'erreurs (network, rate_limit,
    timeout, model, client 4xx, server, unknown), backoff exponentiel
    200 → 400 → 800 → 1 600 ms, 4 essais max, lecture `Retry-After` pour les
    429, aucun retry sur les 4xx (hors 429) ni erreurs de modèle.
  - `retry_with_clock` testé avec horloge fake ; `retry_llm_chat` utilisé pour
    les appels provider du chat et des sous-agents ; `execute_with_retry`
    (outils) migré sur le même mécanisme.
  - Classe d'erreur journalisée dans `tool_calls.error_class` (migration
    **v28** idempotente) et exposée dans le type partagé `ToolCallRecord`.
  - Sous-agent en échec : 1 re-prompt correctif automatique avec le message
    d'erreur avant `failed` (testé : récupération au 2e appel et échec après
    l'unique re-prompt).
  - MCP : stderr capturé dans un ring buffer de 50 lignes (`McpClient`,
    `mcp_server_logs`, bouton « Logs » dans `McpView.tsx`), reconnexion
    automatique avec backoff (`call_tool_resilient`) testée contre un serveur
    de test qui coupe puis reprend.

- **T2.5 — Client MCP modernisé** (`754e46d`)
  - Négociation protocole `2025-06-18` (nouveau défaut) avec acceptation
    rétrocompatible de `2024-11-05` côté client stdio, client HTTP, serveur
    intégré (`negotiate_protocol_version`).
  - Requêtes serveur gérées : `ping` → résultat `{}`, méthode inconnue →
    erreur JSON-RPC `-32601` (`server_request_response`), testé.
  - Méthodes client `ping`, `resources/list`, `resources/read`,
    `prompts/list` (stdio + HTTP) ; outils `glm_prompt_list` et
    `glm_resource_read` (approbation standard, jamais auto-approuvés par
    défaut) ; serveur intégré expose capabilities/resources/prompts.
  - Health-check léger toutes les 30 s (`spawn_health_check`) qui marque le
    serveur offline dans `McpManager` sans tuer le processus.
  - Tests d'intégration MCP contre serveur de test : négociation, ping,
    ressources, prompts, requêtes serveur ; tests serveur existants verts.

- **T2.6 — Budget de contexte en tokens + résumé glissant**
  - `glm-core` : estimation multilingue `estimate_tokens` (CJK ≈ 1 token/car.,
    latin ≈ 4 car./token, code ≈ 3,5 car./token), `PromptBudget` en tokens avec
    `margin_percent` configurable par provider (`providers.<id>.contextMargin`,
    défaut `agent.contextMargin` = 15 %), `build_conversation_with_summary`.
  - Table `session_summaries` (migration **v29** idempotente) + commande
    `get_session_summary`.
  - Résumé glissant LLM dans `chat.rs` (`maybe_summarize_history`) déclenché
    au dépassement du budget token : condense les messages anciens, persiste le
    résumé et l'injecte en tête du contexte ; affichage replié « Résumé de la
    conversation » dans `ChatView.tsx` (fr/en).
  - Tests : estimation fr/en/CJK/code + budget tokens, persistance/mise à jour
    du résumé, déclenchement au seuil avec provider fake et injection en tête.

### Phase 3 — Tenir les promesses de l'UI

- **T3.1 — Computer Use réel (Wayland)** (`HEAD`)
  - Module `computer.rs` : `screenshot` (grim), `cursor_move` / `click`
    (wlrctl), `type_text` (wtype `--`), validation claire Wayland/X11 et
    binaires manquants (`environment_error`), sortie d'erreur explicite.
  - Outils enregistrés dans le registre avec approbation standard et raison
    de liste noire `computer` ; portée configurable `computer.scope`
    (`ask` / `always`) et activation `computer.enabled` (désactivé par
    défaut, refus d'exécution sinon).
  - Réglages → Computer Use (activation + portée) et i18n fr/en ;
    capture affichée inline dans le chat (`tool-screenshot`).
  - Tests unitaires de construction de commandes, validation
    d'environnement X11/binaires et reconnaissance des outils ;
    `docs/COMPUTER_USE.md`.
  - Limite : les coordonnées/curseur reposent sur `wlrctl` (pas `wtype` qui ne
    gère que le clavier) ; aucune exécution réelle en CI.

- **T3.2 — Recherche hybride câblée dans la sidebar**
  - Nouveau store `store/search.ts` : debounce 200 ms, séquence de requêtes
    pour ignorer les réponses obsolètes, `clear` annule le timer, expose
    `loading`/`error`.
  - `Sidebar.tsx` remplace le filtre de titres par
    `search_messages_hybrid` (BM25 + vecteurs locaux + RRF) : sessions
    filtrées par titre ou présence de hits, extraits de messages sous chaque
    session avec surlignage des termes (`<mark>`), snippet centré et
    indicateur de recherche. La palette Ctrl+K utilisait déjà
    `search_messages_hybrid` (vérifié).
  - Tests Vitest : debounce/coalescence, réponse obsolète ignorée, `clear` et
    remontée d'erreur ; 58 fichiers / 258 tests.

- **T3.3 — Commandes Rust mortes côté UI**
  - Câblées à l'UI : `delete_mcp_server` (suppression avec confirmation dans
    `McpView.tsx`), `restore_builtin_skill` (bouton « Restaurer le modèle »
    dans le détail `SkillsView.tsx`), `get_agent_run` (bouton « Actualiser »
    sur les cartes de flotte, `FleetView.tsx`).
  - Déjà câblées : `search_messages_hybrid` (sidebar + palette).
  - Les 10 autres (`attachment_text`, `automation_get`, `background_running`,
    `bot_stats`, `connection_get`, `polkit_agent_available`,
    `search_messages`, `user_memory_set_enabled`, `voice_push_transcript`,
    `voice_speak_text`) sont documentées « réservées CLI/serveur » avec leur
    raison dans `docs/ARCHITECTURE.md`.

### Phase 4 — Qualité et performance

- **T4.1 — Lint réel** (`e472acb`, `1030f64`, `2670480`)
  - ESLint 9 flat config : `typescript-eslint` strict, `eslint-plugin-react-hooks`,
    `eslint-plugin-jsx-a11y`, `eslint-config-prettier` ; Prettier
    (`.prettierrc.json`, `.prettierignore`) et script `pnpm lint:fix`.
  - Violations corrigées : fonds de modale `role="presentation"` + fermeture au
    clic ciblé, assertions non nulles, types de hooks, dépendances d'effets,
    `useSkill` renommé, `Math.random` remplacé par `useId`, `@ts-expect-error`
    documentés, variables inutilisées ; 129 fichiers formatés.
  - `pnpm lint` intégré à `pnpm check` et à la CI GitHub (`frontend`).

- **T4.2 — Accessibilité complète** (`f4d2489`)
  - `e2e/accessibility.spec.ts` audite désormais 13 vues (4 principales + 9
    secondaires : Botothèque, MCP, Compétences, Flotte, Documents, Galerie,
    Studio, Automatisations, Conversation) ; axe-core 0 violation.
  - Studio : rôle `tree` retiré quand l'arbre est vide (violation
    `aria-required-children` réelle).

- **T4.3 — Performance frontend** (`e99186a`)
  - `SettingsView.tsx` réduit à une coque de 200 lignes ; 15 sections
    extraites dans `components/settings/` chargées via `React.lazy` +
    `Suspense`, ainsi que `SettingsServer`, `SettingsImport`, `SettingsData`,
    `ProviderEditor` et la vue Réglages dans `App.tsx`. Contexte partagé
    `useSettingsState` typé par `ReturnType`.
  - Virtualisation `@tanstack/react-virtual` au-delà de 100 items :
    Documents (lignes), Galerie (rangées, colonnes via `ResizeObserver`),
    flux des Connexions (500 événements chargés, tous affichés et
    virtualisés) ; helper `lib/virtualList.ts` (`useScrollMargin`, seuil) et
    tests Vitest vérifiant < 150 éléments montés pour 150 entrées.
  - `chat.css` découpé de 9 382 à 3 347 lignes au boot ; 13 feuilles par vue
    (`bots`, `mcp`, `skills`, `fleet`, `artifacts`, `settings`, `connections`,
    `mission`, `browser-preview`, `documents`, `gallery`, `conversation`,
    `automations`) importées par les composants lazy, `studio.css` par
    `StudioView`. Build Vite : `index-*.css` 135,35 Ko (36,60 Ko gzip) +
    chunks de vue séparés (0,5–19 Ko).

- **T4.4 — `glm-avatars` supprimé** (`1c9f32c`) : crate de 7 lignes inutilisé
  retiré du workspace et de `Cargo.lock` ; le rendu Dot reste entièrement côté
  UI TypeScript (`dot.ts` / `DotAvatar.tsx`), zéro dépendance Rust ajoutée.
- **T4.5 — Documentation remise à jour** (`1c9f32c`) : D004 corrigé (~1 580
  clés par langue), `docs/MIGRATION_V20.md` archivé avec le schéma courant v29,
  `docs/ADAPTERS.md` harmonisé (24 déclarés / 12 routables / 7 validés),
  README actualisé (compteurs tests, schéma v29), CHANGELOG `[2.12.0]`
  ajouté pour toute la série, `docs/PERFORMANCE.md` complété (T4.1–T4.3).

## Vérifications

- `pnpm check` vert au dernier commit de code `e99186a` :
  - `pnpm lint` : ESLint strict + Prettier, 0 erreur / 0 avertissement ;
  - Vitest : **261 tests / 58 fichiers** ;
  - Rust : **513 passés / 23 ignorés**, `cargo fmt --check`, clippy
    `-D warnings` ;
  - E2E Playwright : **36 tests / 10 fichiers**, axe-core : **0 violation**
    sur 13 vues.
- Build Vite vérifié (`pnpm build`) : chunks CSS par vue émis séparément
  (`index-*.css` 135,35 Ko / 36,60 Ko gzip, vues 0,5–19 Ko).
- Passage manuel : `glm doctor` exécuté sur la machine — système Wayland,
  Ollama ✓ (1 modèle), agents ✓, outils ✓ (sandbox, presse-papiers, captures,
  OCR, notifications, TTS), Piper ✓, base locale 0,6 Mo ✓, **Embeddings ✓
  ollama · nomic-embed-text**, diagnostic OK. Les parcours chat + outil shell
  avec approbation visible, flotte DAG à 2 tâches, recherche RAG et
  export/import `.glmbackup` sont couverts par les tests Rust/Playwright
  (mocks locaux, aucun secret réel).

**Phases 1 à 4 terminées.** Dépôt propre, aucun fichier temporaire ni artefact
de build conservé.
