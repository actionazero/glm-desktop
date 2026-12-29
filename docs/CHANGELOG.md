# Journal des changements

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) · SemVer.

## [2.48.0] — 2026-12-29

### Modifié
- **Fast Core IV — parallélisme et caches de lecture** : `parallel_safe_spec` étend les lectures
  sûres aux outils MCP `readOnlyHint`, connecteurs en lecture seule, `ocr`, `http_request` et
  `list_processes` ; `read_file_range`/`count_lines` partagent le cache fichier (mtime/taille) ;
  `list_files`, `find_file`, `directory_tree`, `git_log` et `code_search` sont mis en cache avec
  TTL court et invalidation par les outils mutants.
- **Embeddings, modèles et préchauffage** : single-flight des embeddings par (provider, modèle,
  hash) pour mutualiser mémoire et auto-RAG ; cache 5 min des listes de modèles par provider
  (invalidé avec le provider) ; préchauffage au démarrage des 2 providers récents.
- **Coût fixe par tour** : descriptions des 15 outils cœur et prompt agentique compactés ;
  `PreparedToolPayload` pré-sérialise les schémas d'outils OpenAI/Anthropic/Google/Ollama par
  sélection, réutilisés par `chat_shared_prepared` / `retry_llm_chat_prepared` dans le chat et le
  Task Engine.
- **SQLite hors thread async** : persistance du streaming, insertion des appels d'outils et
  enregistrement des métriques délégués à `spawn_blocking`.
- **Streaming et cache Anthropic** : deltas `Thinking` groupés (~24 ms / 256 caractères) ;
  `LineBuffer` SSE/NDJSON à curseur (compaction amortie, plus de décalage par ligne) ; ancres
  `cache_control` adaptatives (dernier message du tour précédent + dernier message) ; TTL 1 h
  optionnel via `GLM_ANTHROPIC_CACHE_TTL=1h`.
- **Télémétrie A/B** : `protocol` et `cacheRate` par tour, `comparison` A/B avec détection de
  régression dans `perf_report`, taux de cache provider et bouton « Rejouer en A/B »
  (`replayLastTurn`) dans Doctor, coloration régression/amélioration, export JSON/CSV enrichi.

### Vérifié
- `cargo test --workspace` : **831 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (434 tests) OK ;
  `pnpm e2e` (93 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.48.0-1-x86_64.pkg.tar.zst` (`25 413 002` octets, SHA256
  `b0afc3b98b89431a3f9bfde4e57478b4540e133f304386cd305a0bd425a71ebe`) ;
- `GLM-Desktop_2.48.0_amd64.AppImage` (`126 491 128` octets, SHA256
  `e8a2ee605fd4dd029e774a176ef5810ce72df69d73387b300f772fc81057410d`) ;
- `glm-desktop-2.48.0.cdx.json` (SBOM CycloneDX 1.5, **1349 composants** :
  634 Rust, 715 npm ; `900 600` octets, SHA256
  `9ffbf2fb7d3cbe0694d9520043ec8c820e4b3f1877e54224a3b5ee28644e2f7a`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.48.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.48.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.48.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.48.0-1`, `glm --version` →
  `glm 2.48.0`).

## [2.47.0] — 2026-12-28

### Modifié
- **Fast Core III — réseau** : feature `http2` de `reqwest` activée (ALPN, multiplexage, HPACK,
  fenêtres adaptatives, keep-alive ping, TCP keepalive) ; commande `prewarm_provider` avec
  anti-rebond de 30 s appelée à la sélection d'un modèle pour négocier TLS/HTTP/2 et remplir le
  pool de connexions avant le premier message.
- **Parité Task Engine / sous-agents** : `parallel_safe_segments` exécute les lectures sûres par
  segments après une écriture ; les sous-agents utilisent les approbations groupées
  (`request_group_approval`) et la portée « modifications du dossier » limitée au worktree.
- **Caches sans coût caché** : générations MCP/connecteurs pour `cached_definitions`, cache court
  de `tool_specs` sans accès au trousseau, empreinte provider limitée aux réglages du protocole,
  vérification de l'empreinte du résumé avant clonage des messages anciens, cache de requêtes
  mémoire/RAG (TTL 15 s) et compteurs de réussite des caches locaux.
- **Flux et contexte** : `LineBuffer` en octets pour SSE/NDJSON (OpenAI, Anthropic, Google,
  Ollama) ; estimation incrémentale des tokens de contexte (messages, résultats d'outils,
  compaction, définitions) au lieu d'un recalcul complet à chaque tour.
- **Outils** : pré-sélection par intention au premier tour (`initial_names_for_query`) — socle
  minimal + code/web/RAG/consult selon la demande, `search_tools` en filet de sécurité ;
  désactivation par `agent.toolPreselect=false` ou `GLM_DISABLE_TOOL_PRESELECT=1`.
- **Télémétrie comparative** : `perf_report` et `perf_export` (JSON/CSV), historique borné à
  20 tours (`perf.history`), section Doctor enrichie (caches locaux, comparaison A/B des deux
  derniers tours, historique, copie JSON et export CSV).
- **Latence** : persistance SQLite du streaming toutes les 2,5 s uniquement si le contenu a changé,
  `perf.lastTurn` non réécrit à l'identique, préchargement au démarrage du registre d'outils et du
  prompt statique de la session la plus récente.

### Vérifié
- `cargo test --workspace` : **826 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (433 tests) OK ;
  `pnpm e2e` (92 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.47.0-1-x86_64.pkg.tar.zst` (`25 376 538` octets, SHA256
  `2f95282dd02a68d2cc9db4aa624e1ae69b7cfc57f106bfa44c2bcb534845a564`) ;
- `GLM-Desktop_2.47.0_amd64.AppImage` (`126 474 744` octets, SHA256
  `ebe92251356856a35208fe99d67f5b0d1852dbf572049fd81ee06b423fdac6f9`) ;
- `glm-desktop-2.47.0.cdx.json` (SBOM CycloneDX 1.5, **1349 composants** :
  634 Rust, 715 npm ; `900 600` octets, SHA256
  `d7bd65c9c26053e91fb345e7bcf0394c07ada5ac70be5493f8a08acf918fb187`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.47.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.47.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.47.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.47.0-1`, `glm --version` →
  `glm 2.47.0`).

## [2.46.0] — 2026-12-28

### Modifié
- **Fast Core II — providers et zéro-copie** : cache des providers construits dans
  `AppState` (clé API lue dans le Secret Service une seule fois, empreinte de configuration
  et invalidation à l'enregistrement/suppression) ; `Provider::chat_shared` avec
  `Arc<Vec<Message>>` / `Arc<Vec<ToolDefinition>>`, sérialisation synchrone avant la tâche
  réseau chez OpenAI-compatible, Anthropic, Google et Ollama ; `retry_llm_chat_shared` sans
  copie de l'historique ; chat, Task Engine et sous-agents mutent la conversation en place
  via `Arc::make_mut` et partagent les définitions d'outils.
- **Caches prompt et outils** : `static_system_prompt_cached` (empreinte bots, effort,
  routage, dossier de travail et métadonnées `AGENTS.md`) et `tools::cached_definitions`
  (empreinte compétences/MCP/connecteurs) réutilisés par le chat, le Task Engine, les
  consultations, les approbations et les catalogues.
- **Cache conversation Anthropic et métriques** : `cache_control` éphémère sur les deux
  derniers messages (4 points maximum avec le système et le dernier outil) ;
  `Usage::cached_tokens` et `Usage::cache_creation_tokens` lus depuis Anthropic, OpenAI et
  Gemini, agrégés dans `perf.lastTurn` et affichés dans Doctor.
- **Résumé non bloquant** : compaction déterministe synchrone (troncature des anciens
  résultats d'outils puis retrait des échanges anciens par blocs jusqu'au budget) ; résumé
  LLM optionnel uniquement au-delà de 75 % du budget, lancé en arrière-plan avec
  `max_tokens = 320` et `think = false`, persisté pour le tour suivant et mis en cache par
  empreinte des messages anciens.
- **Approbations** : demande groupée unique pour les appels explicites d'un même lot
  (`request_group_approval`) ; portée « modifications du dossier pour cette session »
  limitée aux écritures de fichiers sûres dans le workspace/worktree approuvé, hors shell,
  suppressions, secrets, MCP/connecteurs, liste noire explicite et chemins extérieurs.
- **Exécution et caches de lecture** : parallélisme par segments de lectures sûres après
  une écriture ; cache de `grep_search`, `list_directory`, `git_status` et `git_diff` par
  arguments + mtime/HEAD, invalidé par les outils mutants et TTL court.
- **Interface** : section « Performance du dernier tour » dans Doctor (préparation, attente
  trousseau, attente approbations, premier token, LLM, outils, tokens de contexte, tokens
  d'entrée, tokens mis en cache/écrits, appels LLM, itérations) ; dialogue d'approbation
  groupée et bouton « Modifications du dossier pour cette session ».

### Vérifié
- `cargo test --workspace` : **820 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (432 tests) OK ;
  `pnpm e2e` (91 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.46.0-1-x86_64.pkg.tar.zst` (`24 446 308` octets, SHA256
  `3d364acc495f2b958bff080d39f82588b41646fea0012108b0970bd9e2a773bb`) ;
- `GLM-Desktop_2.46.0_amd64.AppImage` (`126 052 856` octets, SHA256
  `9ab386bb7435c210591ae7403e594835dcb9272b84e872363c2589ba5d82e4cb`) ;
- `glm-desktop-2.46.0.cdx.json` (SBOM CycloneDX 1.5, **1348 composants** :
  633 Rust, 715 npm ; `899 956` octets, SHA256
  `bed9d080a624dc275c5325b4158b59a3f788cde6d37de9cd7971a16e95490e26`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.46.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.46.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.46.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.46.0-1`, `glm --version` →
  `glm 2.46.0`).

## [2.45.0] — 2026-12-28

### Modifié
- **Fast Core — transport et cache provider** : `shared_http_client()` partagé
  par OpenAI-compatible, Anthropic, Google et Ollama (pool keep-alive 300 s,
  TCP_NODELAY, 16 connexions inactives max) ; `cache_control` éphémère sur le
  système et le dernier outil Anthropic ; préfixe système strictement stable
  pour les caches automatiques des providers.
- **Préfixe cacheable** : séparation du prompt système statique
  (`build_static_system_prompt`) et du contexte dynamique
  (`build_dynamic_context` : mémoires, pièces jointes, RAG, compétences) ;
  le contexte dynamique est rattaché au dernier message utilisateur en
  mémoire, hors préfixe système, et les recherches mémoire/auto-RAG sont
  lancées en parallèle.
- **Outils compacts** : socle `CORE_TOOLS` réduit de 41 à 15 outils essentiels
  (le reste via `search_tools`), `TASK_CORE_TOOLS` de 17 outils de code pour
  les tâches sans allowlist explicite.
- **Exécution rapide** : `retry_tool_with_clock` échoue immédiatement sur les
  erreurs déterministes (seuls réseau, timeout, 429 et 5xx sont retentés) ;
  parallélisation du préfixe contigu de lectures sûres dans le chat et le
  Task Engine, y compris dans un lot mixte lecture+écriture ; découverte
  sémantique d’outils lancée en parallèle de l’exécution ; cache de lecture par
  fichier validé par (mtime ns, taille) ; compaction déterministe des
  observations à chaque tour d’outils.
- **Streaming et télémétrie** : événements `chat://token` groupés (~24 ms /
  256 caractères, première delta immédiate), mises à jour de streaming des
  sous-agents sans réécriture SQLite à chaque lot, métriques `perf.lastTurn`
  (`totalMs`, `firstTokenMs`, `llmMs`, `toolsMs`, `llmCalls`, `contextTokens`,
  `iterations`) et journal `GLM_PERF`.

### Vérifié
- `cargo test --workspace` : **812 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (430 tests) OK ;
  `pnpm e2e` (89 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.45.0-1-x86_64.pkg.tar.zst` (`24 372 369` octets, SHA256
  `5229b3e51d1667bc7c673dcb033bcda4e1c3892d32afcbe4cc2479f66c47d908`) ;
- `GLM-Desktop_2.45.0_amd64.AppImage` (`125 987 320` octets, SHA256
  `8d05f3d1219edd8e50146a027cb9756577f552739c1f8bf92367bd6446b7ba09`) ;
- `glm-desktop-2.45.0.cdx.json` (SBOM CycloneDX 1.5, **1348 composants** :
  633 Rust, 715 npm ; `899 956` octets, SHA256
  `2a5b0def10c3b905c3fc70bd4fe6223eada2115ff4303535954797ccfcdf0c77`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.45.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.45.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.45.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.45.0-1`, `glm --version` →
  `glm 2.45.0`).

## [2.44.0] — 2026-12-28

### Modifié
- **Task Engine unique** : moteur unique `task_engine.rs` pour les tâches de
  code en arrière-plan et les rôles Dots, avec budget par défaut de 10
  itérations, échéance de 120 s (`tasks.timeoutSecs`, 15–600 s), annulation
  propagée et exécution parallèle des lectures sûres (`read_file`,
  `list_directory`, `grep_search`, `git_*`, `web_search`, `rag_search`…).
- **Dots = rôles experts consultatifs** : `delegate_to_bot` et le lancement
  des bots comme sous-agents sont supprimés ; `consult_bot` effectue un seul
  appel court (30 s max) au modèle actif, sans outils, sans boucle et sans
  attente, avec la persona et les mémoires du rôle et un contexte de
  conversation compact. Le prompt système n’impose plus de déléguer.
- **Tâches de code** : le panneau des sous-agents devient « Tâches de code »
  et la Botothèque présente des rôles experts ; les cartes du chat affichent
  les consultations Dots rapides. Le moteur des sous-agents partage désormais
  la boucle et l’exécution d’outils du Task Engine, les tâches refusant les
  anciens rôles `bot:*`, et la synthèse finale n’est plus appelée lorsque le
  modèle a déjà produit une réponse.

### Vérifié
- `cargo test --workspace` : **809 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (430 tests) OK ;
  `pnpm e2e` (89 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.44.0-1-x86_64.pkg.tar.zst` (`24 360 869` octets, SHA256
  `97b0bd25c2d5cba67f842eba4bdf5cde8e4097e2f878c9c06ed1fc4053f99aec`) ;
- `GLM-Desktop_2.44.0_amd64.AppImage` (`125 975 032` octets, SHA256
  `4d4a450f1836209a0a451700df92d07f9445af122db37064002aa954c9b182b7`) ;
- `glm-desktop-2.44.0.cdx.json` (SBOM CycloneDX 1.5, **1348 composants** :
  633 Rust, 715 npm ; `899 956` octets, SHA256
  `e6a2b1d47e7a085e6e4de42e997aec823a75efc66f27554e910863562b219a04`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.44.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.44.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.44.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.44.0-1`, `glm --version` →
  `glm 2.44.0`).

## [2.43.1] — 2026-12-28

### Corrigé
- **Raccourci terminal** : le raccourci global d’ouverture du terminal
  (``Ctrl + ` `` par défaut) bascule désormais sur la vue chat si nécessaire
  (le panneau n’est affiché que dans cette vue) et rouvre le panneau même
  lorsqu’il était déjà ouvert mais masqué ou replié.
- **Claviers AZERTY** : la détection du raccourci utilise aussi la touche
  physique `Backquote` (`event.code`), ce qui permet à `Ctrl + ²` d’ouvrir le
  terminal comme ``Ctrl + ` `` sur QWERTY.

### Vérifié
- `cargo test --workspace` : **808 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (430 tests) OK ;
  `pnpm e2e` (87 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.43.1-1-x86_64.pkg.tar.zst` (`24 341 851` octets, SHA256
  `c7efd6de92113f8e6022b2abe240f4f61c6a6b02f388c90afb925eaab0a48154`) ;
- `GLM-Desktop_2.43.1_amd64.AppImage` (`125 966 840` octets, SHA256
  `64c548f9b372f05c40f3c49dfb0b55ade9236f002b8820eb54e484e1f4cdda30`) ;
- `glm-desktop-2.43.1.cdx.json` (SBOM CycloneDX 1.5, **1348 composants** :
  633 Rust, 715 npm ; `899 956` octets, SHA256
  `1ed646b223511100ff8c87ee45762882d8865f6ba23207aaf717c2b652326c22`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.43.1-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.43.1` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.43.1-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.43.1-1`, `glm --version` →
  `glm 2.43.1`).

## [2.43.0] — 2026-12-28

### Ajouté
- **Studio — commit Git supervisé** : indexation/désindexation des fichiers
  modifiés, prévisualisation du diff indexé, message et option `amend`,
  confirmation explicite (`approved: true`), refus des fichiers sensibles et
  des conflits, hooks Git exécutés normalement, erreurs remontées et
  rafraîchissement statut/historique ; aucun push automatique
  (`studio_git_stage`, `studio_git_unstage`, `studio_git_commit`).
- **Prompts à variables** : syntaxe `{{nom}}` et `{{nom|défaut}}`, formulaire
  de remplissage à l'insertion dans le composeur, aperçu du prompt final et
  mémorisation des dernières valeurs par prompt ; compatible recherche, tags,
  export/import JSON et bibliothèque des automatisations.
- **Archive complète de conversation (`.zip`)** : export
  `transcript.md` + `manifest.json` structuré (messages, raisonnement, appels
  d'outils, métadonnées, pièces jointes) + fichiers joints ; réimport avec
  aperçu, détection des doublons, copie forcée optionnelle et restauration des
  pièces jointes dans la session.
- **Connecteur RSS / Atom** (16e connecteur) : URL de flux, intervalle
  configurable (5–1 440 min), test sans secret, déduplication des entrées,
  extraction titre/lien/résumé/date, journal de synchronisation et événements
  `read_feed` exploitables par les automatisations.
- **Profil portable `.glmprofile` étendu (v2)** : compétences personnalisées,
  modèles de missions et automatisations (sans secrets) en plus des réglages,
  bots, prompts et rôles ; aperçu détaillé avant import, choix fusion ou
  remplacement, conservation des secrets locaux.

### Modifié
- OpenAPI 3.1 (`2.43.0`, schéma 50 inchangé), `docs/PROVIDERS.md`,
  `docs/ARCHITECTURE.md`, README FR/EN, manuel/PDF (36 pages) et pages `.io`
  mis à jour ; tests Rust/Vitest/E2E 2.43 ajoutés.

### Vérifié
- `cargo test --workspace` : **808 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (430 tests) OK ;
  `pnpm e2e` (86 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.43.0-1-x86_64.pkg.tar.zst` (`24 341 535` octets, SHA256
  `add5f46f7d3cc6506c1537a59484c80d77c9f5a974f5d0d19fb537b3de784515`) ;
- `GLM-Desktop_2.43.0_amd64.AppImage` (`125 966 840` octets, SHA256
  `945879db72cfee207b07ed32853f95cf43f37cfeb014943ef01b1d00d30a9519`) ;
- `glm-desktop-2.43.0.cdx.json` (SBOM CycloneDX 1.5, **1348 composants** :
  633 Rust, 715 npm ; `899 956` octets, SHA256
  `6aebb1b72a3c0cd217dff89411697e94581395f848ea899e710fb719af482724`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.43.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.43.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.43.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.43.0-1`, `glm --version` →
  `glm 2.43.0`).

## [2.42.0] — 2026-12-28

### Ajouté
- **Raccourcis clavier personnalisables** : module `lib/shortcuts.ts`
  (actions, combinaisons canoniques `Mod+…`, capture clavier, formatage,
  détection des conflits), store `useShortcutsStore` persisté via
  `shortcuts.<action>`, dispatch global unique dans `App.tsx` (navigation,
  palette, modèle, terminal, recherche, comparateur, verrouillage…), éditeur
  dans Réglages → Raccourcis (capture, réinitialisation individuelle/globale).
- **Centre de stockage** : module `storage` (`storage_report`,
  `storage_purge`) avec répartition base SQLite + WAL, sauvegardes,
  snapshots, pièces jointes, images, pages web, cache d’embeddings
  (`embedding_cache_stats`/`clear_embedding_cache`) et index de code
  (`code_index_storage_estimate`/`clear_code_index`) ; purge sélective
  (embeddings, index de code, pièces jointes orphelines), rapport copiable,
  UI Réglages → Données et contrôle `storage` dans le rapport de support.
- **Studio — recherche et remplacement global** :
  `Workspace::search_content` / `replace_content` (texte ou regex, casse,
  exclusions et secrets filtrés, approbation explicite obligatoire),
  commandes `studio_search_content` / `studio_replace_content`, dialogue
  avec résultats groupés cliquables et confirmation avant remplacement.
- **Documents — capture de pages web** : schéma SQLite **v50**
  (`documents.source_url`), commande `documents_ingest_url` (validation URL,
  extraction via `web::fetch_page`, snapshot Markdown local dans
  `web-documents/`, indexation et métadonnées), suppression du snapshot avec
  le document, bouton « Ajouter une URL » et lien source ouvrable.
- **Accueil « Reprendre »** : composant `HomeDashboard` sur le chat vide
  (conversations récentes, missions en cours/planifiées, documents récents,
  dépense du jour, actions rapides), réglage `appearance.homeDashboard`
  désactivable dans Réglages → Apparence.

### Modifié
- OpenAPI 3.1 (`2.42.0`, schéma 50), `docs/HEADLESS.md`,
  `docs/ARCHITECTURE.md`, README FR/EN, manuel/PDF (36 pages) et pages `.io`
  mis à jour ; tests Rust/Vitest/E2E 2.42 ajoutés.

### Vérifié
- `cargo test --workspace` : **801 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (421 tests) OK ;
  `pnpm e2e` (81 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.42.0-1-x86_64.pkg.tar.zst` (`24 180 082` octets, SHA256
  `90e647ffdc55b35c3e2b032dd4382a9c3fc71fb87bd64ef680964495e3a561c5`) ;
- `GLM-Desktop_2.42.0_amd64.AppImage` (`125 819 384` octets, SHA256
  `b2ebe323d1359e03b14bc40fd6f33a8332df3d250cef83a68c804cbf7527758b`) ;
- `glm-desktop-2.42.0.cdx.json` (SBOM CycloneDX 1.5, **1348 composants** :
  633 Rust, 715 npm ; `899 956` octets, SHA256
  `7d26bc1a970e94008dd6594931c06ce88d15640c5a941a438ad312a3b9aaff9a`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.42.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.42.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.42.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.42.0-1`, `glm --version` →
  `glm 2.42.0`).

## [2.41.0] — 2026-12-28

### Ajouté
- **Verrouillage de l’application** : module `app_lock` avec phrase secrète
  (≥ 8 caractères) dans le Secret Service, réglages
  `security.appLockEnabled`/`security.appLockIdleMin`, commandes
  `app_lock_status`, `app_lock_enable`, `app_lock_disable`,
  `app_lock_verify` (tentatives répétées ralenties) ; écran de verrouillage,
  verrouillage manuel (barre latérale et palette Ctrl+K), verrouillage
  automatique après inactivité (1–120 min) et au démarrage, configuration
  dans Réglages → Confidentialité.
- **Missions planifiées** : schéma SQLite **v49** (`scheduled_missions`) et
  module `db_scheduled_missions` ; commandes `mission_schedule_create`,
  `mission_schedule_list`, `mission_schedule_cancel`,
  `mission_schedule_reschedule` ; boucle de planification persistante
  (`mission://scheduled`) lançant le plan exact à l’échéance et au
  redémarrage ; bouton « Planifier » dans l’aperçu du plan et panneau
  « Missions planifiées » (report, annulation, lien vers la mission).
- **Webhooks sortants** : action d’automatisation `webhook`
  (`actionConfig.url`, `timeoutSec`), envoi POST JSON avec contexte du
  déclencheur, jeton Bearer stocké dans le Secret Service
  (`automation-outgoing/<id>`), audit et historique des runs, test
  `automation_outgoing_test`, gestion du jeton (statut, définition,
  effacement) et champs dédiés dans la fiche d’automatisation.
- **Collections de documents** : schéma **v49** (`document_tags`),
  `Document.tags` normalisé (minuscules, 8 max, 32 caractères),
  `documents_set_tags`/`documents_bulk_tag` (ajouter, retirer, remplacer),
  filtre par collection dans Documents, filtres SQL
  `search_document_chunks_fts_collection` et
  `document_chunk_vectors_collection`, réglage `documents.autoRagCollection`
  appliqué à l’auto-RAG, aux passages injectés et à `rag_search` (argument
  `collection` optionnel).
- **Comparateur de modèles** : module `compare` (`CompareManager`,
  `model_compare_start`, `model_compare_cancel`,
  `model_compare_save_session`) avec événements `compare://delta` et
  `compare://done` ; modal côte à côte (streaming simultané, latence,
  premier jeton, jetons, coût indicatif), annulation, copie et
  « Continuer dans une conversation », accessible depuis la barre
  supérieure et la palette Ctrl+K.

### Modifié
- OpenAPI 3.1 (`2.41.0`, schéma 49), `docs/HEADLESS.md`,
  `docs/ARCHITECTURE.md`, README FR/EN, manuel/PDF (36 pages) et pages `.io`
  mis à jour ; tests Rust/Vitest/E2E 2.41 ajoutés.

### Vérifié
- `cargo test --workspace` : **797 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (414 tests) OK ;
  `pnpm e2e` (76 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.41.0-1-x86_64.pkg.tar.zst` (`24 129 409` octets, SHA256
  `fea1ac7da611fd570a048f7e65ab5ba358ca36fb9a12024797b7a09ca0e95003`) ;
- `GLM-Desktop_2.41.0_amd64.AppImage` (`125 766 136` octets, SHA256
  `b241f3b6c2f474dda65d59a663c798c3a46b2eb062d69af4b14b782b6b97a5b1`) ;
- `glm-desktop-2.41.0.cdx.json` (SBOM CycloneDX 1.5, **1348 composants** :
  633 Rust, 715 npm ; `899 956` octets, SHA256
  `81561a7f4d48d4dcb19e0ba0e87e853c164db11a811bff3a89843c687c7e4784`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.41.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.41.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.41.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.41.0-1`, `glm --version` →
  `glm 2.41.0`).

## [2.40.0] — 2026-12-28

### Ajouté
- **Gestionnaire de modèles locaux Ollama** : module `ollama_manager`
  (`ollama_manager_status` : modèles installés avec taille, paramètres,
  quantification, famille, date, capacités et espace disque total ;
  `ollama_pull_start` streame `/api/pull` en NDJSON avec événement
  `ollama://pull` et annulation `ollama_pull_cancel` ; `ollama_model_delete` ;
  `ollama_model_test` via `/api/generate`). UI dans Réglages → Modèles &
  Providers : téléchargement avec progression/annulation, test rapide,
  suppression confirmée, recommandations VRAM et commande `ollama pull`.
- **Instructions de projet `AGENTS.md`** : module `project_instructions`
  (lecture `.glm/AGENTS.md` prioritaire puis `AGENTS.md`, limite 32 Ko,
  troncature d'injection 16 000 caractères), commandes
  `project_instructions_get`/`project_instructions_save`, éditeur dans le
  menu du dossier de travail avec indicateur actif, injection dans le prompt
  système du chat et dans le planificateur de missions
  (`plan_mission_with_provider_with_context`).
- **Conversations épinglées et archivées** : schéma SQLite **v48**
  (`sessions.pinned_at`, `sessions.archived_at`), commandes
  `session_set_pinned`/`session_set_archived`, section « Épinglées », filtre
  Actives/Archivées, actions dans la barre latérale et recherche couvrant
  aussi les conversations archivées.
- **Documents — dossiers surveillés** : table **v48** `watched_folders` et
  module `watched_folders` (scan récursif borné à 500 fichiers/dossier, 8
  niveaux, dossiers techniques ignorés, indexation incrémentale par
  taille/mtime, suppression des documents dont le fichier a disparu,
  compteurs ajout/mise à jour/suppression/échec, erreurs enregistrées) ;
  commandes `documents_watch_list/add/remove/set_enabled/scan`, boucle
  automatique au démarrage (≈ 8 s) puis toutes les
  `documents.watchIntervalMin` minutes (défaut 15) et section Réglages →
  Documents & RAG (ajout, activation, scan manuel, retrait confirmé).
- **Doctor enrichi et rapport de support** : module `support_report`
  (contrôles application, base SQLite, permissions, espace disque
  `statvfs`, Ollama, providers sans secrets, sauvegardes, documents/dossiers
  surveillés, MCP) ; commande `support_report` renvoyant contrôles et rapport
  Markdown/JSON expurgé ; `DoctorDialog` affiche les contrôles, copie/exporte
  le rapport et relance la réindexation des documents.

### Modifié
- **Dépendances** : actions GitHub (`checkout@v7`, `setup-node@v7`,
  `pnpm/action-setup@v6`), groupes pnpm patch/minor
  (`lucide-react`, `shiki`, `@tanstack/react-virtual`, `zustand`, `jsdom`,
  `@types/react`, `@playwright/test`, `@tauri-apps/cli`, CodeMirror,
  `chart.js`, `immer`, `typescript-eslint`…) et patch Cargo
  (`thiserror`, `tauri`, etc.) ; bundle UI Galerie reconstruit et re-signé
  Minisign.
- OpenAPI 3.1 (`2.40.0`, schéma 48), `docs/HEADLESS.md`,
  `docs/ARCHITECTURE.md`, README FR/EN, manuel/PDF (36 pages) et pages `.io`
  mis à jour ; tests Rust/Vitest/E2E 2.40 ajoutés.

### Vérifié
- `cargo test --workspace` : **788 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (410 tests) OK ;
  `pnpm e2e` (71 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.40.0-1-x86_64.pkg.tar.zst` (`24 027 855` octets, SHA256
  `59b2e8424937eec4ea759d8f4ef68a1bdc7794af18619a9cfdbc13cc7fd9b425`) ;
- `GLM-Desktop_2.40.0_amd64.AppImage` (`125 622 776` octets, SHA256
  `b3fb4a9f61f9c761b9888fb0e5ab01b45ede17d38ee27310f671094b9bb532b1`) ;
- `glm-desktop-2.40.0.cdx.json` (SBOM CycloneDX 1.5, **1348 composants** :
  633 Rust, 715 npm ; `899 956` octets, SHA256
  `7b4eb02d39f9e5a4ef5b15e204057bd030aced632a3882469147e34cca5e0da1`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.40.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.40.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.40.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.40.0-1`, `glm --version` →
  `glm 2.40.0`).

## [2.39.0] — 2026-12-27

### Ajouté
- **Snapshots de maintenance** : `list_maintenance_snapshots_at` (rétention
  `backup.snapshotKeep` 1–20, défaut 5, préfixes `glm-precompact-` et
  `glm-pre-migration-`), résolution sûre par nom, commandes
  `maintenance_snapshots_list`, `maintenance_snapshot_inspect`,
  `maintenance_snapshot_restore` (`Db::restore_snapshot` Overwrite),
  `maintenance_snapshot_export`, `maintenance_snapshot_delete` et section
  Réglages → Données (inspecter, restaurer, exporter, supprimer, rétention).
- **Rétention des données** : `RetentionPolicy`/`RetentionCounts`,
  `Db::retention_preview`, `Db::apply_retention` (sessions/messages, audit,
  livraisons webhook, demandes API traitées, images et fichiers associés),
  commandes `retention_preview`/`retention_purge`, purge automatique au
  démarrage et UI Réglages → Confidentialité (durées en jours, aperçu,
  purge confirmée).
- **Documents — sélection multiple et tri** : `documents_reindex` accepte
  `document_ids`, `documents_delete_many` supprime une sélection ; UI avec
  cases à cocher, barre d'actions groupées (réindexer/supprimer), tri
  nom/date/taille/type et filtre par statut, virtualisation conservée.
- **Webhooks — conditions de déclenchement** : `WebhookCondition`,
  `parse_webhook_conditions`, `evaluate_webhook_conditions` (chemins JSON,
  opérateurs equals/contains/startsWith/exists, 20 règles max) évaluées
  avant exécution ; réponse 202 `{ignored:true, reason}`, colonne
  `webhook_deliveries.skipped_reason` (schéma **v47**), éditeur de
  conditions dans la fiche et motif « ignoré par condition » dans le journal.
- **Missions — modèles étiquetés et bibliothèque** : colonne
  `mission_templates.tags` (schéma **v47**), normalisation 8 tags max,
  recherche/filtre par étiquette, export/import JSON de toute la
  bibliothèque (`lib/missionPlan.ts`), lancement direct d'un modèle chargé
  (`template-launch`) et copie des tags à la duplication.
- **Palette — actions directes** : action rapide dynamique
  `action:mission-requests` (compteurs file/échecs, ouverture du panneau
  Missions), `action:clear-documents-history`, bouton « Lancer » sur les
  automatisations activées (`automation_run_now` + rechargement du store)
  et événements `glm:open-mission-requests` / `glm:documents-history-cleared`.

### Modifié
- OpenAPI 3.1 (`2.39.0`, schéma 47), `docs/HEADLESS.md`,
  `docs/ARCHITECTURE.md`, README FR/EN, manuel/PDF (36 pages) et pages `.io`
  mis à jour ; tests Rust/Vitest/E2E 2.39 ajoutés.

### Vérifié
- `cargo test --workspace` : **776 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (399 tests) OK ;
  `pnpm e2e` (66 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.39.0-1-x86_64.pkg.tar.zst` (`23 832 333` octets, SHA256
  `d5b57ad145c02dd6aa8431e1cea34bd28c0d8f7e9c26bc0ea69564f85bc17f5d`) ;
- `GLM-Desktop_2.39.0_amd64.AppImage` (`125 450 744` octets, SHA256
  `86da7c9498183e7bec2c410111713a23b008a92d3380f577dd2751754b107a4d`) ;
- `glm-desktop-2.39.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm ; `912 464` octets, SHA256
  `0f3e767b8d3c4a4b5574355598b965e8bedf453fcbe7321e82a6dc43357f6967`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.39.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.39.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.39.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.39.0-1`, `glm --version` →
  `glm 2.39.0`).

## [2.38.0] — 2026-12-27

### Ajouté
- **File headless — relance et suivi** : `Db::requeue_mission_request`
  (`failed`/`canceled` → `queued`, erreur et mission effacées),
  `POST /v1/mission-requests/{id}/retry` (portée `missions`), commande Tauri
  `mission_request_retry` ; le panneau « Demandes API » filtre par statut,
  ouvre la mission liée (`missionId`) et propose « Relancer ».
- **Missions — comparateur de plans et modèles gérables** :
  `diffPlanTasks` (tâches ajoutées/supprimées/modifiées, champs agent, prompt,
  acceptation, dépendances, périmètre fichiers, objectif/acceptation) affiché
  dans l'aperçu ; schéma SQLite **v46** (`mission_templates.updated_at`,
  `usage_count`, `last_used_at`), `Db::get_mission_template`,
  `update_mission_template`, `mark_mission_template_used` et commandes
  `mission_template_update`, `mission_template_duplicate`,
  `mission_template_mark_used` (renommage/mise à jour, duplication, compteur
  et dernière utilisation).
- **Webhooks — journal filtrable et rejeu groupé** :
  `list_webhook_deliveries_filtered` (statut succès/échec, date),
  `prune_webhook_deliveries` ; commandes `automation_webhook_deliveries`
  (filtres statut HTTP et période), `automation_webhook_replay_failures`
  (rejeu séquentiel des échecs avec payload, résumé
  `attempted/succeeded/failed`) et `automation_webhook_deliveries_prune`
  (> 30 jours) ; copie de l'ID et du payload dans l'historique.
- **Documents/RAG — par type et export** : filtre `kind` dans
  `documents_search` (`search_document_chunks_fts_scoped`,
  `document_chunk_vectors_scoped`), résultats regroupés par document avec
  compteurs, export Markdown (`lib/documentsExport.ts`) et effacement de
  l'historique des recherches.
- **Plugins — portabilité du stockage** : `serializePluginStorage`,
  `parsePluginStorageFile` et `importPluginStorage` (modes fusion/remplacement,
  validation clés/valeurs, quota 50 000 atomique) ; boutons Exporter/Importer
  JSON dans Réglages → Plugins.
- **Palette — favoris et historique** : étoile d'épinglage des actions rapides,
  filtre « Favoris uniquement », section « Récents » (5 dernières actions),
  préférences persistées (`lib/palettePrefs.ts`).

### Modifié
- OpenAPI 3.1 (`2.38.0`, `POST /v1/mission-requests/{id}/retry`, schéma 46),
  `docs/HEADLESS.md`, `docs/ARCHITECTURE.md`, README FR/EN, manuel/PDF
  (36 pages) et pages `.io` mis à jour ; tests Rust/Vitest/E2E 2.38 ajoutés.

### Vérifié
- `cargo test --workspace` : **773 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (393 tests) OK ;
  `pnpm e2e` (61 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.38.0-1-x86_64.pkg.tar.zst` (`23 783 942` octets, SHA256
  `653d6a841bf9b621b1b8cc4aa37b4009ed64d65e701e41eb9ffdc5d1b75b33c4`) ;
- `GLM-Desktop_2.38.0_amd64.AppImage` (`125 417 976` octets, SHA256
  `6ff3e2edba2d2cb19f129fab384e2fa9e0e58fb84ba112e8ca41528fead6983e`) ;
- `glm-desktop-2.38.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm ; `912 464` octets, SHA256
  `d64b259fc2642a5f831db2112dd9904f56a9998535437463998a1c9a014cf7f1`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.38.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.38.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.38.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.38.0-1`, `glm --version` →
  `glm 2.38.0`).

## [2.37.0] — 2026-12-27

### Ajouté
- **File de missions headless — pilotage** : `GET /v1/mission-requests?status=&limit=`
  (portée `read`), `POST /v1/mission-requests/{id}/cancel` (portée `missions`,
  uniquement `queued` → `canceled`), purge automatique des demandes traitées
  (200 dernières / 30 jours) et panneau « Demandes API » dans la vue Missions
  (statut, objectif, dépôt, erreur, annulation, rafraîchissement périodique).
- **Missions — modèles de plans et édition complète** : schéma SQLite **v45**
  (`mission_templates`), commandes `mission_template_save/list/delete` ;
  l'aperçu édite le périmètre fichiers (`filesScope`), duplique les tâches,
  valide localement le DAG (ids, agents, prompts, dépendances, cycles),
  réinitialise le plan d'origine et exporte/importe le plan en JSON.
- **Données — compaction sûre** : `backup_compact` crée un instantané
  `backups/glm-precompact-<ms>.db` (rotation des 5 derniers) avant
  `VACUUM` + `ANALYZE` + `PRAGMA wal_checkpoint(TRUNCATE)` et renvoie durée,
  tailles base/WAL avant/après et sauvegarde ; affichage détaillé dans
  Réglages → Données.
- **Plugins — stockage éditable et purge orpheline** : `setPluginStorageValue`,
  `getPluginStorageValue`, `pluginStorageNamespaces` et
  `purgeOrphanPluginStorage` ; l'UI modifie/ajoute des clés (10 000
  caractères/valeur, quota 50 000) et purge les namespaces des plugins
  désinstallés.
- **Documents/RAG — recherche ciblée** : filtre `documentId` dans
  `documents_search` (`search_document_chunks_fts_filtered`,
  `document_chunk_vectors_filtered`), case « Ce document uniquement », choix
  topK 5/8/20, historique des 5 dernières recherches, surlignage de l'extrait
  cité et bouton « Copier la référence » (`fichier · page · section · chunk #n`).
- **Palette — actions rapides** : « Basculer le mode Essentiel / Avancé »
  (`toggleInterfaceMode`), « Basculer la langue (FR / EN) » et « Réglages :
  Voix » (en plus de « Réglages : Serveur local ») ; les actions rapides ne
  sont plus tronquées à 8 éléments.

### Modifié
- OpenAPI 3.1 (`2.37.0`, `/v1/mission-requests`, `/v1/mission-requests/{id}/cancel`,
  schéma 45), `docs/HEADLESS.md`, `docs/ARCHITECTURE.md`, README FR/EN,
  manuel/PDF (36 pages) et pages `.io` mis à jour ; tests Rust/Vitest/E2E 2.37
  ajoutés.

### Vérifié
- `cargo test --workspace` : **773 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (386 tests) OK ;
  `pnpm e2e` (56 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.37.0-1-x86_64.pkg.tar.zst` (`23 754 306` octets, SHA256
  `b4cf2ba326dd361a2ac1cc507b637287d84e826a2510e1ad333bb9d0822fbc7e`) ;
- `GLM-Desktop_2.37.0_amd64.AppImage` (`125 360 632` octets, SHA256
  `aecc0589791a7954401272fd6dd3cb6b1c433329d8b84ecda2c364abca85702d`) ;
- `glm-desktop-2.37.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm ; `912 464` octets, SHA256
  `b81574d8b266e6b3357bfe171bf86e16983d06477a31a122e983f87c205c51ed`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.37.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.37.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.37.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.37.0-1`, `glm --version` →
  `glm 2.37.0`).

## [2.36.0] — 2026-12-27

### Ajouté
- **API headless — file de missions consommée par le desktop** : schéma SQLite
  **v44** ajoutant `mission_requests` (`id`, `repo`, `goal`, `acceptance`,
  `verify_command`, `budget_usd`, `status`, `mission_id`, `error`,
  `created_at`, `processed_at`) et son index ; `Db::enqueue_mission_request`,
  `get_mission_request`, `list_pending_mission_requests`,
  `finish_mission_request`. Dans `glm serve`, `POST /v1/missions` valide le
  payload et renvoie `202 Accepted` avec `requestId` au lieu de 501 ;
  nouvel endpoint `GET /v1/mission-requests/{id}` (portée `read`).
  `MissionManager::process_queued_requests` est exécuté au démarrage et à
  chaque tick des automatisations, lance les missions et clôture les demandes
  en `accepted` (`missionId`) ou `failed` (`error`).
- **Missions — édition du plan dans l'aperçu** : chaque tâche est modifiable
  (agent, prompt, acceptation, dépendances), ajout/suppression de tâches,
  bouton de lancement bloqué tant que le plan est invalide ou sans commande de
  vérification ; le backend valide le plan édité (`validate_plan` : DAG,
  dépendances, cycles, agents autorisés) avant `start_prepared`.
- **Données — optimisation de la base** : `Db::compact_database` exécute
  `PRAGMA integrity_check`, `VACUUM`, `ANALYZE` puis contrôle l'intégrité et
  renvoie `DatabaseCompactReport` ; commande Tauri `backup_compact` et bloc
  « Optimisation de la base » dans Réglages → Données (taille avant/après,
  espace libéré).
- **Plugins — stockage clé par clé** : `pluginStorageKeys` et
  `removePluginStorageKey` listent les clés namespacées avec leur taille et
  permettent leur suppression individuelle depuis Réglages → Plugins (en plus
  de « Vider le stockage »).
- **Documents/RAG — recherche plus lisible** : les termes recherchés sont
  surlignés dans les extraits (`<mark>`), chaque carte de résultat est
  cliquable et accessible au clavier pour sélectionner la citation (bouton
  d'ouverture externe conservé) et un bouton « Copier l'extrait » copie chaque
  résultat.
- **Palette — actions rapides** : « Aperçu de plan de mission » (ouvre Missions
  et la modale via `glm:open-mission-plan-preview`), « Réglages : Plugins »,
  « Réglages : Données » et « Basculer le thème » (cycle sombre/clair/OLED).

### Modifié
- OpenAPI 3.1 (`2.36.0`, `/v1/mission-requests/{id}`, réponse 202 de
  `POST /v1/missions`), `docs/HEADLESS.md`, `docs/ARCHITECTURE.md`, README
  FR/EN, manuel/PDF et pages `.io` mis à jour ; tests Rust/Vitest/E2E 2.36
  ajoutés.

### Vérifié
- `cargo test --workspace` : **770 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (379 tests) OK ;
  `pnpm e2e` (52 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.36.0-1-x86_64.pkg.tar.zst` (`23 701 487` octets, SHA256
  `dc215304d7123e20778837690fb72259b2d9136603846aeb7d77d0c39181908a`) ;
- `GLM-Desktop_2.36.0_amd64.AppImage` (`125 331 960` octets, SHA256
  `2035f74bc3de817d74aa7c7d9c585b997902c057008833058fa1a21d9b17530a`) ;
- `glm-desktop-2.36.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm ; `912 464` octets, SHA256
  `e645571bb880dde6849252136a41ba9bf84f31bb8611a89a558b8c26ab6ca057`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.36.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.36.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.36.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.36.0-1`, `glm --version` →
  `glm 2.36.0`).

## [2.35.0] — 2026-12-27

### Ajouté
- **Missions — plan prévisualisé exécuté à l'identique** :
  `MissionManager::start_prepared`/`start_with_plan` valident et lancent le
  plan fourni sans second appel au planificateur (aucun double coût) ; la
  commande `mission_start_with_plan` est utilisée par la modale d'aperçu et la
  critique peut être relancée seule via `mission_preview_critique`
  (`missions::critique_plan_preview`, bouton « Relancer la critique »).
- **Webhooks — rejeu des livraisons** : schéma SQLite **v43** ajoutant
  `webhook_deliveries.payload` (JSON assaini, expurgé, borné à 4 000
  caractères) ; `automation_webhook_delivery_replay` renvoie une requête HTTP
  locale réelle avec le payload stocké et le jeton ; la fiche affiche le
  payload et un bouton « Rejouer » par livraison.
- **Documents/RAG** : commande `documents_chunk` et
  `Db::document_chunk_content` ; le bandeau de citation charge et affiche
  l'extrait cité avec bouton « Copier l'extrait » ; les résultats de recherche
  Documents sélectionnent la citation (bouton d'ouverture externe conservé).
- **Voix** : sélecteur des voix Piper installées (`list_piper_voices`) avec
  bouton Rafraîchir ; l'échantillon transmet la voix choisie en `voiceId` à
  `voice_speak_text`.
- **API headless** : `POST /v1/missions/{id}/resume` (portée `missions`,
  desktop via `resume_failed`, 501 explicite dans `glm serve`),
  `GET /v1/audit/verify` (portée `read`, rapport `verify_audit_chain`) et
  `/health` enrichi (`schemaVersion`, nombre de missions et d'automatisations).
- **Recherche de messages** : navigation clavier `↑`/`↓` + `Entrée` dans les
  résultats de la barre latérale, hit actif surligné (`is-active`), compteur
  de résultats (`sidebar-search-count`) et fermeture/effacement par `Échap`.

### Modifié
- OpenAPI 3.1, `docs/HEADLESS.md`, `docs/ARCHITECTURE.md`, README FR/EN,
  manuel/PDF et pages `.io` mis à jour ; tests Vitest/E2E 2.35 et validations
  Rust ajoutés.

### Vérifié
- `cargo test --workspace` : **767 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (376 tests) OK ;
  `pnpm e2e` (49 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.35.0-1-x86_64.pkg.tar.zst` (`23 675 967` octets, SHA256
  `77347c2bf376e2e7477ab3f2c6513df19383dce75ca027e83dc5e9a38c3fb031`) ;
- `GLM-Desktop_2.35.0_amd64.AppImage` (`125 331 960` octets, SHA256
  `9f8aea15926cb0d70cc6922766b2aac698ba9ff2db38719a44251fafb49d8684`) ;
- `glm-desktop-2.35.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm ; SHA256
  `7d2108c4dc6edb41c17c8aaa21efcea249597f8cdf5bab2c1ae6de9ca8c20a8a`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.35.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.35.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.35.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.35.0-1`, `glm --version` →
  `glm 2.35.0`).

## [2.34.0] — 2026-12-27

### Ajouté
- **Missions — aperçu de plan à blanc** : commande `mission_plan_preview`
  (validation du dépôt Git, planificateur + critique LLM sans créer de
  worktree ni lancer d'agents, calcul `requiresVerification`) et commande
  `mission_start` pour lancer directement depuis la modale « Aperçu du plan »
  de la vue Missions (objectif, dépôt, acceptation, vérification ; garde-fou
  de commande de vérification si le plan modifie du code).
- **Automatisations** : bouton « Tester le webhook » (`automation_webhook_test`)
  qui envoie une requête HTTP POST réelle sur la boucle locale avec le jeton
  `X-GLM-Token` (livraison + audit enregistrés, résultat HTTP/durée affiché) ;
  lien « Ouvrir la mission » dans l'historique des runs d'action mission à
  partir de l'identifiant extrait du résumé.
- **Plugins** : Réglages → Plugins affiche l'occupation du stockage namespacé
  par plugin (`pluginStorageTotal`, quota 50 000 caractères) et un bouton
  « Vider le stockage » (`clearPluginStorage`).
- **API headless — audit des appels** : chaque appel API hors `/health` et
  `/v1/audit` est enregistré dans le journal d'audit scellé
  (`category = "api"`, méthode + route, statut HTTP, durée, libellé du jeton,
  jamais le secret) ; nouvel endpoint `GET /v1/audit?limit=` (portée `read`) ;
  le filtre Sécurité de l'UI Audit classe les événements `api`.
- **Voix** : Réglages → Voix lit un échantillon avec la voix et la vitesse
  configurées via `voice_speak_text` (lecture annulable) et ajoute un bouton
  d'arrêt `voice_speak_stop`.
- **RAG** : les sources auto-RAG et documentaires sont cliquables et ouvrent
  la vue Documents sur le document cité (`useDocumentsStore.citation`) avec
  bandeau de citation, chunk/page/section et ligne surlignée, bouton
  d'ouverture externe conservé dans le bandeau.

### Modifié
- OpenAPI 3.1 (`docs/openapi.yaml`), `docs/HEADLESS.md`,
  `docs/ARCHITECTURE.md`, README FR/EN, manuel/PDF et pages `.io` mis à jour ;
  nouveau test Rust de validation de dépôt Git, tests Vitest et E2E 2.34.

### Vérifié
- `cargo test --workspace` : **767 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (374 tests) OK ;
  `pnpm e2e` (49 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.34.0-1-x86_64.pkg.tar.zst` (`23 621 288` octets, SHA256
  `394aed57b4a1c701ec8c5eca25bb1010ca068723915d23440b287fbb1ba02cf7`) ;
- `GLM-Desktop_2.34.0_amd64.AppImage` (`125 274 616` octets, SHA256
  `030cd9787841ef0bc0f4aba9f42b6b4dbc53503360b40994e72a15735f7cc83a`) ;
- `glm-desktop-2.34.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm ; SHA256
  `930f7278c6901165a0083bc8a3bc6663d147e4dcab066f41973431d0b185f5ee`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.34.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.34.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.34.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.34.0-1`, `glm --version` →
  `glm 2.34.0`).

## [2.33.0] — 2026-12-27

### Ajouté
- **Recherche de messages actionnable** : un clic sur un résultat de la barre
  latérale ouvre la session, défile jusqu'au message ciblé via le virtualiseur
  et le surligne (`useChatStore.pendingMessage`/`jumpToMessage`,
  `is-nav-target` 2,4 s) ; bouton « Effacer les filtres » pour réinitialiser
  période et session.
- **Missions 4.0** : les constats de revue de diff et de vérification sont
  cliquables et ouvrent le Studio au `fichier:ligne` ; encart « Échecs
  restants » listant les tâches en échec avec reprise individuelle
  (`mission_resume` + `taskId`).
- **Webhooks utiles** : corps JSON validé, assaini (contrôles retirés), expurgé
  par `redact_sensitive`, borné à 4 000 caractères puis injecté dans le
  contexte du prompt ou de l'acceptation de mission ; chaque requête est
  enregistrée dans `webhook_deliveries` (statut HTTP, durée, run lié, erreur,
  taille), exposée par `automation_webhook_deliveries`, affichée dans la fiche
  (5 dernières livraisons) et tracée dans le journal d'audit
  (`category = "webhook"`, filtre Sécurité).
- **API headless** : `code_search` aligné sur toutes les relations
  (`symbols`, `semantic`, `file`, `references`, `snippet`, `ask`, `impact`,
  `context`) et `max_lines` via le module partagé `glm_memory::code_query` ;
  nouveaux endpoints `GET /v1/missions/{id}`,
  `POST /v1/missions/{id}/cancel` (annulation réelle desktop, passage SQLite
  `canceled` côté `glm serve`) et `GET /v1/automations/{id}` ;
  `ChatError::NotFound` mappe 404 `not_found` ; compteurs `/v1/usage`
  persistés dans SQLite (`server.usage`) et restaurés au redémarrage ;
  OpenAPI et exemples `curl` mis à jour.
- **Plugins UI v1** : quota total de 50 000 caractères par plugin
  (`PLUGIN_STORAGE_TOTAL_LIMIT`, `pluginStorageTotal`), commande
  `window.glmPlugin.storage.clear()` et exemple documenté
  (`docs/examples/plugin-ui-v1/`, `docs/PLUGIN_GUIDE.md`).
- **Palette 12 groupes** : groupe `actions` avec actions rapides « Nouvelle
  conversation », « Lancer une automatisation », « Réglages : Serveur local »
  et « Journal d'audit », toujours visible en mode Essentiel.

### Modifié
- **Schéma SQLite v42** : colonne `code_symbols.doc` persistant les docstrings
  (relues par `code_search_symbols`, `code_file_symbols`,
  `code_symbols_for_root`, `code_semantic_symbols` et formatées dans les
  résultats `code_search`) et table `webhook_deliveries` ; `CODE_INDEX_VERSION`
  passe à 2 pour une réindexation unique des index existants.
- `docs/ARCHITECTURE.md`, `docs/HEADLESS.md`, `docs/openapi.yaml`,
  `docs/PLUGIN_GUIDE.md`, README, manuel/PDF et pages `.io` mis à jour.

### Vérifié
- `cargo test --workspace` : **766 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (368 tests) OK ;
  `pnpm e2e` (46 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.33.0-1-x86_64.pkg.tar.zst` (`23 573 792` octets, SHA256
  `08c498bd96c4b1cc2c48645c5e8a0226221c3899db3ba76b3e0c3640e29b8ee5`) ;
- `GLM-Desktop_2.33.0_amd64.AppImage` (`125 258 232` octets, SHA256
  `02b2da0912f831aef713b28b17a48bd8408a83d23b4e01154e18b489ba85997f`) ;
- `glm-desktop-2.33.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm ; SHA256
  `fe93715d7e2cc9adac6e91194d70da1b1c1068c71eca08104516bebb38b5433f`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.33.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.33.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.33.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.33.0-1`, `glm --version` →
  `glm 2.33.0`).

## [2.32.0] — 2026-12-27

### Ajouté
- **API plugins UI v1 complète** : `window.glmPlugin.invoke(command, args)`
  soumis à la même allowlist que le shim Tauri, purge automatique du stockage
  namespacé (`clearPluginStorage`) à la désinstallation d'un plugin.
- **Missions 4.0 — finitions** : interrupteurs `missions.planCritique` et
  `missions.diffReview` dans Réglages → Général, légende accessible des
  statuts du graphe DAG, focus clavier DAG → carte de tâche et reprise ciblée
  d'une seule tâche échouée (`mission_resume` avec `taskId`, champ
  `MissionState::selective_resume` sans replan automatique).
- **Webhooks locaux durcis** : limite de débit glissante (30 requêtes/min par
  automatisation, HTTP 429), corps limité à 64 Kio, état du serveur
  (`WebhookStatus` : port actif, erreur de conflit), commandes
  `automation_webhook_status` et `automation_webhook_restart` avec changement
  de port à chaud depuis la fiche d'automatisation, bandeau de statut global
  et bouton Relancer dans la vue Automatisations.
- **API headless** : `glm serve` exécute réellement les automatisations
  d'action `prompt` via `POST /v1/automations/{id}/run` (origine `api`,
  historique SQLite) ; `POST /v1/missions` et l'action `mission` répondent
  `501 not_implemented` avec message explicite ; `GET /v1/usage` expose les
  requêtes, erreurs, la ventilation `endpoints` par jeton et la dernière
  utilisation ; spécification OpenAPI 3.1 `docs/openapi.yaml` et exemples
  `curl` dans `docs/HEADLESS.md`.
- **Palette et recherche** : les actions Git de la palette exécutent l'action
  réelle dans le Studio (onglet/section Statut, Diff, Historique, Branches) ;
  les symboles de code ouvrent le fichier à la ligne ciblée (révélation et
  sélection CodeMirror) ; filtres de recherche période/session persistés dans
  `localStorage` et raccourci global `Ctrl+Shift+S` pour ouvrir la recherche.

### Modifié
- **Schéma SQLite v41** : table `code_index_meta` (version de format d'index
  par racine) ; `index_repository` ne réindexe plus à chaque passe les dépôts
  légitimement dépourvus de références et marque la racine comme à jour.
- `docs/ARCHITECTURE.md`, `docs/HEADLESS.md`, `docs/PLUGIN_GUIDE.md`, README,
  manuel/PDF et pages `.io` mis à jour.

### Vérifié
- `cargo test --workspace` : **762 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (367 tests) OK ;
  `pnpm e2e` (44 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.32.0-1-x86_64.pkg.tar.zst` (`23 476 116` octets, SHA256
  `bbb23f0703a377c216f050794e31f6595009528a3f8357368b8ac02e8ba522a3`) ;
- `GLM-Desktop_2.32.0_amd64.AppImage` (`125 225 464` octets, SHA256
  `85fb78d25aa7f206251c1fce27bf56281568c4c33770b3457ccab9621acef68f`) ;
- `glm-desktop-2.32.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm ; SHA256
  `2c1a28328f925aa1c25c256e697dd714336c948e17c90ac1b9ed924855bc1cf2`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.32.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.32.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.32.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.32.0-1`, `glm --version` →
  `glm 2.32.0`).

## [2.31.0] — 2026-12-26

### Ajouté
- **Missions 4.0** : critique du plan par le planificateur LLM avant exécution
  (fail-open, re-plan unique en cas de rejet, interrupteur
  `missions.planCritique`), revue de diff pré-merge fail-open
  (`missions.diffReview`, constats bloquants/non bloquants, relance via
  `mission_review_diff`), reprise ciblée des tâches échouées
  (`mission_resume`, sans ré-exécuter les tâches réussies) et affichage du
  graphe DAG des dépendances, du diff côte à côte, de la critique de plan et
  des constats de revue dans la vue Missions.
- **Automatisations 2.0** : déclencheurs `mission` (fin de mission selon
  statut `done`/`failed`/`canceled`/`any`, contexte injecté au prompt) et
  `webhook` local sécurisé (`POST /webhook/<id>` sur `127.0.0.1`, jeton Secret
  Service `webhook/<id>` via `X-GLM-Token` ou `Authorization: Bearer`, port
  `automations.webhookPort` par défaut 38761, rotation du jeton depuis la vue
  Automatisations), action `mission` (dépôt, objectif, critères
  d'acceptation, commande de vérification, budget USD).
- **API headless étendue** : portées `read`/`write`/`missions` via
  `--scoped-token <portées>:<jeton>` (et `GLM_SERVER_SCOPED_TOKENS`), suivi
  de consommation par jeton (`TokenUsage`), nouveaux endpoints
  `GET /v1/code/search`, `GET /v1/rag/search`, `GET|POST /v1/missions`,
  `GET /v1/automations`, `POST /v1/automations/{id}/run` et `GET /v1/usage`
  (sans exposer les jetons), implémentés côté desktop et `glm serve`.
- **Outils agents (62 outils)** : `git_commit`, `git_branch`
  (lister/créer/changer), `git_stash` (lister/pousser/appliquer/retirer),
  `apply_patch` (diff unifié multi-fichiers add/modify/delete avec dry-run,
  validation de chemins et rollback en cas d'échec) et `run_tests` (détection
  Cargo/go/package.json/pytest, parsing des compteurs, sandbox et délai),
  soumis aux approbations. `code_search relation=references` retrouve les
  usages d'un symbole, les docstrings enrichissent les embeddings et
  l'indexation force une réindexation unique des dépôts antérieurs au
  schéma v40.
- **Chat et RAG** : recherche de messages filtrée par session active et par
  période (7/30 jours) dans la barre latérale ; chunks RAG de code enrichis de
  numéros de ligne (`ligne X` / `lignes X-Y`).
- **Rotation de clé age** : `backup_reencrypt` rechiffre un bundle
  `.glmbackup`, `vault_reencrypt` un export `.glmvault` et
  `vault_local_reencrypt` le coffre local `vault.glmvault` vers une nouvelle
  phrase secrète ou les destinataires age configurés, avec section dédiée
  dans Réglages → Données.
- **API plugins UI v1** : `window.glmPlugin` (`version: "1"`,
  `storage.get/set/remove` namespacé par plugin et limité à 10 000 caractères
  sous permission `storage`), permissions `commands:<nom>` limitées aux
  commandes explicitement déclarées (hors `plugin_*`).
- **Palette Ctrl+K (11 groupes)** : groupes `symbols` (symboles de code
  indexés) et `git` (actions Git vers le Studio), masqués en mode Essentiel.

### Modifié
- **Schéma SQLite v40** : colonnes `automations.action_kind` et
  `automations.action_config`, table `code_references` (racine, fichier,
  langue, nom, conteneur, ligne) et index ; migration idempotente avec
  sauvegarde préalable.
- **Voix** : streaming Piper phrase par phrase (`SentenceStream`,
  `voice_speak_push`/`flush`) et dictée continue confirmés et documentés.

### Vérifié
- `cargo test --workspace` : **759 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (361 tests) OK ;
  `pnpm e2e` (41 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.31.0-1-x86_64.pkg.tar.zst` (`23 407 506` octets, SHA256
  `d6ec23872a6352c53de817fe069e78fb5c841acab78585698da475d58c49a322`) ;
- `GLM-Desktop_2.31.0_amd64.AppImage` (`125 176 312` octets, SHA256
  `d2d843028ecfa70b35e4224d595bb448984f5412c52bb96b2168eb3de0924fef`) ;
- `glm-desktop-2.31.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm ; SHA256
  `285a68c54bfafcfb4dc3676b7e9e347f01fd8e74e4dcd3d63a971b29bf54eb76`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.31.0-1-x86_64.pkg.tar.zst.minisig` (updater), `SHA256SUMS` et
  signatures GPG `.asc` ; release GitHub `v2.31.0` : 9 assets.

### Installation
- `pkexec pacman -U` du paquet 2.31.0-1 : installation réussie
  (`pacman -Q glm-desktop` → `glm-desktop 2.31.0-1`, `glm --version` →
  `glm 2.31.0`, `glm-desktop --version` → `glm 2.31.0`).

## [2.30.0] — 2026-12-26

### Ajouté
- **Outils Git en lecture seule pour les agents** : `git_status` (branche,
  fichiers modifiés/indexés/non suivis), `git_diff` (non indexé ou `staged`,
  `--stat`, référence/plage validée, filtre `path`, sortie bornée) et
  `git_log` (hash court, date, sujet, limite, référence et chemin). Arguments
  passés directement à `git` sans shell, références refusant toute injection
  d'option (`-…`), `--no-ext-diff`/`--no-textconv`, `core.fsmonitor=false`,
  `GIT_OPTIONAL_LOCKS=0` ; outils ajoutés au socle permanent et à
  l'exécution parallèle sûre.
- **Code/RAG 3.1 — extraits et plans de fichiers** :
  `code_search relation=snippet` renvoie le code source borné (lignes
  numérotées, 3 symboles max, `max_lines` 5–120) des meilleurs symboles sans
  relire le fichier ; `relation=file` affiche le plan d'un fichier indexé
  (symboles, imports, appels) via `code_files_matching`,
  `code_file_symbols`, `code_file_imports` et `code_file_calls`.
- **Chiffrement age multi-destinataires** : `backup.recipient` et l'export du
  coffre acceptent plusieurs clés `age1…` séparées par des virgules, points-virgules
  ou espaces (doublons ignorés) ; chaque destinataire peut déchiffrer les
  sauvegardes manuelles/automatiques, les snapshots de synchronisation et les
  coffres `.glmvault`. Aides mises à jour dans Réglages → Données.

### Vérifié
- `cargo test --workspace` : **745 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (360 tests) OK ;
  `pnpm e2e` (41 tests) OK ; audits `cargo audit`, `cargo deny check`,
  `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.30.0-1-x86_64.pkg.tar.zst` (`23 133 613` octets, SHA256
  `d2981598ab962a4634beb7c14d01cfb262f13ca3e55556fe875e12ff4a5219c3`) ;
- `GLM-Desktop_2.30.0_amd64.AppImage` (`124 983 800` octets, SHA256
  `0c76cc0b1b30bf2dbaae88676a066c0c429159febcde39bdf0593c6f90eb7beb`) ;
- `glm-desktop-2.30.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm, SHA256
  `37890cc7370e897dfaf7bca2b9b0035f6fe337d5fffb3b6f710a7fe2442a299b`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.30.0-1-x86_64.pkg.tar.zst.minisig`, `SHA256SUMS` et signatures
  GPG `.asc` (clé `80BFCF2C57ECCA6EC728531552DB0B50708621F0`).

### Installation
- `pkexec pacman -U` du paquet 2.30.0-1 OK : `pacman -Q glm-desktop` =
  `2.30.0-1`, `glm --version` = `glm 2.30.0`, `pacman -Qkk` = 27 fichiers /
  0 fichier modifié, `glm doctor` = diagnostic OK (exit 0) ; signatures GPG,
  `SHA256SUMS`, SBOM déterministe (deux exécutions identiques) et AppImage ELF
  vérifiés.

## [2.29.0] — 2026-12-26

### Ajouté
- **Sandbox iframe des plugins UI** : les bundles UI signés (Minisign) sont
  exécutés dans une iframe `sandbox="allow-scripts allow-forms"` à origine
  opaque (`/plugin-sandbox.html` + `/plugin-sandbox.js`), sans accès au DOM
  parent, au stockage ni aux API Tauri réelles. Un pont `postMessage` fournit
  l’API hôte (locale, messages, `setView`, `attachFile`, réglages, `get`/`update`)
  et un shim `__TAURI_INTERNALS__` restreint par allowlist de permissions
  (`gallery` : commandes `images_*`, `get_settings`, `list_providers`,
  `app_info`, `set_setting` limité à `images.*`/`vision.*`,
  `plugin:dialog|save` ; `read` : lecture seule). Les styles de l’hôte et les
  variables de thème sont réinjectés dans l’iframe, la hauteur des réglages est
  synchronisée par `ResizeObserver`, et la Galerie a été recompilée/re-signée
  (contraste AA des badges provider). Tests unitaires d’allowlist et E2E
  Galerie/accessibilité passés dans le sandbox.
- **Coffre age local** : commandes `vault_status`, `vault_export`,
  `vault_inspect`, `vault_import`, `vault_local_save` et `vault_local_import`
  (format `glm-desktop-vault` v1 dans une enveloppe age `.glmvault`, phrase
  secrète scrypt ≥ 8 caractères ou destinataire `age1…`, permissions 0600 pour
  `vault.glmvault` dans le dossier de données). L’inspection n’expose que les
  noms de comptes (jamais les valeurs) ; l’import ignore les clés de signature
  (`signing/*`), les noms invalides et les comptes inconnus. Section Réglages →
  Données (`vault-age`) : statut du coffre local, enregistrement, export,
  inspection puis import dans le Secret Service et restauration locale.

### Vérifié
- `cargo test --workspace` : **742 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (360 tests) OK ;
  `pnpm e2e` (41 tests, dont Galerie sandboxée, accessibilité et coffre local) OK ;
  audits `cargo audit`, `cargo deny check`, `pnpm audit --prod --audit-level=high` OK.
- SBOM déterministe (deux exécutions identiques) et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.29.0-1-x86_64.pkg.tar.zst` (`23 119 105` octets, SHA256
  `2a5c808b8f50ebec6304ec1c3e6b77558fb2c1f8a074433c91016c5eee424c2b`) ;
- `GLM-Desktop_2.29.0_amd64.AppImage` (`124 963 320` octets, SHA256
  `1a4cf62f0a844c83f4faca82c31434c83382d54458bfc71a0f70daf3f743f0db`) ;
- `glm-desktop-2.29.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm, SHA256
  `fb5f31668146ddb7d53828c2c8aa378a44dcda830e855966a6027ebaf127f77c`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.29.0-1-x86_64.pkg.tar.zst.minisig`, `SHA256SUMS` et signatures
  GPG `.asc` (clé `80BFCF2C57ECCA6EC728531552DB0B50708621F0`).

### Installation
- `pkexec pacman -U` du paquet 2.29.0-1 OK : `pacman -Q glm-desktop` =
  `2.29.0-1`, `glm --version` = `glm 2.29.0`, `pacman -Qkk` = 27 fichiers /
  0 fichier modifié, `glm doctor` = diagnostic OK (exit 0) ; signatures GPG,
  `SHA256SUMS`, SBOM déterministe (deux exécutions identiques) et AppImage ELF
  vérifiés.

## [2.28.0] — 2026-12-26

### Ajouté
- **PR de mission enrichie** : `mission_create_pr` construit un corps Markdown
  complet (objectif, critères d'acceptation, tâches cochées, rapport, résultat
  de `verify_command` avec extrait de sortie, `git diff --stat` et tests
  probablement impactés) au lieu du seul rapport brut.
- **Observabilité avancée** : `observability_metrics` agrège les 500 derniers
  appels d'outils (volume, échecs/refus, latences moyenne/p95/max, top 5 des
  outils les plus lents) ainsi que le coût et les tokens sur 30 jours, affichés
  dans Réglages → Journal d'audit.
- **Code/RAG 3.0 — embeddings persistés et « Ask the repo »** : schéma
  SQLite v39 (`code_symbols.embedding`, rétro-remplissage des index existants) ;
  la recherche `code_search relation=semantic` lit les embeddings stockés au
  lieu de les recalculer à chaque requête, et la nouvelle relation
  `relation=ask` produit une synthèse « Ask the repo » (symboles pertinents,
  appelants/appelés des trois premiers, tests probablement impactés).
- **Synchronisation multi-machines** : chaque machine publie son propre
  instantané chiffré `glm-sync-<machine>.glmbackup` dans le dossier partagé
  (`backup.syncDirectory`) avec un index `glm-sync-index.json` (nom de machine,
  empreinte SHA-256, compteurs, empreinte de l'état local). L'état
  (`up_to_date`, `local_ahead`, `remote_ahead`, `diverged`) est affiché dans
  Réglages → Données, avec publication manuelle et application d'un snapshot
  distant en mode fusion ou écrasement après contrôle d'intégrité. L'identité
  et le dossier de synchronisation locaux sont préservés en écrasement ;
  `glm-sync-latest.glmbackup` reste publié pour la compatibilité 2.27.
- **Boucle auto-fix des missions** : nombre de replanifications après échec de
  vérification configurable (`missions.maxReplans`, 0–5, défaut 2) avec réglage
  dans Réglages → Général.
- **Tests impactés dans la vérification** : marqueur `{impacted_tests}` dans
  `verify_command`, remplacé par les tests probablement impactés par le diff
  (échappés shell) ; sans candidat, la commande est laissée sans argument de
  tests.

### Vérifié
- `cargo test --workspace` : **739 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (355 tests) OK ;
  audits `cargo audit`, `cargo deny check`, `pnpm audit --prod --audit-level=high`
  OK (3 avertissements `unmaintained` autorisés).
- `cargo fmt --all -- --check`, SBOM déterministe (deux exécutions identiques)
  et validation CycloneDX 1.5.

### Assets
- `glm-desktop-2.28.0-1-x86_64.pkg.tar.zst` (`23 075 100` octets, SHA256
  `d5c18b8714ff2daf23d3e25c15c2f684c0628ff559f387ffe1c2666b80e761d2`) ;
- `GLM-Desktop_2.28.0_amd64.AppImage` (`124 922 360` octets, SHA256
  `36231faf52e61e0d7792803beb049c776c705c9ed52427bca5854cb4059da405`) ;
- `glm-desktop-2.28.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm, SHA256
  `a6ce00ff4326fafb4f55a95fd42a9e77b84f11c038030b48c6cdb044e0ed7915`),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.28.0-1-x86_64.pkg.tar.zst.minisig`, `SHA256SUMS` et signatures
  GPG `.asc` (clé `80BFCF2C57ECCA6EC728531552DB0B50708621F0`).

### Installation
- `pkexec pacman -U` du paquet 2.28.0-1 OK : `pacman -Q glm-desktop` =
  `2.28.0-1`, `glm --version` = `glm 2.28.0`, `pacman -Qkk` = 27 fichiers /
  0 fichier modifié, `glm doctor` = diagnostic OK (exit 0) ; signatures GPG,
  `SHA256SUMS`, SBOM déterministe (deux exécutions identiques) et AppImage ELF
  vérifiés.

## [2.27.0] — 2026-12-26

### Ajouté
- **Profil portable `.glmprofile`** : commandes `profile_export` / `profile_import`
  et section Réglages → Données (réglages non sensibles, bots personnalisés,
  prompts et rôles de sous-agents, sans secrets ni conversations).
- **Recherche sémantique de code** : `code_search relation=semantic` classe les
  symboles de l'index par similarité d'embeddings locaux déterministes.
- **Tests impactés** : `mission_impacted_tests` suggère les tests probablement
  concernés à partir du diff de mission et des conventions de nommage, affichés
  dans le détail d'une mission.
- **Pull request GitHub** : commande `mission_create_pr` (push de la branche de
  mission avec askpass temporaire, API GitHub, réutilisation d'une PR ouverte)
  et bouton « Créer PR GitHub » dans la vue Missions.

### Vérifié
- `cargo test --workspace` : **733 passés / 0 échec / 26 ignorés** ;
  clippy/fmt OK ; `pnpm lint`, `pnpm typecheck`, `pnpm test` (353 tests) OK.

### Assets
- `glm-desktop-2.27.0-1-x86_64.pkg.tar.zst` (`22 999 682` octets, SHA256
  `565882156da12c313a8f9646e50a86b0277a3c447343465ca7f4d280b1ae5609`) ;
- `GLM-Desktop_2.27.0_amd64.AppImage` (`124 873 208` octets, SHA256
  `17182330036526bd526e9585441ac9c1bb72db05bbf5ac2570256ff0e090bad0`) ;
- `glm-desktop-2.27.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants**),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.27.0-1-x86_64.pkg.tar.zst.minisig`, `SHA256SUMS` et signatures
  GPG `.asc`.

### Installation
- `pkexec pacman -U` du paquet 2.27.0-1 OK : `pacman -Q glm-desktop` =
  `2.27.0-1`, `glm --version` = `glm 2.27.0`, `pacman -Qkk` = 27 fichiers /
  0 fichier modifié ; SBOM déterministe et signatures vérifiés.

## [2.26.0] — 2026-12-25

### Ajouté
- **Timeline de mission** : chaque mission enregistre ses événements horodatés
  (création, démarrage/fin/échec de tâche, intégration, vérification, replan,
  annulation, fin) et les affiche en direct dans la vue Missions.
- **Export HTML de mission** : bouton « Exporter HTML » et commande
  `mission_export_html` produisant un rapport autonome (rapport, timeline,
  tâches, vérification, diff) avec échappement HTML.
- **Politique d'outils par projet** : `.glm/tool-policy.json` (outils interdits,
  motifs shell interdits, chemins autorisés) appliquée à l'exécution des outils ;
  la politique elle-même est protégée en écriture.
- **Contexte de symbole** : `code_search relation=context` retourne définitions,
  appelants, appelés et imports correspondants.
- **Cycle de vie des plugins** : `update_plugin`, commande CLI
  `glm plugins update`, `glm plugins new` (squelette manifeste + compétence),
  commande Tauri et bouton « Mettre à jour » dans Réglages → Plugins.
- **Export d'audit et observabilité** : `audit_export` (JSON avec chaîne
  vérifiée), `observability_metrics` (compteurs base, index de code, audit,
  schéma) et affichage des métriques + bouton d'export dans Réglages → Audit.

### Vérifié
- `cargo test --workspace` : **731 passés / 0 échec / 26 ignorés** ; clippy/fmt OK.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (**353 tests**), `pnpm build`,
  `pnpm e2e` (**40 tests**) : OK.

### Assets
- `glm-desktop-2.26.0-1-x86_64.pkg.tar.zst` (`22 950 971` octets, SHA256
  `0299962e8b10f2ece4879610e974fdbb1ce33da88f9937509889e187f0e5b163`) ;
- `GLM-Desktop_2.26.0_amd64.AppImage` (`124 819 960` octets, SHA256
  `5fd39753e20e8c664e849774c666c13c00964a22c2bb7b37d976856e643546c7`) ;
- `glm-desktop-2.26.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm), inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.26.0-1-x86_64.pkg.tar.zst.minisig` (signature Minisign
  updater), `SHA256SUMS`, signatures GPG `.asc` (clé
  `80BFCF2C57ECCA6EC728531552DB0B50708621F0`).

### Installation
- `pkexec pacman -U` du paquet 2.26.0-1 OK : `pacman -Q glm-desktop` =
  `2.26.0-1`, `glm --version` = `glm 2.26.0`, `pacman -Qkk` = 27 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0). Signatures GPG,
  SHA256SUMS, SBOM déterministe (deux exécutions identiques) et AppImage ELF
  vérifiés.

## [2.25.0] — 2026-12-25

### Ajouté
- **Budget de mission** : `run_mission` accepte `budget_usd` ; le scheduler
  contrôle le coût cumulé à chaque itération, annule les sous-agents et termine
  la mission en échec avec un message explicite dès que le plafond est atteint.
  Affichage du budget dans le détail de mission.
- **Nettoyage des worktrees de tâches** : après intégration du diff sur la
  branche de mission, le worktree et la branche de la tâche sont supprimés
  automatiquement (`missions.cleanupTaskWorktrees`, activé par défaut) pour
  éviter l'accumulation de worktrees orphelins.
- **Analyse d'impact du code** : `code_search` accepte `relation="impact"` et
  `depth` (1–5) et renvoie les appelants transitifs d'un symbole avec
  fichier:ligne et profondeur (`code_callers_exact`, `format_impact`).
- **Reranker RAG local** : la recherche documentaire hybride réordonne les
  passages par couverture des termes, bonus de titre/section et phrase exacte,
  de façon déterministe et sans appel réseau.
- **Gestionnaire de plugins UI** : Réglages → Plugins (liste, installation par
  dossier, désinstallation, permissions, skills/MCP/vues UI) et commandes
  `plugins_list`, `plugin_install`, `plugin_remove`.
- **Bundles UI signés** : `ui.signature` obligatoire dans le manifeste, vérifié
  avec la clé Minisign du projet avant de servir le bundle JS ; script
  `scripts/sign-plugin-ui.sh` ; le bundle Galerie est signé.
- **Chaîne d'audit scellée** : migration SQLite **v38** (`prev_hash`/`hash`
  SHA-256 sur `audit_events`, re-calcul de l'existant), vérification
  `verify_audit_chain`/`audit_verify` et indicateur dans Réglages → Audit.
- **Rédaction des secrets** : `glm_core::secrets::redact_sensitive` masque clés
  API, jetons GitHub, identités age et en-têtes Bearer/Basic dans les rapports
  de mission, les événements d'audit et les appels d'outils.
- **Synchronisation chiffrée** : `backup.syncDirectory` copie atomiquement le
  dernier bundle automatique chiffré vers `glm-sync-latest.glmbackup` dans un
  dossier partagé/Nextcloud/WebDAV (Réglages → Données).

### Modifié
- Workspace pnpm, tests et documentation README/README.en, ARCHITECTURE,
  PLUGIN_GUIDE, DECISIONS (D092), manuel et pages HTML passés en 2.25.0.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo clippy -p glm-desktop --features benchmark --all-targets -- -D warnings` : OK.
- `cargo test --workspace` : **728 passés / 0 échec / 26 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (**353 tests**), `pnpm build` et
  `pnpm e2e` (**40 tests**) : OK.
- `scripts/build-manual.sh` : PDF et couverture régénérés en 2.25.0.

### Assets
- `glm-desktop-2.25.0-1-x86_64.pkg.tar.zst` (`22 904 943` octets, SHA256
  `6437c9699d0d542681f1985bb2f0ec9aee009f499c4aeb04902dd7bfde3cd740`) ;
- `GLM-Desktop_2.25.0_amd64.AppImage` (`124 766 712` octets, SHA256
  `dd5fea650f72d2d3e239ef9ad59f58796f435b3b59483341ba12f31606755bdb`) ;
- `glm-desktop-2.25.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm), inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.25.0-1-x86_64.pkg.tar.zst.minisig` (signature Minisign
  updater avec la clé `261A6BEF927A2A7B`), `SHA256SUMS`, signatures GPG
  `.asc` (clé `80BFCF2C57ECCA6EC728531552DB0B50708621F0`).

### Installation
- `pkexec pacman -U` du paquet 2.25.0-1 OK : `pacman -Q glm-desktop` =
  `2.25.0-1`, `glm --version` = `glm 2.25.0`, `pacman -Qkk` = 27 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0). `glm plugins check
  plugins-optionnels/gallery` : manifeste valide (signature UI vérifiée).
  AppImage produite par `scripts/build-appimage.sh` et vérifiée ELF x86-64 ;
  signatures GPG et SHA256SUMS vérifiées.
- SBOM 2.25.0 : 1367 composants (652 Rust, 715 npm), deux exécutions
  consécutives identiques (cmp OK). `cargo deny check` : OK ; `cargo audit` :
  3 avertissements `unmaintained` sans vulnérabilité bloquante ;
  `pnpm audit --prod --audit-level=high` : aucune vulnérabilité connue.

## [2.24.0] — 2026-12-25

### Ajouté
- **Annulation de mission** : commande `mission_cancel`, bouton dans la vue
  Missions, annulation des sous-agents associés et statut `canceled`.
- **Réservation de créneaux hors missions** : `subagents.missionReserve`
  (défaut 1) pour que les missions parallèles n'affament pas le chat.
- **Réglages UI** : routage sémantique des outils et section « Performance
  locale (Ollama) » (spéculatif, modèle brouillon, jetons, `keep_alive`) dans
  Réglages → Général ; plafond explicite `missions.maxParallel` et interrupteur
  d'extraction LLM des leçons (`missions.lessonLlm`).
- **Indexation automatique** : `code_search` indexe le dépôt Git courant s'il
  n'a encore aucun fichier indexé.
- **Chiffrement age par destinataire** : clé publique `age1…`
  (`backup.recipient`), identité age générée/importée dans le Secret Service et
  clé privée `AGE-SECRET-KEY-1…` exportable à la demande ; export manuel et
  sauvegardes automatiques chiffrés vers le destinataire, restauration par clé
  privée ou identité du trousseau ; UI Réglages → Données dédiée.
- **Sauvegardes automatiques chiffrées** : activation/intervalle/rotation/dossier
  dans Réglages → Données, tâche de fond horaire, phrase de secours dans le
  Secret Service (`backup/auto-passphrase`) et repli auto pour les fichiers
  `glm-auto-backup-*` ; réglages `backup.auto*`.
- **Index de code étendu** : Java, Ruby, C, C++, Bash via Tree-sitter ;
  résolution des appels vers une définition unique ; auto-indexation du dépôt
  Git courant.
- **Missions** : plafond explicite `missions.maxParallel` (UI Réglages →
  Général), affichage des leçons apprises par dépôt dans la vue Missions
  (`mission_lessons_list`), reformulation LLM validée (`missions.lessonLlm`,
  JSON strict avec réparation unique et repli déterministe, appel budgété),
  édition inline et suppression confirmée (`mission_lesson_update`/
  `mission_lesson_delete`).
- **Parallélisme adaptatif** : en mode automatique (`missions.maxParallel` = 0),
  le nombre de tâches simultanées est plafonné selon la VRAM NVIDIA détectée
  (1 tâche < 6 Go, 2 jusqu’à 12 Go, 3 jusqu’à 24 Go), en conservant le créneau
  réservé au chat ; une valeur explicite reste prioritaire.
- **Serveur headless** : `glm serve` accepte plusieurs jetons Bearer
  (`--token` répétable, `GLM_SERVER_TOKENS`) pour une rotation sans coupure et
  un TLS optionnel (`--tls-cert`/`--tls-key`, HTTPS sur loopback, ALPN HTTP/1.1,
  rustls + ring).
- **Galerie extraite en plugin UI dynamique** : source et build séparés
  (`plugins-ui/gallery` → `plugins-optionnels/gallery/ui/build/gallery.js`),
  manifeste `ui` validé, commandes `plugin_ui_views`/`plugin_ui_bundle`,
  chargement à la demande par `PluginSlot` (Blob ESM + CSS injecté) pour la vue
  et les réglages ; le cœur ne contient plus de composant Galerie.
- **Tests live** : `nomic-embed-text` via Ollama et alias spéculatif
  `gemma4:e2b` + `lfm3:1.7b` (ignorés par défaut, vérifiés avec `--ignored`).

### Sécurité
- **Catalogue local** : clé publique Minisign mise à jour vers
  `261A6BEF927A2A7B` et 7 entrées `catalog/index.json` re-signées.
- **TLS headless** : validation PEM au démarrage, jetons multiples comparés en
  temps constant, aucune clé privée écrite dans le dépôt.

### Modifié
- **Persistance SQLite des missions** : l'écriture des états est sortie du
  verrou mémoire (`persist_lock` + versions par mission) pour ne plus bloquer
  lectures et mutations concurrentes pendant les accès disque, sans perte ni
  écriture d’état obsolète.
- **Dépendances** : parsing PEM via `rustls-pki-types` (sans `rustls-pki-types`, avis
  RUSTSEC-2025-0134 évité), workspace pnpm `@glm/plugin-gallery-ui` et build du bundle Galerie intégré à
  `pnpm build`.
- **Documentation** : README/README.en, ARCHITECTURE, DECISIONS (D084–D091),
  PLUGIN_GUIDE, HEADLESS, manuel HTML/PDF et pages HTML passés en 2.24.0.

### Correction
- **Tests frontend** : pool Vitest `vmThreads` et timeouts 30 s pour éviter
  les dépassements sous charge CPU.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` :
  OK.
- `cargo test --workspace` : **723 passés / 0 échec / 26 ignorés** ; tests
  live `--ignored` : routage `nomic-embed-text` et alias spéculatif OK.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (**352 tests**), `pnpm build` et
  `pnpm e2e` (**40 tests**) : OK.
- `scripts/build-manual.sh` : PDF et couverture régénérés en 2.24.0.

### Assets
- `glm-desktop-2.24.0-1-x86_64.pkg.tar.zst` (`22 851 812` octets, SHA256
  `468acda0cae80d6723fb268f5aba76295e29c698e6a8f2b0029e07044a8c757a`) ;
- `GLM-Desktop_2.24.0_amd64.AppImage` (`124 729 848` octets, SHA256
  `36525b0ffff08153e5378f1d14a0a0caa38a2b57f3e9961a7344a23f0ca9ca0d`) ;
- `glm-desktop-2.24.0.cdx.json` (SBOM CycloneDX 1.5, **1367 composants** :
  652 Rust, 715 npm), inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.24.0-1-x86_64.pkg.tar.zst.minisig` (signature Minisign
  updater avec la clé `261A6BEF927A2A7B`), `SHA256SUMS`, signatures GPG
  `.asc` (clé `80BFCF2C57ECCA6EC728531552DB0B50708621F0`).

### Installation
- `pkexec pacman -U` du paquet 2.24.0-1 OK : `pacman -Q glm-desktop` =
  `2.24.0-1`, `glm --version` = `glm 2.24.0`, `pacman -Qkk` = 27 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0). AppImage produite
  par `scripts/build-appimage.sh` et vérifiée ELF x86-64 ; signatures GPG et
  SHA256SUMS vérifiées.
- SBOM 2.24.0 : 1367 composants (652 Rust, 715 npm), deux exécutions
  consécutives identiques (cmp OK). `cargo audit` : 3 avertissements
  `unmaintained` sans vulnérabilité bloquante ; `cargo deny check` : OK
  (migration PEM via `rustls-pki-types`, sans `rustls-pemfile`) ;
  `pnpm audit --prod --audit-level=high` : aucune vulnérabilité connue.

## [2.23.0] — 2026-12-25

### Ajouté
- **Scheduler DAG parallèle** : `MissionManager::run_mission_inner` lance en
  parallèle toutes les tâches prêtes (dépendances `done`) via un `JoinSet`,
  borné par le réglage de parallélisme des sous-agents (1–8, défaut 4). Chaque
  tâche garde son worktree isolé ; la création des worktrees, l'application des
  diffs et les commits sur le worktree d'intégration sont sérialisés par un
  verrou par mission, et `update` persiste sous le même verrou. Reprise
  parallèle des tâches `running` après redémarrage ; comptage/réservation des
  sous-agents atomique.
- **Sauvegardes `.glmbackup` chiffrées avec age** : chiffrement en flux par
  phrase secrète (crate `age 0.13`, destinataire scrypt, 8 caractères minimum,
  jamais persistée), manifeste v2 (`encrypted: true`), écriture atomique
  `.part` puis renommage, empreinte SHA256 du bundle enregistrée pour le
  Doctor. UI Réglages → Données : champs de phrase secrète (confirmation à
  l'export, champ dédié + « Réessayer l'inspection » à la restauration),
  affichage du chiffrement dans l'aperçu et le Doctor. Les anciens bundles ZIP
  v1 restent inspectables et restaurables sans phrase secrète.
- **Routage d'outils hybride et sémantique** : `search_tools` combine BM25
  (nom pondéré ×3, description, synonymes bilingues FR/EN, IDF et
  normalisation de longueur) et embeddings du moteur configuré
  (`nomic-embed-text` via Ollama par défaut, cache SQLite partagé avec les
  documents, seuil cosinus 0,08, repli local déterministe), fusionnés par RRF
  avec priorité absolue au nom exact. Désactivation :
  `agent.toolRoutingSemantic=false` ou `GLM_DISABLE_SEMANTIC_TOOL_ROUTER=1`.
  Les outils `code_index` et `code_search` rejoignent le socle permanent.
- **Index de code Tree-sitter** : outils `code_index` / `code_search` pour
  Rust, Python, JavaScript/TypeScript/TSX et Go (symboles, imports,
  appelants/appelés, schéma SQLite v37 `code_files`/`code_symbols`/
  `code_imports`/`code_calls`, indexation incrémentale par mtime/taille,
  fichiers ≤ 512 Ko, 2 000 fichiers max).
- **Leçons de missions par dépôt** : sur échec `verify_command` corrigé après
  replan, la mission extrait une règle courte (commande, extrait d'erreur,
  résumé des tâches de correction) stockée dans `mission_lessons` (migration
  v37) et réinjectée dans les prompts du planificateur et du replan.
- **Décodage spéculatif Ollama et cache KV** : `keep_alive` (30 min par défaut)
  et `draft_num_predict` transmis à Ollama (capacités Ollama-only) ; alias
  dérivés `glm-spec-<base>-<draft>-d<tokens>` préparés au démarrage en tâche de
  fond avec le brouillon `lfm3:1.7b` (`ollama create` depuis un Modelfile
  dérivé, cache `ollama.speculativeAliases`, repli sur le modèle de base).
  Réglages `ollama.keepAlive`, `ollama.speculativeEnabled`,
  `ollama.speculativeDraftModel`, `ollama.speculativeDraftTokens`.
  Vérifié sur Ollama 0.40.25 : alias `gemma4:e2b` + `lfm3:1.7b` créé et
  réponse `/api/chat` valide.
- **Serveur headless systemd** : unité utilisateur
  `packaging/glm-desktop-server.service` installée par le paquet Arch et guide
  `docs/HEADLESS.md` (jeton `GLM_SERVER_TOKEN`, tunnel SSH, journalisation).
- **Galerie réseaux sociaux en plugin optionnel** : nouvelle permission
  déclarative `gallery`, exemple `plugins-optionnels/gallery`
  (`glm plugins install plugins-optionnels/gallery`), vue Galerie et section
  de réglages masquées sans plugin (`plugins.galleryEnabled`).
- **Flathub** : `packaging/flathub/cargo-sources.json` régénéré avec `age`,
  `tree-sitter` et ses grammaires.

### Sécurité
- **Rotation des clés de signature** (machine de build sans clés privées) :
  nouvelle clé OpenPGP ed25519
  `80BFCF2C57ECCA6EC728531552DB0B50708621F0` (ajoutée à
  `packaging/glm-desktop-signing.asc`, anciennes conservées) et nouvelle clé
  Minisign `261A6BEF927A2A7B` (clé publique embarquée dans `updater.rs`, fixture
  de test re-signée, clé privée dans le Secret Service). Documentation
  `RELEASE.md`, `README.md`, `SECURITY.md`, `DECISIONS.md` (D083) actualisée.

### Modifié
- Libellés et avertissements de sauvegarde (fr/en), Doctor Données, routes et
  réglages Galerie conditionnés par le plugin, documentation README,
  README.en, ARCHITECTURE, MODULES, PLUGIN_GUIDE, HEADLESS, DECISIONS
  (D075–D083), manuel et pages HTML passés en 2.23.0.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo clippy -p glm-desktop --features benchmark --all-targets -- -D warnings` :
  OK.
- `cargo test --workspace` : **708 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (**351 tests / 78 fichiers**),
  `pnpm build` et `pnpm e2e` (**40 tests**) : OK.
- `scripts/build-manual.sh` : PDF et couverture régénérés en 2.23.0.

### Assets
- `glm-desktop-2.23.0-1-x86_64.pkg.tar.zst` (`21 781 351` octets, SHA256
  `1b4816945d25d4770f92f0c9eeffa4fd8023a45a5e57d597ffc69a624224ff6f`) ;
- `GLM-Desktop_2.23.0_amd64.AppImage` (`123 877 880` octets, SHA256
  `48eb986d3a9371784aa5eb1972292f79b61f5d6e6c4eff77794eded8194a5e3f`) ;
- `glm-desktop-2.23.0.cdx.json` (SBOM CycloneDX 1.5, **1362 composants** :
  647 Rust, 715 npm), inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `glm-desktop-2.23.0-1-x86_64.pkg.tar.zst.minisig` (signature Minisign
  updater avec la nouvelle clé `261A6BEF927A2A7B`), `SHA256SUMS`, signatures
  GPG `.asc` (nouvelle clé `80BFCF2C57ECCA6EC728531552DB0B50708621F0`).

### Installation
- `pkexec pacman -U` du paquet 2.23.0-1 OK : `pacman -Q glm-desktop` =
  `2.23.0-1`, `glm --version` = `glm 2.23.0`, `pacman -Qkk` = 27 fichiers /
  0 fichier modifié (inclut `/usr/lib/systemd/user/glm-desktop-server.service`).
  `glm doctor` : diagnostic OK (exit 0). AppImage produite par
  `scripts/build-appimage.sh` et vérifiée ELF x86-64.
- SBOM 2.23.0 : 1362 composants (647 Rust, 715 npm), deux exécutions
  consécutives identiques (cmp OK). `cargo audit` : 3 avertissements
  `unmaintained` sans vulnérabilité bloquante ; `cargo deny check` : OK ;
  `pnpm audit --prod --audit-level=high` : aucune vulnérabilité connue.

## [2.22.24] — 2026-12-24

### Ajouté
- **SBOM CycloneDX 1.5 déterministe** (`scripts/generate-sbom.mjs`) :
  1283 composants (568 Rust via `cargo metadata --locked`, 715 npm/pnpm via
  `pnpm list --depth Infinity`), purls, licences, URL de distribution,
  composant racine, UUID v5 et horodatage dérivés du commit /
  `SOURCE_DATE_EPOCH`. Validé contre le schéma officiel CycloneDX 1.5.
- **Publication du SBOM** : généré dans `release/`, inclus dans `SHA256SUMS`,
  signé GPG `.asc` et joint aux assets de la release.
- **Reproductibilité** : `PKGBUILD` et `scripts/build-appimage.sh` exportent
  `SOURCE_DATE_EPOCH` depuis le commit courant ; documentation
  `docs/REPRODUCIBLE.md` (dépendances verrouillées, SBOM, vérification,
  limites connues).
- **CI** : génération et publication du SBOM CycloneDX en artefact dans le job
  chaîne d'approvisionnement.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo clippy -p glm-desktop --features benchmark --all-targets -- -D warnings` :
  OK.
- `cargo test --workspace` : **692 passés / 0 échec / 24 ignorés** ;
  `cargo test -p glm-desktop --features benchmark benchmark::tests` :
  **9 passés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (**350 tests / 78 fichiers**),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.
- SBOM : 1283 composants (568 Rust, 715 npm), sortie identique sur deux
  exécutions consécutives, validation sans erreur contre le schéma officiel
  CycloneDX 1.5.
- `PKGBUILD` et `scripts/build-appimage.sh` exportent `SOURCE_DATE_EPOCH` par
  défaut depuis le commit courant.

### Assets
- `glm-desktop-2.22.24-1-x86_64.pkg.tar.zst` (`20 924 854` octets, SHA256
  `cfff701ea8930209e35693482c1c5855089ee4724da91e514b82998382371f81`) ;
- `GLM-Desktop_2.22.24_amd64.AppImage` (`123 083 256` octets, SHA256
  `ae285e8e6f9632ed2947c0610b9915b04e73a8a845930875402b7edb6ca8eea6`) ;
- `glm-desktop-2.22.24.cdx.json` (SBOM CycloneDX 1.5, 1283 composants),
  inclus dans `SHA256SUMS` et signé GPG `.asc` ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.24-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.24 OK : `pacman -Q glm-desktop` =
  `2.22.24-1`, `glm --version` = `glm 2.22.24`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0). AppImage produite
  par `scripts/build-appimage.sh`, signée GPG.

## [2.22.23] — 2026-12-24

### Ajouté
- **Packaging Flathub** dans `packaging/flathub/` : manifeste Flatpak hors
  ligne (`io.github.actionazero.glm-desktop`), métadonnées AppStream validées
  (`appstreamcli`), entrée desktop, sources Cargo (556 crates) et pnpm
  (715 paquets) générées, archive native `pnpm` 12.26.0 x86_64/aarch64.
- **Script `scripts/flathub-prepare.sh`** : régénère le manifeste pour une
  release (tag + commit Git épinglés), vérifie les JSON de sources et lance
  les validations AppStream / desktop / `flatpak-builder-lint`.
- **Build Flatpak local vérifié** : runtime `org.gnome.Platform//51` + SDK 51
  et extensions Rust/Node 26.08 ; compilation complète hors ligne, bundle
  installé et application lancée dans le bac à sable (processus actif après
  10 s). `flatpak-builder-lint manifest` et `builddir` OK (hors message attendu
  sur les captures externes non encore miroitées par Flathub).
- Documentation de préparation et de soumission dans `packaging/flathub/README.md`.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo clippy -p glm-desktop --features benchmark --all-targets -- -D warnings` :
  OK.
- `cargo test --workspace` : **692 passés / 0 échec / 24 ignorés** ;
  `cargo test -p glm-desktop --features benchmark benchmark::tests` :
  **9 passés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (**350 tests / 78 fichiers**),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.
- Flatpak : `scripts/flathub-prepare.sh 2.22.22` a validé AppStream, desktop
  et `flatpak-builder-lint manifest` (aucune erreur) ; build local avec
  GNOME 51 et extensions 26.08 réussi, lancement dans le bac à sable vérifié.

### Assets
- `glm-desktop-2.22.23-1-x86_64.pkg.tar.zst` (`20 920 691` octets, SHA256
  `a0291501a7f0f9c6592e5da58cf52c0d16ae287abf2bec77af93251853647962`) ;
- `GLM-Desktop_2.22.23_amd64.AppImage` (`123 087 352` octets, SHA256
  `045d8d164a0ae71426facdbdce9d9e43b328de58a1b3a75715d16c0f1a056ec7`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.23-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.23 OK : `pacman -Q glm-desktop` =
  `2.22.23-1`, `glm --version` = `glm 2.22.23`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0). AppImage produite
  par `scripts/build-appimage.sh`, signée GPG.

## [2.22.22] — 2026-12-24

### Ajouté
- **Validation planificateur répétée** : `glm-agent-benchmark --planner-only
  --repeat N` enchaîne N validations sur les cinq objectifs et produit un
  rapport agrégé (`repeats`, `passedRuns`, `perRunPassed`, `meanDurationMs`,
  `totalDurationMs`, `runs`). Le code de sortie vaut `0` seulement si chaque
  run atteint le seuil 3/5 ; le format JSON d'un run unique reste inchangé.
- **Mesures réelles de variance** documentées dans `docs/BENCHMARK.md` :
  `gemma4:e2b` 5/5 à chaque run (3/3, 16,1 à 29,7 s, moyenne 21,5 s) ;
  `lfm3:1.7b` 5/5, 5/5, 4/5 (3/3 au seuil, 220,5 à 376,6 s, moyenne 290,5 s,
  échec `audit` au run 3 sur JSON invalide).

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo clippy -p glm-desktop --features benchmark --all-targets -- -D warnings` :
  OK.
- `cargo test --workspace` : **692 passés / 0 échec / 24 ignorés** ;
  `cargo test -p glm-desktop --features benchmark benchmark::tests` :
  **9 passés** (dont le nouveau test de répétition planificateur).
- Validations réelles répétées : `gemma4:e2b` 5/5, 5/5, 5/5 (64,5 s cumulées,
  moyenne 21,5 s) ; `lfm3:1.7b` 5/5, 5/5, 4/5 (871,4 s cumulées, moyenne
  290,5 s, échec `audit` au run 3).
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (**350 tests / 78 fichiers**),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.22-1-x86_64.pkg.tar.zst` (`20 922 369` octets, SHA256
  `9fe1f2b7be6878d4261c4aa6ef1695fd89df59e9b79e69b69dc76c763a80b70c`) ;
- `GLM-Desktop_2.22.22_amd64.AppImage` (`123 087 352` octets, SHA256
  `f57773818927b1c70135bfaedb66a524ce14a8d4c895decaad028c0ba90966d9`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.22-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.22 OK : `pacman -Q glm-desktop` =
  `2.22.22-1`, `glm --version` = `glm 2.22.22`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0). AppImage produite
  par `scripts/build-appimage.sh`, signée GPG.

## [2.22.21] — 2026-12-24

### Ajouté
- **Journal d'audit lisible dans l'UI** (Réglages → Journal d'audit) : vue
  chronologique fusionnant événements système (catalogue, approbations), appels
  d'outils récents (statut, auto-approbation, classe de sécurité, injection,
  durée, session) et événements des connecteurs. Filtres Tout / Système /
  Outils / Connecteurs / Sécurité & refus, compteur et actualisation.
- Table `audit_events` (migration v36, rétention des 500 derniers événements) ;
  enregistrement des installations/désinstallations du catalogue et des
  révocations / listes noires d'approbations.
- Commandes Tauri `audit_events` et `audit_tool_calls` (200 derniers appels
  toutes sessions, titre de session inclus).

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **692 passés / 0 échec / 24 ignorés**
  (dont 2 nouveaux tests `glm-memory` audit/événements et rétention, 1 nouveau
  fichier de tests front SettingsAudit à 3 cas).
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (**350 tests / 78 fichiers**),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.21-1-x86_64.pkg.tar.zst` (`20 924 062` octets, SHA256
  `036ea0b4be2d2533a33921af27f4d75f65c49b1616b80b90302b766451a8e8f5`) ;
- `GLM-Desktop_2.22.21_amd64.AppImage` (`123 087 352` octets, SHA256
  `fdadcba6935c67cfc135577deea756c4ff25f042a5734a60ad6517cc4143699a`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.21-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.21 OK : `pacman -Q glm-desktop` =
  `2.22.21-1`, `glm --version` = `glm 2.22.21`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), 2 modèles de chat,
  Computer Use ✓, Voix Piper prête. Base utilisateur migrée en schéma v36
  (`audit_events` présente). AppImage produite par `scripts/build-appimage.sh`,
  signée GPG.

## [2.22.20] — 2026-12-24

### Ajouté
- **Carte de premier lancement** dans l'état vide du chat : affiche le GPU/VRAM
  détecté, la RAM, le modèle actif, et propose des raccourcis vers
  Modèles & Providers, Planificateur & validation (Réglages → Flotte) et
  Missions. Non bloquante et disponible dans les deux langues.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **690 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (347 tests / 77 fichiers),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.20-1-x86_64.pkg.tar.zst` (`20 906 231` octets, SHA256
  `85434fbcc32af37f37dbd3d21e7560849393d1ddfcaa4831178d79e649df3938`) ;
- `GLM-Desktop_2.22.20_amd64.AppImage` (`123 050 488` octets, SHA256
  `8199b0fa4045306a6da49fc1b2a48e0e200432a018c318d2aeefeafa33d269d9`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.20-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.20 OK : `pacman -Q glm-desktop` =
  `2.22.20-1`, `glm --version` = `glm 2.22.20`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0). AppImage produite
  par `scripts/build-appimage.sh`, signée GPG.

## [2.22.19] — 2026-12-24

### Ajouté
- **Désinstallation depuis le catalogue** : les entrées installées (serveur MCP,
  compétence, bot non prédéfini) peuvent être retirées depuis Réglages →
  Intégrations, avec fermeture du client MCP associé et vérification de
  signature/permissions avant opération.
- **README anglais** (`README.en.md`) avec lien depuis le README français et le
  site ; résumé des capacités, installation, modèles locaux et qualité.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **690 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (347 tests / 77 fichiers),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.19-1-x86_64.pkg.tar.zst` (`20 905 720` octets, SHA256
  `a4206731440be084557736a4e32298298f154793562dc4f81cab4f018c00221b`) ;
- `GLM-Desktop_2.22.19_amd64.AppImage` (`123 054 584` octets, SHA256
  `0d4215d196389a149dceac2fd00f66b141e45cfdead4ccb302ec5b827b4b89f1`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.19-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.19 OK : `pacman -Q glm-desktop` =
  `2.22.19-1`, `glm --version` = `glm 2.22.19`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), 2 modèles de chat,
  Computer Use ✓, Voix Piper prête. AppImage produite par
  `scripts/build-appimage.sh`, signée GPG.

## [2.22.18] — 2026-12-24

### Ajouté
- **Catalogue vérifié MCP / compétences / bots** dans Réglages → Intégrations :
  - 7 entrées embarquées (3 serveurs MCP : Context7, Fetch, Memory ; 2
    compétences : Revue d'API REST, Post-mortem incident ; 2 bots : Sécurité
    applicative, Architecte système) ;
  - chaque entrée est signée avec la clé **Minisign** du projet et vérifiée à
    l'affichage et à l'installation (signature invalide = installation
    bloquée) ;
  - **permissions déclaratives** contrôlées avant installation (MCP :
    `mcp` + réseau ; compétence : `skills` uniquement ; bot : `read`/`skills`
    uniquement, aucune permission shell/écriture/MCP) ;
  - installation en un clic : ajout du serveur MCP, import de la compétence
    dans le dossier local ou création du bot ; état « Installé » détecté ;
  - tests Rust : signatures valides, entrée modifiée rejetée, permissions
    dangereuses ou inconnues rejetées.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **690 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (347 tests / 77 fichiers),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.18-1-x86_64.pkg.tar.zst` (`20 906 918` octets, SHA256
  `1f1f249953044633e20129229219e4ad636c4cbd8311e9262db3fb31c185cd89`) ;
- `GLM-Desktop_2.22.18_amd64.AppImage` (`123 050 488` octets, SHA256
  `4a59afe74c5835dba094cd28684e0939b9cfc3cdba7c05a74325e5c923a86161`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.18-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.18 OK : `pacman -Q glm-desktop` =
  `2.22.18-1`, `glm --version` = `glm 2.22.18`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), 2 modèles de chat,
  Computer Use ✓, Voix Piper prête, 17 adaptateurs installés sur 17. Le
  catalogue signé est disponible dans Réglages → Intégrations. AppImage
  produite par `scripts/build-appimage.sh`, signée GPG.

## [2.22.17] — 2026-12-24

### Ajouté
- **Connecteurs Forgejo, GitLab, Linear et Nextcloud** (15 services au total) :
  - Forgejo : lister les dépôts, lire/créer une issue (jeton personnel, URL
    d'instance) ;
  - GitLab : lister les projets, lire/créer une issue (jeton personnel) ;
  - Linear : lire/créer une issue via GraphQL (clé API personnelle) ;
  - Nextcloud : lister/lire/créer des notes (identifiant + mot de passe
    d'application, Notes activée).
  - Authentifications dédiées (`token` Forgejo, `PRIVATE-TOKEN` GitLab,
    `Authorization` Linear, Basic + `OCS-APIRequest` Nextcloud), icônes, i18n
    FR/EN et schémas d'outils mis à jour.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **687 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (347 tests / 77 fichiers),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.17-1-x86_64.pkg.tar.zst` (`20 870 465` octets, SHA256
  `8efa5ca8a836b3afc742f52a0bb6623459c3c6693a190574cb28f074ef2cb1af`) ;
- `GLM-Desktop_2.22.17_amd64.AppImage` (`123 030 008` octets, SHA256
  `991fcc1651e9da9f8ba51f5fc166128b007851b16423826cd81866e2dc4f7078`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.17-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.17 OK : `pacman -Q glm-desktop` =
  `2.22.17-1`, `glm --version` = `glm 2.22.17`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), 2 modèles de chat,
  Computer Use ✓, Voix Piper prête, 17 adaptateurs installés sur 17. Les
  nouveaux connecteurs sont seedés au prochain lancement de l'application
  (15 services). AppImage produite par `scripts/build-appimage.sh`, signée GPG.

## [2.22.16] — 2026-12-24

### Ajouté
- **Presets de modèles locaux par palier VRAM** : nouvelle section dans
  Réglages → Modèles & Providers. Elle détecte la VRAM (`hardware_info`) et
  propose les modèles adaptés au palier (6 / 12 / 16 / 24 Go) avec leur
  commande `ollama pull`, un badge « Installé » et la copie en un clic. Les
  modèles restent à valider dans Réglages → Flotte ; `glm doctor` privilégie
  les modèles validés.
- **Passerelle MCP GLM Desktop enrichie** : `glm-desktop --mcp` expose en
  lecture seule, en plus des outils web/mémoire/sessions/bots, les prompts,
  les documents indexés, la recherche plein texte dans les documents et les
  missions persistées. Utile aux agents externes (OpenCode, Claude Code, etc.).

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **686 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (347 tests / 77 fichiers),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.16-1-x86_64.pkg.tar.zst` (`20 850 414` octets, SHA256
  `e5080dd7d1047a3704d7f3bc2abff76850185d31900555d5648000d8bb87844f`) ;
- `GLM-Desktop_2.22.16_amd64.AppImage` (`123 009 528` octets, SHA256
  `f999169bb1bd9cdba0f5e29a004dbee1df0e544aab5bd0378aaf698f50e6965f`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.16-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.16 OK : `pacman -Q glm-desktop` =
  `2.22.16-1`, `glm --version` = `glm 2.22.16`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), 2 modèles de chat,
  conseil `lfm3:1.7b (planificateur validé 5/5)`, Computer Use ✓, Voix Piper
  prête, **17 adaptateurs installés sur 17**. AppImage produite par
  `scripts/build-appimage.sh`, signée GPG.

## [2.22.15] — 2026-12-24

### Modifié
- **Recommandation locale plus intelligente** : `glm doctor` croise la VRAM
  avec la capacité planificateur validée (`fleet.plannerCapability`) ; un
  modèle plus grand non validé ne passe plus devant un modèle validé, et un
  avertissement explique s'il a échoué ou s'il s'agit d'un modèle ignoré.
- **Thinking automatique par modèle** : nouveau réglage
  `fleet.plannerThinkingMode` (`Auto` / `Désactivé` / `Activé`) dans
  Réglages → Flotte. En `Auto`, `think:false` est transmis à Ollama si la
  dernière validation réussie du modèle a été obtenue sans thinking. Le mode
  utilisé (`disableThinking`) est enregistré dans `fleet.plannerCapability` ;
  l'ancien booléen `fleet.plannerDisableThinking` reste compatible.
- L'installeur configure `fleet.plannerThinkingMode=auto`.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **685 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345 tests / 76 fichiers),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.15-1-x86_64.pkg.tar.zst` (`20 841 494` octets, SHA256
  `84886aaeefb3a24a952235705a3f10882dc71c8359a30c6ce9d1bb5e8afc40cc`) ;
- `GLM-Desktop_2.22.15_amd64.AppImage` (`123 005 432` octets, SHA256
  `9ff46bcc914c978230ac11801dc3ac594c89c7e1d47cafc04dc15d0724c29453`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.15-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.15 OK : `pacman -Q glm-desktop` =
  `2.22.15-1`, `glm --version` = `glm 2.22.15`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), conseil
  `lfm3:1.7b (VRAM 6.0 Go, planificateur validé 5/5)` — le modèle plus grand
  `qwen3.5:4b` non validé est écarté avec avertissement. `fleet.plannerThinkingMode=auto` ;
  capacités `gemma4:e2b` 5/5 et `lfm3:1.7b` 5/5 avec `disableThinking=true`.
  Voix Piper prête, **17 adaptateurs installés sur 17**. AppImage produite par
  `scripts/build-appimage.sh`, signée GPG.

## [2.22.14] — 2026-12-23

### Corrigé
- **`glm doctor` Computer Use KDE** : le diagnostic vérifie désormais que le
  daemon `ydotool` fonctionne réellement (socket `/run/user/<uid>/.ydotool_socket`
  ou service `ydotool.service` actif) et que `/dev/uinput` est accessible en
  écriture, au lieu de seulement vérifier la présence des binaires. Les
  avertissements donnent l'action corrective (`systemctl --user enable --now
  ydotool.service`, ACL/udev `/dev/uinput`).

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **680 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345 tests / 76 fichiers),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.14-1-x86_64.pkg.tar.zst` (`20 836 121` octets, SHA256
  `52ba69f28ad35b71df97a3bb7b09ebc85d431ce45ae6afac4020426ab6097e73`) ;
- `GLM-Desktop_2.22.14_amd64.AppImage` (`123 009 528` octets, SHA256
  `21b7b453fb432404f7c5206575f3352123077ccfe9592827c280ecd796052f5d`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.14-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.14 OK : `pacman -Q glm-desktop` =
  `2.22.14-1`, `glm --version` = `glm 2.22.14`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), Ollama avec
  **2 modèles de chat** (`gemma4:e2b`, `lfm3:1.7b`), Computer Use KDE (clavier/souris
  et daemon input) vérifié, Voix Piper prête, **17 adaptateurs installés sur
  17**. AppImage produite en une commande par `scripts/build-appimage.sh`,
  signée GPG, non lancée pour éviter l'intégration automatique AppImageLauncher.

## [2.22.13] — 2026-12-23

### Modifié
- **Parsing du planificateur durci** : `depends_on` et `files_scope` acceptent
  désormais une chaîne vide (ou séparée par des virgules) au lieu d'une liste,
  et l'extraction JSON est équilibrée. Les petits modèles locaux qui écrivent
  `""` au lieu de `[]` ne sont plus rejetés.
- **`lfm3:1.7b` validé 5/5** au planificateur en **122,2 s** cumulées avec
  `think:false` (`fleet.plannerDisableThinking=true`) ; `gemma4:e2b` reste
  **5/5** en **33,4 s** avec ce réglage (contre 62,8 s avant). Le mode thinking
  par défaut de lfm3 peut consommer tout le budget de 4 096 tokens sans JSON
  final.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **679 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345 tests / 76 fichiers),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.13-1-x86_64.pkg.tar.zst` (`20 835 905` octets, SHA256
  `003475754e13906f679cdc6987e29950a01f27643941b770efaa6ea0a1ad5c15`) ;
- `GLM-Desktop_2.22.13_amd64.AppImage` (`123 009 528` octets, SHA256
  `9ce9f4ee33c297d7131cd92e43eedf6782cf3af87426ed900523db30598b6cca`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.13-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.13 OK : `pacman -Q glm-desktop` =
  `2.22.13-1`, `glm --version` = `glm 2.22.13`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), Ollama avec
  **2 modèles de chat** (`gemma4:e2b`, `lfm3:1.7b`), Voix Piper prête,
  **17 adaptateurs installés sur 17**. Capacités en base :
  `gemma4:e2b` **5/5** et `lfm3:1.7b` **5/5** (`fleet.plannerDisableThinking=true`).
  AppImage produite en une commande par `scripts/build-appimage.sh`, signée
  GPG, non lancée pour éviter l'intégration automatique AppImageLauncher.

## [2.22.12] — 2026-12-23

### Corrigé
- **Plans d'endpoint CLI (`glm-cli`)** : `materialize_plan` verrouille désormais
  tous les dossiers intermédiaires en `0700` (auparavant `data/` restait en
  `0755` selon l'umask), ce qui faisait échouer le test CI
  `materializes_private_plan_and_nested_file`. Le test vérifie maintenant
  `data/` et `data/settings`.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **676 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345 tests / 76 fichiers),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.12-1-x86_64.pkg.tar.zst` (`20 834 833` octets, SHA256
  `49d2f1a3e6d533b76e9140339416c17e2ddbb2d40ffb8032c7b1055b0269bce2`) ;
- `GLM-Desktop_2.22.12_amd64.AppImage` (`123 009 528` octets, SHA256
  `73afac8c167f5f1fea900d8960ecfb41bbf5ddfd08757d3ec854c4c70d86d446`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.12-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.12 OK : `pacman -Q glm-desktop` =
  `2.22.12-1`, `glm --version` = `glm 2.22.12`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), Ollama joignable,
  Voix Piper prête, **17 adaptateurs installés sur 17**. AppImage produite en
  une commande par `scripts/build-appimage.sh`, signée GPG, non lancée pour
  éviter l'intégration automatique AppImageLauncher.

## [2.22.11] — 2026-12-23

### Corrigé
- **Vérificateur JSON des missions durci** : extraction du premier objet JSON
  équilibré, réparation des défauts fréquents des petits modèles locaux
  (fences Markdown, virgules finales, valeurs manquantes comme `"line":,`,
  retours à la ligne/guillemets internes, types de champs tolérants) et
  tentative unique de réparation guidée si la réponse reste invalide. Le
  fail-closed est conservé : résumé et justifications obligatoires, constats
  bloquants et éléments manquants forcent toujours l'échec, une réponse
  invalide après réparation reste une erreur.
- **Benchmark réel `gemma4:e2b` `bug-fix`** : **1/1 en 212,9 s** (193,6 s de
  mission, 3 sous-agents, vérification déterministe OK, verdict LLM **PASS**,
  2 appels d'orchestration, 0 $). Le parsing tolérant a réparé la réponse sans
  appel supplémentaire. L'ancien run en échec (243,2 s, JSON invalide) est
  conservé dans
  `benchmarks/results/gemma4-e2b-bug-fix-before-verifier-fix.json`.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **676 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345 tests / 76 fichiers),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.11-1-x86_64.pkg.tar.zst` (`20 842 032` octets, SHA256
  `6156738751551415de9bfa7d542b45cad64be0cce66a766b58976ecaf0585212`) ;
- `GLM-Desktop_2.22.11_amd64.AppImage` (`123 009 528` octets, SHA256
  `fb2a4bfbbd257a7fb533cca372a2f4bcfc93a663c22db0694adeb513646c6a51`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.11-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.11 OK : `pacman -Q glm-desktop` =
  `2.22.11-1`, `glm --version` = `glm 2.22.11`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), Ollama avec
  **2 modèles de chat** (`gemma4:e2b`, `lfm3:1.7b`), Voix Piper prête,
  **17 adaptateurs installés sur 17**. AppImage produite en une commande par
  `scripts/build-appimage.sh`, signée GPG, non lancée pour éviter
  l'intégration automatique AppImageLauncher.

## [2.22.10] — 2026-12-23

### Modifié
- **Retrait de `qwen3.5`** : le modèle `qwen3.5:4b` est supprimé d'Ollama et
  toutes ses références actives sont retirées (listes de préférence front,
  `glm doctor`, installeur, textes i18n, tests, README et documentation). Les
  deux modèles locaux retenus sont `gemma4:e2b` (planificateur et worker par
  défaut) et `lfm3:1.7b`, avec `nomic-embed-text` pour les embeddings.
- **Planificateur par défaut** : `gemma4:e2b` remplace l'ancien 4B dans les
  valeurs par défaut de l'installeur, la documentation et la configuration
  utilisateur.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **671 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345 tests / 76 fichiers),
  `pnpm build` et `pnpm e2e` (40 tests) : OK.
- `pnpm audit --prod --audit-level=high` et `cargo deny check` : OK ;
  `cargo audit` : 2 avertissements autorisés, aucune vulnérabilité bloquante.

### Assets
- `glm-desktop-2.22.10-1-x86_64.pkg.tar.zst` (`20 829 138` octets, SHA256
  `e6c99250c069129bffafb5283b08a670f69025e37716cad96ee697194798c029`) ;
- `GLM-Desktop_2.22.10_amd64.AppImage` (`123 009 528` octets, SHA256
  `98ce54422d6248a78e148a4fb5a456d6f834fd1ad523cda7a53768efa429998b`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.10-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.10 OK : `pacman -Q glm-desktop` =
  `2.22.10-1`, `glm --version` = `glm 2.22.10`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), Ollama avec
  **2 modèles de chat** (`gemma4:e2b`, `lfm3:1.7b`), Voix Piper prête,
  **17 adaptateurs installés sur 17**. `qwen3.5:4b` supprimé d'Ollama ;
  planificateur configuré sur `gemma4:e2b`. AppImage produite en une commande
  par `scripts/build-appimage.sh`, signée GPG, non lancée pour éviter
  l'intégration automatique AppImageLauncher.

## [2.22.9] — 2026-12-22

### Modifié
- **Retrait de Hermes Agent** : Hermes (`hermes`) est retiré de la Flotte
  (registre, endpoint, UI, tests, documentation). Son binaire
  `~/.local/bin/hermes`, ses données `~/.hermes` et ses caches sont supprimés ;
  les réglages `fleet.agentEndpoint.hermes` et `fleet.agentProbe.hermes` sont
  nettoyés de la base. La Flotte compte désormais **17 adaptateurs**.
- **Proxy de comptage généralisé** : le plan persistant Hermes et son
  exception au proxy de coût sont supprimés ; **tous** les adaptateurs restants
  sont mesurés par `glm-meter` dans la Flotte. Le benchmark Flotte documente
  aussi la campagne 2.22.7 comme historique (Hermes inclus à l'époque).

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **671 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345 tests / 76 fichiers),
  `pnpm build` et `pnpm e2e` : OK.

### Assets
- `glm-desktop-2.22.9-1-x86_64.pkg.tar.zst` (`20 824 867` octets, SHA256
  `7df81f19b8523489993227563f76f5425b0a3a4b019692047c563c61c524fb3a`) ;
- `GLM-Desktop_2.22.9_amd64.AppImage` (`123 005 432` octets, SHA256
  `45c98f04c995db49942c30331812979676fc460e3d5e8a5a25e3d238a85133f6`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.9-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- ``pkexec pacman -U` du paquet 2.22.9 OK : `pacman -Q glm-desktop` =
  `2.22.9-1`, `glm --version` = `glm 2.22.9`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), Voix Piper prête,
  **17 adaptateurs installés sur 17** ; Hermes absent du registre et
  `~/.local/bin/hermes` / `~/.hermes` supprimés. `glm benchmark agents
  --dry-run` valide les 5 fixtures. AppImage produite en une commande par
  `scripts/build-appimage.sh` (bundling Tauri/linuxdeploy direct), non lancée
  pour éviter l'intégration automatique AppImageLauncher.`

## [2.22.8] — 2026-12-22

### Ajouté
- **Coût réel des agents CLI dans la Flotte** : nouveau crate partagé
  `glm-meter` (proxy HTTP local de comptage des jetons/coût, déjà utilisé par
  `glm benchmark agents`). Chaque run d'agent configuré passe par un proxy
  local éphémère ; le coût annoncé par le provider ou estimé via la grille
  indicative alimente `agent_runs.cost_usd`, les vues Coûts/statistiques et les
  budgets. Clés API jamais journalisées, commentaires SSE filtrés.
- **Hermes** : exclu du proxy par run (plan persistant avec gateway partagé)
  pour ne pas casser ses runs suivants ; repli sur l'extraction de coût de
  sortie.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **673 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345 tests / 76 fichiers),
  `pnpm build` et `pnpm e2e` : OK.
- Test réel Deploy Portal : `qwen` sur `bug-fix` via
  `deepseek-ai/deepseek-v4.1-flash-1214` réussi (10,7 s, 43 960/513 jetons,
  11 requêtes, 0,0124 $ estimés).

### Assets
- `glm-desktop-2.22.8-1-x86_64.pkg.tar.zst` (`20 835 557` octets, SHA256
  `5bf3a74074bcd0fe3b863fd463116f2a35e140539384d42c7be9ce39cfbde949`) ;
- `GLM-Desktop_2.22.8_amd64.AppImage` (`123 013 624` octets, SHA256
  `14ce1be4233821dc8b62b6fa5d43ef303b677e72236ed6d282479bb83959a5eb`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.8-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- ``pkexec pacman -U` du paquet 2.22.8 OK : `pacman -Q glm-desktop` =
  `2.22.8-1`, `glm --version` = `glm 2.22.8`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), Voix Piper prête,
  18 adaptateurs détectés. Test réel du binaire installé via Deploy Portal /
  `deepseek-ai/deepseek-v4.1-flash-1214` : `qwen` sur `bug-fix` réussi
  (12,1 s, 0,0125 $, 43 979/556 jetons, 11 requêtes). AppImage produite en une
  commande par `scripts/build-appimage.sh` (bundling Tauri/linuxdeploy direct),
  non lancée pour éviter l'intégration automatique AppImageLauncher.`

## [2.22.7] — 2026-12-22

### Ajouté
- **Benchmark Flotte sur dépôts réels** : `glm benchmark agents --repo <chemin>
  --goal ... --verify ... [--acceptance ...] [--protect ...]` clone un dépôt
  Git réel, exécute la mission sur chaque agent configuré et vérifie
  résultat, intégrité des fichiers protégés et diff, sans écrire dans le
  dépôt source.
- **Coût et jetons par agent** : proxy HTTP local transparent (OpenAI,
  Anthropic, Gemini, streaming retransmis), comptage des requêtes, jetons
  entrée/sortie/cache et coût (`reportedCostUsd` OpenRouter sinon
  `estimatedCostUsd` avec les prix indicatifs de l'application) dans la
  sortie texte et le JSON.
- **Campagne de référence sur 4 dépôts réels** : `itsdangerous`,
  `more-itertools`, `sqlparse` et `chalk` épinglés, avec bugs injectés,
  checkers protégés, scripts `benchmarks/fleet-real-repos/prepare.sh` et
  `run.sh`, et rapports `benchmarks/results/fleet-real-*.json`.

### Corrigé
- **Antigravity** : le template headless utilise désormais
  `agy --dangerously-skip-permissions -p` ; sans cette option, les outils
  d'édition/shell étaient auto-refusés en mode headless (« permission
  required... auto-denied ») et les missions échouaient sans modifier les
  fichiers. Bug révélé par le benchmark sur dépôts réels.
- **Isolation des dépôts réels** : le clone temporaire du benchmark supprime
  son remote `origin` ; certains CLI (OpenClaw) suivaient l'URL du dépôt source
  et pouvaient modifier la source au lieu du clone.
- **OpenClaw** : le workspace configuré est désormais `.` (dossier de travail
  courant) au lieu du dossier de configuration d'endpoint ; sinon l'agent ne
  voyait pas les fichiers du dépôt et cherchait le checker ailleurs. Bug
  révélé par le benchmark sur dépôts réels.
- **Proxy de comptage** : les commentaires SSE (`: OPENROUTER PROCESSING`)
  sont filtrés au relais ; le SDK Gemini d'Antigravity les rejetait comme
  chunks invalides sur certains runs.

### Vérifié
- `**Campagne sur 4 dépôts réels** (`itsdangerous`, `more-itertools`,
  `sqlparse`, `chalk`, 18 agents, 72 runs) : **71/72 réussis (98,6 %)**, 0
  fichier protégé modifié, 1270,3 s, 3,1574 $ de coût suivi (1,8094 $ annoncés
  OpenRouter + 1,3480 $ estimés DeepSeek), 7,95 M jetons d'entrée dont 89 % en
  cache ; seul échec : Gemini CLI en timeout de 180 s sur `more-itertools`.
  Rapports `benchmarks/results/fleet-real-*.json`, synthèse dans
  `docs/BENCHMARK.md`. Correctifs issus du benchmark : Antigravity
  `--dangerously-skip-permissions`, workspace OpenClaw `.`, remote `origin`
  retiré du clone temporaire, commentaires SSE filtrés par le proxy.`
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **672 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (`345 tests / 76 fichiers`), `pnpm build` et
  `pnpm e2e` : OK.

### Assets
- `glm-desktop-2.22.7-1-x86_64.pkg.tar.zst` (`20 793 976` octets, SHA256
  `aa83113b5da304fdb0b4de0a48fda40bd7bdd0fc42def8d2f8a0ab55dd2a1c32`) ;
- `GLM-Desktop_2.22.7_amd64.AppImage` (`122 948 088` octets, SHA256
  `290e7ceb8579f31258cbd6619463c3bfd2711d702f335707067d407f4cc64149`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.7-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- ``pkexec pacman -U` du paquet 2.22.7 OK : `pacman -Q glm-desktop` =
  `2.22.7-1`, `glm --version` = `glm 2.22.7`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm benchmark agents --dry-run --repo` valide une tâche
  de dépôt réel. Sonde réelle finale `glm doctor agents --deep` sur le binaire
  installé : **18/18 validés**, 0 échec (exit 0 ; durées de 2.2 à
  15.6 s). AppImage produite en une commande par
  `scripts/build-appimage.sh` (bundling Tauri/linuxdeploy direct), non lancée
  pour éviter l'intégration automatique AppImageLauncher.`

## [2.22.6] — 2026-12-22

### Ajouté
- **Benchmark reproductible de la Flotte** : `glm benchmark agents` compare
  les 18 adaptateurs sur 5 tâches réelles (`bug-fix`, `long-mission`,
  `feature`, `document`, `audit`) avec vérification déterministe, fichiers
  protégés contrôlés et métriques de diff (fichiers, ajouts, suppressions).
  Options `--agent`, `--task`, `--repeat`, `--timeout`, `--dry-run`, `--list`,
  `--output`, `--json`, `--keep` ; isolation totale (dossiers temporaires,
  secrets par env, base en lecture seule).
- **Rapport de référence** : `benchmarks/results/fleet-2.22.6.json` et synthèse
  dans `docs/BENCHMARK.md`.

### Corrigé
- **Build AppImage** : `scripts/build-appimage.sh` remplace le contournement
  manuel (`chmod -R a+rX`, `umask 022`, `linuxdeploy` lancé à la main).
  `appimagetool` refusait les icônes et le `.desktop` en mode 0600 (permissions
  des sources + cache `appimage_deb` résiduel) ; le script normalise les
  permissions, nettoie `target/release/bundle/appimage{,_deb}` et produit
  l'AppImage en une commande.
- **Crush** : la configuration est exposée via `CRUSH_GLOBAL_CONFIG` dans un
  répertoire global isolé (`crush.json` 0600) ; l'ancienne variable
  `CRUSH_CONFIG` est ignorée par Crush v1, qui affichait « No providers
  configured » hors du dossier de travail. Bug révélé par le benchmark Flotte.
- **Benchmark Flotte** : les plans persistants (Hermes) utilisent un cache
  dédié (`~/.cache/glm-desktop/fleet-benchmark/<agent>`) au lieu d'un dossier
  temporaire recopié à chaque run ; les échecs incluent un extrait assaini de
  la sortie du CLI.
- **Sonde réelle** : les plans persistants (Hermes) utilisent le cache
  `~/.cache/glm-desktop/fleet/<agent>` en sonde profonde au lieu du dossier
  temporaire, évitant un dossier `/tmp` d'environ 500 Mo et un gateway
  résiduel à chaque `glm doctor agents --deep`.

### Vérifié
- **Benchmark Flotte** : `glm benchmark agents` sur les 18 agents configurés et
  5 tâches réelles : **90/90 réussis** (100 %), 0 échec de vérification,
  0 fichier protégé modifié, 829,1 s cumulées ; durées moyennes de 3,6 s (Pi)
  à 22,1 s (OpenClaw) par tâche. Rapport
  `benchmarks/results/fleet-2.22.6.json`.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **667 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (`345 tests / 76 fichiers`), `pnpm build` et
  `pnpm e2e` : OK.

### Assets
- `glm-desktop-2.22.6-1-x86_64.pkg.tar.zst` (`20 748 314` octets, SHA256
  `dd5293680a4083ffa31c924a821661992f64ff43e04ad79cc516ef2b569a436f`) ;
- `GLM-Desktop_2.22.6_amd64.AppImage` (`122 956 280` octets, SHA256
  `0772fb9ab6557289aaa8b346aa8e71f9b2e7470fda05631ed0ac6ad075794d2f`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.6-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- ``pkexec pacman -U` du paquet 2.22.6 OK : `pacman -Q glm-desktop` =
  `2.22.6-1`, `glm --version` = `glm 2.22.6`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), 18 adaptateurs
  détectés. `glm benchmark agents --dry-run` valide les 5 fixtures. Sonde
  réelle finale `glm doctor agents --deep` sur le binaire installé :
  **18/18 validés**, 0 échec (exit 0 ; durées de 2.3 à
  28.7 s), sans dossier `/tmp` résiduel pour Hermes. AppImage
  produite en une commande par `scripts/build-appimage.sh` (bundling
  Tauri/linuxdeploy direct, permissions 0644 de l'AppDir vérifiées), non
  lancée pour éviter l'intégration automatique AppImageLauncher.`

## [2.22.5] — 2026-12-22

### Modifié
- **Retrait d'Aider** : Aider (`aider`) est retiré de la Flotte (registre,
  endpoint, UI, documentation) en 2.22.5 ; les réglages
  `fleet.agentEndpoint.aider` et `fleet.agentProbe.aider` sont nettoyés.
- **Flotte** : 18 adaptateurs intégrés restants, tous routables et validés par
  la sonde réelle.
- **Documentation** : `docs/ADAPTERS.md` régénéré (18 adaptateurs), README et
  page de l'application alignés.

### Vérifié
- Sonde réelle finale `glm doctor agents --deep` sur le binaire installé :
  **18/18 validés**, 0 échec (exit 0 ; durées de 2,8 à 29,9 s).
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **661 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345 tests / 76 fichiers),
  `pnpm build` et `pnpm e2e` (40/40, axe 0) : OK.

### Assets
- `glm-desktop-2.22.5-1-x86_64.pkg.tar.zst` (`20 635 037` octets, SHA256
  `0a315d4080a5e9f90f2b79ebcd37495d967a31cef4e4a44668cc0c6f3521df8e`) ;
- `GLM-Desktop_2.22.5_amd64.AppImage` (`122 948 088` octets, SHA256
  `a07c61c2f849d941903c626577f7bd341eac60603ea4b36893654d9195bf5cf8`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.5-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.5 OK : `pacman -Q glm-desktop` =
  `2.22.5-1`, `glm --version` = `glm 2.22.5`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), 18 adaptateurs
  détectés (Aider absent). Sonde réelle finale `glm doctor agents --deep` sur
  le binaire installé : **18/18 validés**, 0 échec (exit 0 ; durées de 2,8 à
  29,9 s). AppImage produite et signée (bundling final via `linuxdeploy` avec
  `APPIMAGE_EXTRACT_AND_RUN=1` et `umask 022`), non lancée pour éviter
  l'intégration automatique AppImageLauncher.

## [2.22.4] — 2026-12-22

### Modifié
- **Retrait des agents à compte éditeur** : Amp, Cursor CLI, Kiro CLI et
  Plandex sont retirés de la Flotte (registre, endpoints, UI, documentation).
  Ils exigent une authentification ou un compte éditeur et ne peuvent pas être
  routés de façon fiable.
- **Flotte** : 19 adaptateurs intégrés restants, tous routables et validés par
  la sonde réelle ; les réglages `fleet.agentEndpoint.*` et
  `fleet.agentProbe.*` des agents retirés sont nettoyés.
- **Documentation** : `docs/ADAPTERS.md` régénéré (19 adaptateurs, section
  « Adaptateurs retirés »), README et page de l'application alignés.

### Corrigé
- **Sonde réelle** : la détection du mot `OK` dans la sortie gère désormais les
  JSON indentés précédés d'avertissements et les échappements `\n` ; Gemini CLI
  pouvait créer `.glm-probe` avec `OK` tout en étant marqué en échec.

### Vérifié
- **Test long multi-fichiers** (projet Python `calc.py` + `test_calc.py` avec
  4 tests unittest, vérification déterministe de l'API et des tests) sur les
  19 agents configurés : **19/19 réussis**, durées de 2,8 s (Pi) à 32,2 s
  (Hermes), 176,6 s au total.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **662 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345 tests / 76 fichiers),
  `pnpm build` et `pnpm e2e` (40/40, axe 0) : OK.

### Assets
- `glm-desktop-2.22.4-1-x86_64.pkg.tar.zst` (`20 641 250` octets, SHA256
  `5db9ca70f9516e0e49c6ce8d4ba67212f64dd110a7fd1b60092a82c7f5699234`) ;
- `GLM-Desktop_2.22.4_amd64.AppImage` (`122 952 184` octets, SHA256
  `9603cc172ce0493307b91c79dfe6e1c985509b047207f6aed4503e52f1a2bad1`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.4-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.4 OK : `pacman -Q glm-desktop` =
  `2.22.4-1`, `glm --version` = `glm 2.22.4`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), 19 adaptateurs
  détectés. Sonde réelle finale `glm doctor agents --deep` sur le binaire
  installé : **19/19 validés**, 0 échec (exit 0 ; durées de 2,8 à 42,8 s).
  AppImage produite et signée (bundling final via `linuxdeploy` avec
  `APPIMAGE_EXTRACT_AND_RUN=1` et `umask 022`), non lancée pour éviter
  l'intégration automatique AppImageLauncher.

## [2.22.3] — 2026-12-22

### Ajouté
- **Validation complète de la flotte** : les 23 adaptateurs intégrés sont
  installés/détectés ; 20/23 sont validés par la sonde réelle (Claude Code,
  OpenCode, Codex CLI, Gemini CLI, Aider, Goose, Crush, Amp, Qwen Code,
  GitHub Copilot CLI, Droid, iFlow CLI, Hermes Agent, Pi Coding Agent,
  OpenClaw, Antigravity CLI, Kimi Code, Mistral Vibe, Cline CLI, DSH).

### Corrigé
- **Gemini CLI** : `GEMINI_CLI_AUTH_OVERRIDE=gemini-api-key` pour l'auth par
  clé API en mode headless.
- **Crush** : schéma `crush.json` (`models.large`/`models.small`) et mode
  `-y`.
- **Droid** : `provider: generic-chat-completion-api`, settings valides et
  routage OpenRouter (`deepseek/deepseek-v4.1-flash-1214`).
- **iFlow CLI** : home isolé et `.iflow/settings.json` 0600 (auth
  `openai-compatible`, clé référencée par variable d'environnement).
- **Cline CLI** : `--data-dir` isolé, `data/settings/providers.json` 0600,
  `OPENAI_API_KEY`/`OPENAI_BASE_URL` et `CLINE_TRUST_WORKSPACE=1`.
- **Mistral Vibe** : `config.toml` conforme au schéma (`api_base`,
  `api_key_env_var`, `api_style`, `models.<alias>`, `active_model`,
  approbation automatique).
- **Kimi Code** : template `kimi -p "{{mission}}"` sans `--yolo` incompatible.
- **OpenClaw** : `--local`, workspace et `HOME` isolés par run.
- **Plandex** : template aligné sur les flags actuels de `plandex tell`.
- **Matérialisation** : prise en charge des fichiers de configuration
  imbriqués sûrs (dossiers 0700, fichiers 0600).
- **Routage honnête** : Amp, Cursor CLI et Kiro CLI ne sont plus déclarés
  routables (comptes éditeurs uniquement) ; l'UI affiche « Routage non
  supporté ». Amp passe la sonde via son service natif ; Plandex, Cursor et
  Kiro restent non validés faute de compte/onboarding.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : `**660 passés / 0 échec / 24 ignorés**`.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (`345 tests / 76 fichiers`), `pnpm build` et
  `pnpm e2e` : OK.
- Sonde réelle finale `glm doctor agents --deep` (binaire installé) :
  **20/23 validés**, 3 échecs liés à des comptes/onboarding non fournis
  (Plandex, Cursor CLI, Kiro CLI).

### Assets
- `glm-desktop-2.22.3-1-x86_64.pkg.tar.zst` (`20 648 396` octets, SHA256
  `20eb97ee49acb4545bd02ad206017055f5a38d43b4c2f32a93524634f493bd39`) ;
- `GLM-Desktop_2.22.3_amd64.AppImage` (`122 952 184` octets, SHA256
  `e388afe8a3971a77d1213490ab616413aaaa9dec6a3094e0960fc0f70c5f9daf`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.3-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.3 OK : `pacman -Q glm-desktop` =
  `2.22.3-1`, `glm --version` = `glm 2.22.3`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), les 23 adaptateurs
  sont détectés. Sonde finale installée `glm doctor agents --deep` :
  **20/23 validés** (durées de 2,7 à 42,3 s ; Hermes 33,5 s, Amp 42,3 s) ;
  3 échecs faute de compte/onboarding : Plandex, Cursor CLI, Kiro CLI.
  AppImage produite et signée (bundling final via `linuxdeploy` avec
  `APPIMAGE_EXTRACT_AND_RUN=1` et `umask 022`), non lancée pour éviter
  l'intégration automatique AppImageLauncher.`

## [2.22.2] — 2026-12-22

### Corrigé
- **Sonde des agents routés** : `glm doctor agents --deep` applique désormais
  le réglage `fleet.agentEndpoint.<id>` (fournisseur, modèle et clé Secret
  Service) dans le dossier temporaire de la sonde, sans modifier la
  configuration utilisateur. Les quatre agents configurés — Claude Code,
  OpenCode, Codex CLI et Antigravity CLI — sont validés par la sonde réelle
  (`fleet.agentProbe.*` = `validated`).
- **Compatibilité des protocoles** : `set_agent_endpoint` refuse un
  fournisseur dont le protocole n'est pas accepté par la liaison de l'agent ;
  l'interface ne propose plus que les fournisseurs compatibles ;
  `endpoint_plan` et `effective_endpoint` ignorent une configuration
  incompatible.
- **Claude Code** : le template headless ajoute `--permission-mode acceptEdits`
  pour autoriser les écritures en mode `--print` avec une configuration isolée.
- **Antigravity CLI** : injection alignée sur `agy` 1.6 (`GEMINI_API_KEY`,
  `GOOGLE_GEMINI_BASE_URL` sans `/v1`, `--settings` JSON éphémère) au lieu de
  `ANTIGRAVITY_CONFIG_DIR`, ignoré par le CLI.

### Modifié
- **Documentation générée** : `docs/ADAPTERS.md` actualise la commande Claude
  Code et le mode d'injection Antigravity (`antigravity-env`).
- **Configuration de validation** : entrées OpenRouter dédiées
  `OpenRouter (Anthropic)` et `OpenRouter (Gemini)` (base
  `https://openrouter.ai/api`) pour router Claude Code et Antigravity via les
  API Anthropic Messages et Gemini natives d'OpenRouter ; Codex CLI routé vers
  DeepSeek (`deepseek-flash`, API Responses).

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo test --workspace` : **660 passés / 0 échec / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345 tests / 76 fichiers),
  `pnpm build` et `pnpm e2e` (40/40, axe-core 0 violation) : OK.
- Sonde réelle `glm doctor agents --deep` : **4/4 validés** — Claude Code
  (4,3 s), OpenCode (4,7 s), Codex CLI (3,6 s), Antigravity CLI (8,7 s).

### Assets
- `glm-desktop-2.22.2-1-x86_64.pkg.tar.zst` (`20 636 389` octets, SHA256
  `70397b1ea904240faf6e4b8205fa25865bec8ed0031bf00535140bd0f84928c2`) ;
- `GLM-Desktop_2.22.2_amd64.AppImage` (`122 956 280` octets, SHA256
  `814c246efacc5c97714dbb8e82cb5a1fd13c0de1f65ef73eb3d00eacb5701d26`) ;
- `SHA256SUMS`, signatures GPG `.asc` et
  `glm-desktop-2.22.2-1-x86_64.pkg.tar.zst.minisig`.

### Installation
- `pkexec pacman -U` du paquet 2.22.2 OK : `pacman -Q glm-desktop` =
  `2.22.2-1`, `glm --version` = `glm 2.22.2`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié. `glm doctor` : diagnostic OK (exit 0), seul avertissement
  système `zram de 7.1 Go : 8 Go recommandés`. Sonde installée
  `glm doctor agents --deep` : 4/4 validés (Claude Code 5,0 s, OpenCode 3,8 s,
  Codex CLI 3,5 s, Antigravity CLI 10,3 s). AppImage produite et signée
  (bundling final via `linuxdeploy` avec `APPIMAGE_EXTRACT_AND_RUN=1` et
  `umask 022`), non lancée pour éviter l'intégration automatique AppImageLauncher.

## [2.22.1] — 2026-12-22

### Sécurité
- **Sandbox et Studio** : fermeture des évasions par liens symboliques
  (descendants inexistants sous un lien sortant, liens pendants) dans
  `glm_tools::Sandbox::resolve` et `Studio::Workspace::resolve` ; contrôle
  récursif des ancêtres et des cibles avec limite de profondeur.
- **Fichiers sensibles** : le contrôle `is_sensitive_path` s'applique aussi
  aux cibles canoniques et aux liens symboliques pour `read_file`,
  `read_file_range`, `count_lines`, `edit_file`, `append_file`, `write_file`
  et `ocr`.
- **Approbations shell** : les commandes classées `WRITE` demandent désormais
  une approbation explicite, comme `write_file`/`edit_file` ; seules les
  commandes `SAFE` en lecture seule restent directes.
- **CSP Tauri** : `script-src 'self'` sans `'unsafe-inline'`.

### Modifié
- **Découpage interne** : `glm-memory` réparti en modules par domaine
  (`db_*.rs`, `migrations.rs`, `models.rs`), `tools.rs` en
  `tools/{definitions,execute,tests}.rs`, `images.rs` en
  `images/{providers,tests}.rs`, tests de `commands.rs` extraits et
  dictionnaires i18n séparés (`fr.ts`, `en.ts`).
- **Rotation des clés de signature** : nouvelle clé OpenPGP
  `1FD5F719C223D0FCA930786D876CA28A37D4704A` et nouvelle clé Minisign
  `54160B0A4907BB1F` pour l'updater ; les anciennes clés restent dans
  `packaging/glm-desktop-signing.asc`.

### Vérifié
- `cargo fmt --all -- --check` et
  `cargo clippy --workspace --all-targets -- -D warnings` : OK.
- `cargo test --workspace` : **657 passés / 0 échec / 24 ignorés**.
- `cargo audit` : aucune vulnérabilité (2 avertissements `unmaintained`
  autorisés) ; `cargo deny check` : `advisories ok, bans ok, licenses ok,
  sources ok`.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` : **344 tests / 76 fichiers** ;
  `pnpm build` OK ; `pnpm audit --prod --audit-level=high` : aucune
  vulnérabilité connue.
- `pnpm e2e` : **40/40 passés**, axe-core 0 violation.
- Application installée lancée sous Wayland : `GLM_STARTUP_MS=630`, interface
  rendue avec la CSP durcie.

### Assets
- `glm-desktop-2.22.1-1-x86_64.pkg.tar.zst` (20 582 342 octets, SHA256
  `6c26d54175ecf545ed237edf9d33e83009ee6baed3ec8b5fd25ffd91fe23f4e6`) ;
- `GLM-Desktop_2.22.1_amd64.AppImage` (122 943 992 octets, SHA256
  `4b86bf991d8d2a81418ad4135162a3d3837f0ffd9fbe54e7b024966e9c41da26`) ;
- `SHA256SUMS`, signatures GPG `.asc` et `glm-desktop-2.22.1-1-x86_64.pkg.tar.zst.minisig`
  vérifiées avec la nouvelle clé.

### Installation
- `pkexec pacman -U` du paquet 2.22.1 OK : `pacman -Q glm-desktop` =
  `2.22.1-1`, `glm --version` = `glm 2.22.1`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié.
- `glm doctor` : diagnostic OK (exit 0), seul avertissement système
  `zram de 7.1 Go : 8 Go recommandés`.
- AppImage produite et signée (bundling final via `linuxdeploy` avec
  `APPIMAGE_EXTRACT_AND_RUN=1` et `umask 022`), non lancée pour éviter
  l'intégration automatique AppImageLauncher.

## [2.22.0] — 2026-12-21

### Ajouté
- **Planificateur distinct du worker** : Réglages → Flotte → Planificateur
  expose `fleet.plannerProvider`, `fleet.plannerModel` et un modèle séparé du
  worker actif. La résolution donne la priorité aux réglages explicites, puis
  au planificateur stocké, puis au modèle actif. La vérification et la revue
  de merge restent sur le worker.
- **Mode non-thinking du planificateur** : réglage
  `fleet.plannerDisableThinking` ; Ollama transmet `think: false` au chat de
  planification. La génération est bornée à 4 096 tokens pour éviter les plans
  interminables des petits modèles locaux.
- **Capacité planificateur validée** : les cinq objectifs du benchmark sont
  exécutés par le planificateur depuis Réglages → Flotte, ou avec
  `glm-agent-benchmark --planner-only`. Le résultat est enregistré dans
  `fleet.plannerCapability` (seuil 3/5) et un modèle local de moins de 2B n'est
  accepté que s'il a réussi cette validation.
- **Benchmark à planificateur séparé** :
  `--planner-provider`/`--planner-model` pour un run complet avec un worker
  distinct.

### Modifié
- Le garde-fou ne repose plus uniquement sur la taille pour les petits
  modèles locaux ; le message renvoie vers l'interface ou le benchmark.
- Le résolveur du planificateur ne laisse plus le modèle actif écraser les
  réglages `fleet.planner*` ; les tâches `verify` et `merge_review` utilisent
  le worker actif.

### Vérifié
- `qwen3.5:4b` reste **5/5** sur la suite locale (mesure 2.21.0) ; la
  vérification et la revue utilisent désormais explicitement ce worker.
- `qwen3.5-0.8b-bf16` : le mode non-thinking produit des plans, mais la
  validation réelle donne **2/5** (seuil 3/5) à 4 096 et 8 192 tokens. Le
  garde-fou le refuse donc pour la planification ; il reste utilisable en chat.
- Planificateur DeepSeek `deepseek-flash` + worker local `qwen3.5:4b`,
  tâche `bug-fix` : **1/1** en 141,8 s, vérification déterministe réussie,
  coût planificateur 0,0006 $.
- `cargo test -p glm-llm` **34 passés / 2 ignorés** ;
  `cargo test -p glm-desktop --lib` **322 passés / 19 ignorés** ;
  `pnpm lint`, `pnpm --filter @glm/desktop typecheck` et
  `pnpm --filter @glm/desktop test` : **344 tests Vitest / 76 fichiers** ;
  `cargo clippy` workspace et feature `benchmark` OK.

### Limites
- Le 0,8B n'atteint pas 3 objectifs sur 5 : le POC fine-tuné (1/5) et le
  modèle de base (2/5 en local) ne justifient pas son admission comme
  planificateur. Le 4B reste le planificateur local de référence.
- La validation 0,8B est lente (plusieurs minutes par plan) et produit des
  plans très longs. Le plafond de 4 096 tokens est conservé.
- Le forfait cloud reste nécessaire pour un planificateur rapide ; le worker
  peut rester local.

### Assets
- `glm-desktop-2.22.0-1-x86_64.pkg.tar.zst` (17 748 638 octets, SHA256
  `6b2906bf4e3d5024ad111070b355d1da41d061f7e7ecbf1e966fbb71c0a9cfc2`) ;
- `GLM-Desktop_2.22.0_amd64.AppImage` (122 964 472 octets, SHA256
  `bbd9d89a87ab03be33f131bc122eb08689c8eb6c322b8a32cb2cf586e7e5fd21`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- **Installation en une commande (ajout post-release)** :
  `curl -fsSL https://raw.githubusercontent.com/actionazero/glm-desktop/main/scripts/install.sh | bash`.
  Le script installe les dépendances, Ollama, GLM Desktop, l'agent OpenCode,
  les modèles `qwen3.5:4b`, `gemma4:e2b`, `lfm3:1.7b`, `nomic-embed-text`,
  Whisper/Piper et configure l'application (planner et worker 4B, embeddings,
  voix). Le `qwen3.5-0.8b-bf16` n'est plus installé ; `mmproj-bf16` est un
  projecteur orphelin non requis.
- `pkexec pacman -U` du paquet 2.22.0 OK :
  `pacman -Q glm-desktop` = `2.22.0-1`, `glm --version` = `glm 2.22.0`,
  `pacman -Qkk` = 23 fichiers / 0 fichier modifié.
- `glm doctor` OK (exit 0) : BigLinux · Wayland (KDE Plasma),
  `qwen3.5:4b` conseillé pour 6 Go de VRAM, `qwen3.5-0.8b-bf16:latest`
  présent, Ollama 2 modèles de chat, mémoire 11/11, seul avertissement
  `zram 0.0 Go` (système, non bloquant).
- Le paquet a été installé depuis `release/` ; l'AppImage a été produite et
  signée mais non lancée pour éviter l'intégration AppImageLauncher.

## [2.21.0] — 2026-12-21

### Ajouté
- **Recommandation locale pilotée par la VRAM** : `glm doctor` et le repli de
  chat choisissent le plus grand modèle de chat installé qui tient dans ~60 %
  de la VRAM (6 Go → 4B, 12 Go → 9B, 24 Go → 14B, 32 Go → 32B). Le doctor
  signale le palier supérieur quand le plus grand modèle installé est plus
  petit. L'application charge le matériel au démarrage pour ce repli.
- **Garde-fou planificateur** : les modèles locaux de moins de 2B sont refusés
  avant l'appel au planificateur, avec un message explicite. Le chat simple
  reste disponible ; le `0,8B` n'attend plus 470 s pour échouer (0,0 s).
- **Signalement « chat seul »** : le sélecteur marque les modèles locaux de
  moins de 2B, et le guide de première mission avertit avant une mission.
  L'avertissement « modèle volumineux » ne recommande plus un modèle plus
  petit : il oriente vers 900 s ou le cloud.

### Modifié
- Recommandation locale pour la configuration 16 Go RAM / 6 Go VRAM :
  `qwen3.5:4b` (4,2B, Q4_K_M, vision + outils) pour les missions,
  `qwen3.5-0.8b-bf16` pour le chat rapide et `nomic-embed-text` pour les
  embeddings. `minicpm5-2b` n'est plus retenu dans les préférences.
- `qwen3.5:4b` passe `bug-fix` 2/2 à 900 s (348,9 s puis 432,4 s, moyenne
  390,7 s) et la suite complète **5/5** (2 443,7 s) ; le 0,8B échoue au
  planificateur mais répond en chat simple.
- `docs/BENCHMARK.md`, `benchmarks/results/README.md`, `README.md` et
  `docs/MODULES.md` documentent les paliers VRAM et le garde-fou.

### Vérifié
- `cargo fmt --all -- --check`, `cargo clippy` (workspace et feature
  `benchmark`) OK.
- `cargo test --workspace` : **646 passés / 24 ignorés** ;
  `cargo test -p glm-desktop --features benchmark benchmark::tests` :
  **8 passés**.
- `pnpm lint`, `pnpm typecheck` et `pnpm test` : **344 tests Vitest /
  76 fichiers**.
- **40 tests E2E / 11 fichiers**, axe-core **0 violation**.
- Garde-fou `qwen3.5-0.8b-bf16` : échec en **0,0 s** avec le message
  « trop petit pour planifier une mission fiable »
  (`benchmarks/results/qwen3.5-0.8b-guard.json`).
- Suite locale `qwen3.5:4b` : **5/5** en 2 443,7 s ; `bug-fix` répété 2/2.
- Audits : `cargo audit` sans vulnérabilité (2 avertissements `unmaintained`
  autorisés : chrono 0.4.46 et ttf-parser 0.25.1) ; `cargo deny check` OK ;
  `pnpm audit --prod --audit-level=high` sans vulnérabilité.

### Limites
- Le `0,8B` reste un modèle de chat, pas un planificateur ; le `2,5B` n'est
  plus préféré. Le `4B` prend 6 à 10 minutes par tâche sur 6 Go de VRAM.
- Le repli VRAM choisit le plus grand modèle **installé** ; si seulement un
  petit modèle est présent, le doctor signale le palier supérieur mais ne le
  télécharge pas.
- Les tâches et cibles du benchmark restent séquentielles.

### Assets
- `glm-desktop-2.21.0-1-x86_64.pkg.tar.zst` (20 549 755 octets, SHA256
  `57527f4a5fa9a52746240380ee9cdd593cee82253919f93481e4ccf1fad45d00`) ;
- `GLM-Desktop_2.21.0_amd64.AppImage` (122 931 704 octets, SHA256
  `23a74638cda36997a5ee2d128bfe12f59af872328d23d367078b484deaa08fbe`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.21.0-1`,
  `glm --version` = `glm 2.21.0`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié.
- Schéma SQLite inchangé à **v35** ; tables `youtube_*`/`studio_*` absentes,
  enregistrements MCP `glm-youtube`/`glm-studio`/`artcraft` absents,
  répertoire de données ArtCraft absent, **37 skills**.
- `glm doctor` OK (exit 0) : `BigLinux · Wayland (KDE Plasma)`, Ollama
  **2 modèles de chat** (`qwen3.5:4b` conseillé pour 6 Go de VRAM,
  `qwen3.5-0.8b-bf16`), embeddings `ollama · nomic-embed-text`, mémoire
  11/11 ; seul avertissement `zram 0.0 Go` (système, non bloquant).
- Modèles locaux : `qwen3.5:4b`, `qwen3.5-0.8b-bf16`, `nomic-embed-text` et
  `mmproj-bf16` ; `minicpm5-2b` absent.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.21.0`
  (commit `60ab849`, tag signé GPG `v2.21.0`, 7 assets). AppImage produite et
  signée, non lancée pour éviter l'intégration AppImageLauncher ; le paquet
  Arch est le canal installé et vérifié.

## [2.20.0] — 2026-12-21

### Ajouté
- **Mode d'interface Essentiel/Avancé** : Réglages → Apparence → Interface.
  Essentiel masque les cinq vues étendues (Botothèque, Conversation,
  Connexions, Automatisations, Galerie) et les groupes correspondants de la
  palette ; Avancé les affiche avec le badge « Étendu ». Le choix est persisté
  localement.
- **Modèle local plus utilisable** : `minicpm5-2b-q4_k_m:latest` (2,5B, outils)
  est le modèle conseillé ; `glm doctor` compte les modèles de chat, recommande
  ce modèle et sépare les embeddings. Le sélecteur masque les projections et
  embeddings, signale les modèles locaux au-delà de 3 Go et l'onboarding
  avertit ; le repli de chat ne choisit plus un modèle non-chat
  (`mmproj`/embedding/audio).
- **Benchmark multi-runs et dépôts réels** : `--repeat N` agrège plusieurs
  runs par cible (succès par run, durée moyenne, coût/approbations totaux) et
  `--repo <chemin> --goal … --verify … --protect …` exécute un clone temporaire
  d'un dépôt Git réel. Ces modes se combinent avec `--target`.

### Modifié
- `glm doctor` distingue les modèles de chat des embeddings/projections et
  affiche le modèle local conseillé.
- Le sélecteur de modèles et le repli de chat préfèrent les modèles de chat
  connus (`minicpm5-2b`, `qwen3.5:4b`, etc.) ; les embeddings et projections
  ne polluent plus la sélection.
- `docs/BENCHMARK.md`, `benchmarks/results/README.md`, `docs/MODULES.md`,
  `README.md` et les décisions D063/D064 documentent le mode, le modèle local,
  les runs répétés et le mode dépôt réel.

### Vérifié
- `cargo fmt --all -- --check` et `cargo clippy` (workspace et feature
  `benchmark`) OK.
- `cargo test --workspace` : **644 passés / 24 ignorés** ;
  `cargo test -p glm-desktop --features benchmark benchmark::tests` :
  **8 passés**.
- `pnpm lint`, `pnpm typecheck` et `pnpm test` : **341 tests Vitest /
  76 fichiers**.
- **40 tests E2E / 11 fichiers**, axe-core **0 violation**, y compris le mode
  Essentiel et le badge « Étendu ».
- Modèle local `minicpm5-2b-q4_k_m:latest` sur `bug-fix` : à 300 s, 1 run OK
  en 240,1 s et 1 timeout en 423,2 s ; avec `--repeat 2 --timeout 900`,
  2/2 (820,1 s puis 335,4 s, moyenne 577,7 s). Les modèles
  `qwen3.5-9b-ud-iq3_xxs` et `qwen3.5:4b` ont dépassé 300 s (433,4 s et
  381,1 s) et ne sont pas retenus.
- Mode `--repo` validé de bout en bout sur un dépôt temporaire (clone,
  vérification initiale en échec, `--protect check.py`, objectif de création
  de `result.txt`) : DeepSeek `deepseek-flash` 1/1 en 28,4 s (0,0147 $).
- Audits : `cargo audit` sans vulnérabilité (2 avertissements `unmaintained`
  autorisés : chrono 0.4.46 et ttf-parser 0.25.1) ; `cargo deny check` OK ;
  `pnpm audit --prod --audit-level=high` sans vulnérabilité.

### Limites
- Le modèle local 2,5B reste lent et variable (335–820 s sur `bug-fix`) ; le
  timeout de 300 s est trop court pour lui. Pour la latence, un provider cloud
  reste préférable. Les 4B/9B testés dépassent 300 s.
- Le mode d'interface est une préférence locale de l'application, pas un rôle
  ou une permission.
- `--repo` clone le HEAD du dépôt : les modifications non commitées ne sont
  pas copiées, la vérification initiale doit échouer, et `--protect` doit être
  fourni pour protéger des tests. Les runs d'une cible et les cibles restent
  séquentiels.

### Assets
- `glm-desktop-2.20.0-1-x86_64.pkg.tar.zst` (20 543 332 octets, SHA256
  `a5f230a95db1bde4f4ce7b3745d960e1b61acbdcc125cc8b16f695262d364e58`) ;
- `GLM-Desktop_2.20.0_amd64.AppImage` (122 927 608 octets, SHA256
  `877329ece4198060d48891686bb3459ead77046dedae9cfd2770a98db6e61de0`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.20.0-1`,
  `glm --version` = `glm 2.20.0`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié.
- Schéma SQLite inchangé à **v35** ; tables `youtube_*`/`studio_*` absentes,
  enregistrements MCP `glm-youtube`/`glm-studio`/`artcraft` absents, répertoire
  de données ArtCraft absent, **37 skills**.
- `glm doctor` OK (exit 0) : `BigLinux · Wayland (KDE Plasma)`, Ollama
  **1 modèle de chat** (`minicpm5-2b-q4_k_m:latest`, conseillé), embeddings
  `ollama · nomic-embed-text`, sans sections YouTube ni Studio ; seul
  avertissement `zram 0.0 Go` (système, non bloquant).
- Modèles locaux : `minicpm5-2b-q4_k_m:latest` et
  `nomic-embed-text:latest` conservés ; `qwen3.5-9b-ud-iq3_xxs`,
  `qwen3.5:4b`, `nanbeige4.3-3b-q4_k_m` et `mmproj-bf16` supprimés.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.20.0`
  (commit `013820c`, tag signé GPG `v2.20.0`, 7 assets). AppImage produite et
  signée, non lancée pour éviter l'intégration AppImageLauncher ; le paquet
  Arch est le canal installé et vérifié.

## [2.19.0] — 2026-12-21

### Ajouté
- **Benchmark agentique multi-modèles** : `--target <provider> <modèle>`
  répétable, exécution séquentielle isolée par cible (une copie de base et un
  `XDG_DATA_HOME` par cible), rapport matriciel JSON (`comparison` + `reports`)
  et synthèse texte par cible et par tâche. Le mode `--dry-run` accepte aussi
  la matrice.
- **Onboarding de la première mission** : guide affiché dans la vue Missions
  vide (dossier de travail, modèle, vérification), trois exemples pré-remplis
  (corriger un bug, ajouter des tests, auditer le dépôt), brouillon poussé
  dans le composeur et masquage persistant.
- **Périmètre produit explicite** : `docs/MODULES.md` classe les modules en
  cœur validé, étendu, à revérifier et retiré ; section dédiée dans le README,
  lien sur la page publique et décision D062.
- **File de brouillon du composeur** : `pendingComposerDraft` dans le store,
  consommée au montage du composeur, pour qu'un brouillon préparé depuis une
  autre vue (Missions, etc.) ne soit pas perdu.

### Modifié
- La vue Missions remplace son message vide par le guide de première mission ;
  le message minimal réapparaît après masquage ou en cas d'erreur.
- `docs/BENCHMARK.md`, `benchmarks/results/README.md`, `docs/ARCHITECTURE.md`
  et `docs/index.html` documentent la matrice et le périmètre.
- Les tests de la bibliothèque benchmark passent de 3 à 5 ; la suite Vitest
  passe à 335 tests / 75 fichiers.

### Vérifié
- `cargo fmt --all -- --check` et
  `cargo clippy --workspace --all-targets -- -D warnings` OK ;
  `cargo clippy -p glm-desktop --features benchmark --all-targets -- -D warnings`
  OK.
- `cargo test --workspace` : **643 passés / 24 ignorés** ;
  `cargo test -p glm-desktop --features benchmark benchmark::tests` :
  **5 passés**.
- `pnpm lint`, `pnpm typecheck` et `pnpm test` : **335 tests Vitest /
  75 fichiers**.
- **39 tests E2E / 11 fichiers**, axe-core **0 violation** (vue Missions avec
  le guide incluse).
- Matrice réelle `bug-fix` sur deux cibles : DeepSeek `deepseek-flash` 1/1
  en 19,0 s (0,0136 $) ; Ollama local `qwen3.5-9b-ud-iq3_xxs:latest` 0/1
  avec délai dépassé après 300 s (433,4 s au total). Le timeout est mesuré,
  pas un crash.
- Audits : `cargo audit` sans vulnérabilité (2 avertissements `unmaintained`
  autorisés : chrono 0.4.46 et ttf-parser 0.25.1) ; `cargo deny check` OK ;
  `pnpm audit --prod --audit-level=high` sans vulnérabilité.

### Assets
- `glm-desktop-2.19.0-1-x86_64.pkg.tar.zst` (20 546 245 octets, SHA256
  `8a27aa4abd3e26f4781dd2eeb57da83fa509876d1687edf762aed63ec034e19e`) ;
- `GLM-Desktop_2.19.0_amd64.AppImage` (122 931 704 octets, SHA256
  `08a111a26c4ad15ef0cff800184d28adc61c274bd0b574ddb3b7fcdba48ac33e`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.19.0-1`,
  `glm --version` = `glm 2.19.0`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié.
- Schéma SQLite inchangé à **v35** ; tables `youtube_*`/`studio_*` absentes,
  serveurs MCP `glm-youtube`/`glm-studio`/`artcraft` absents.
- `glm doctor` OK (exit 0) : `BigLinux · Wayland (KDE Plasma)`,
  `Outils … ✓ clavier/souris KDE ✓ daemon input`, sans sections YouTube ni
  Studio ; seul avertissement `zram 0.0 Go` (système, non bloquant).
- `ffmpeg` et `librsvg` restent hors dépendances explicites du paquet.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.19.0`
  (commit `17393cd`, tag signé GPG `v2.19.0`, 7 assets). AppImage produite et
  signée, non lancée pour éviter l'intégration AppImageLauncher ; le paquet
  Arch est le canal installé et vérifié.

### Limites
- La matrice multi-modèles exécute les cibles séquentiellement ; elle ne
  parallélise pas les modèles.
- Un provider ou modèle introuvable interrompt la matrice avec une erreur
  explicite ; les échecs de tâches (outils, timeout, vérification) sont
  mesurés et n'empêchent pas les autres cibles.
- Le classement des modules est une règle de produit documentée ; l'UI expose
  déjà le statut des adaptateurs via la sonde, mais les autres modules n'ont
  pas de badge par vue.
- La première matrice réelle montre qu'un modèle local 9B peut dépasser
  300 s sur `bug-fix` ; il faudra augmenter le timeout ou utiliser un modèle
  local plus petit avant de conclure sur ce modèle.

## [2.18.1] — 2026-12-21

### Retiré
- **YouTube et Studio vidéo** (introduits en 2.14.0) : crates `glm-youtube` et
  `glm-studio`, commandes `glm youtube`, `glm mcp serve-youtube` et
  `glm mcp serve-studio`, serveurs MCP par défaut `glm-youtube`/`glm-studio`,
  compétences `youtube-manager` et `video-producer`, tables SQLite
  `youtube_accounts`, `youtube_quota_usage`, `studio_jobs` et `studio_assets`,
  réglages `youtube.*`, jetons OAuth résiduels du Secret Service,
  dépendances système `ffmpeg`/`librsvg` et `docs/STORYBOARD.md`.
- **Suite ArtCraft** (réintroduite en 2.16.8, déjà retirée en 2.11.2) :
  bridge `artcraft_bridge`, compétence `artcraft-suite`, outils
  `mcp__artcraft__*`, serveur MCP `artcraft`, consignes de prompt, réglages
  `artcraft.*`, registre `~/.local/share/glm-desktop/artcraft` et copies non
  modifiées de la compétence.
- Le **Studio Git/fichiers** (M12) et les plugins déclaratifs sont conservés :
  le Studio Git n'a aucun lien avec l'API YouTube. Les presets d'images de la
  galerie, y compris les formats YouTube, sont également conservés car ils ne
  dépendent pas de l'intégration YouTube.

### Modifié
- **Migration SQLite v35** (sauvegarde pré-migration automatique) : suppression
  des tables, serveurs MCP et réglages YouTube/Studio/ArtCraft.
- `glm doctor` ne présente plus les sections YouTube et Studio.
- Bibliothèque builtin : **36 compétences** réelles (le README en annonçait 38)
  et **9 serveurs MCP** par défaut (au lieu de 11).
- **Fallback de sélection de modèle** : le repli Ollama ignore désormais les
  modèles non conversationnels (`mmproj`, embeddings, etc.) et privilégie
  ceux qui supportent les outils.
- Le démarrage supprime les copies non modifiées des compétences retirées ;
  une version personnalisée est conservée.

### Vérifié
- `cargo fmt --all -- --check` et
  `cargo clippy --workspace --all-targets -- -D warnings` OK.
- `cargo test --workspace` : **643 passés / 24 ignorés**.
- `pnpm lint`, `pnpm typecheck` et `pnpm test` : **327 tests Vitest /
  73 fichiers**.
- **39 tests E2E / 11 fichiers**, axe-core **0 violation** (Studio Git
  conservé).
- Audits : `cargo audit` sans vulnérabilité (2 avertissements `unmaintained`
  autorisés : chrono 0.4.46 et ttf-parser 0.25.1) ; `cargo deny check` OK ;
  `pnpm audit --prod --audit-level=high` sans vulnérabilité.

### Assets
- `glm-desktop-2.18.1-1-x86_64.pkg.tar.zst` (20 539 695 octets, SHA256
  `ce39fcef94c4a2772344e616d8d78fc7bb24b16d2f58b80b79956a2edfb8b9e9`) ;
- `GLM-Desktop_2.18.1_amd64.AppImage` (122 923 512 octets, SHA256
  `c89781d1169a37880adf861fbead7924b0b0864861cbadee645fe30bbc89dd1f`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.18.1-1`,
  `glm --version` = `glm 2.18.1`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié.
- Base migrée de v34 à v35 avec sauvegarde pré-migration automatique
  `glm-pre-migration-v34-1797812417019.db` ; tables `youtube_*`/`studio_*`
  absentes, serveurs MCP `glm-youtube`/`glm-studio`/`artcraft` et réglages
  associés supprimés.
- `glm doctor` OK (exit 0) : `BigLinux · Wayland (KDE Plasma)`,
  `Outils … ✓ clavier/souris KDE ✓ daemon input`, sans sections YouTube ni
  Studio ; seul avertissement `zram 0.0 Go` (système, non bloquant).
- Nettoyage des données locales : registre `artcraft` supprimé, copies non
  modifiées des compétences `artcraft-suite`, `youtube-manager` et
  `video-producer` supprimées (36 builtin + 1 personnalisée restantes), jetons
  OAuth YouTube absents. Le Studio Git/fichiers et les presets d'images de la
  galerie restent disponibles.
- `ffmpeg` et `librsvg` ne figurent plus dans les dépendances explicites du
  paquet.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.18.1`
  (commit `2f25df2`, tag signé GPG `v2.18.1`, 7 assets). AppImage produite et
  signée, non lancée lors de cette release pour éviter l'intégration
  AppImageLauncher ; le paquet Arch est le canal installé et vérifié.

### Limites
- Le retrait ne supprime pas les binaires de la suite ArtCraft installés sur
  le système ni les éventuels fichiers `ArtCraftAgents/` du dossier de travail ;
  ils restent sous la responsabilité de l'utilisateur.
- Les presets d'images de la galerie, y compris les formats YouTube, restent
  disponibles : ils ne dépendent pas de l'API YouTube.

## [2.18.0] — 2026-12-20

### Ajouté
- **Scheduler de missions internes persistant** : `run_mission` planifie la
  mission avec le DAG de la flotte, crée un worktree d'intégration, persiste
  l'état JSON dans la table `missions` (schéma SQLite v34) et exécute les
  tâches dans l'ordre topologique. Chaque tâche dispose de son propre worktree
  créé depuis le HEAD de la branche d'intégration ; son diff complet est
  appliqué puis commité sur la branche de mission, ce qui intègre
  automatiquement les dépendances pour les tâches suivantes.
- **Reprise après redémarrage** : les missions actives sont rechargées au
  démarrage, les sous-agents interrompus sont repris dans leur worktree avec
  leur journal, et les marqueurs de commit rendent l'intégration idempotente
  après un crash. Le scheduler tolère jusqu'à deux reprises par tâche. La cible
  provider/modèle du lancement est persistée pour que sous-agents et
  vérificateur reprennent avec le même modèle.
- **Vérification déterministe** : `run_mission` accepte `verify_command` (ou
  reprend le réglage `fleet.testCommand`) et exécute la commande dans le
  worktree d'intégration. Un échec force le verdict FAIL sans appel LLM ;
  sinon les rapports, le diff intégré et la sortie des tests alimentent le
  vérificateur fail-closed.
- **Suivi des missions** : `mission_status`, `wait_mission` et `list_missions`
  exposent progression, worktree/branche, vérification et rapport final. La
  fin d'une mission émet `mission://update` et utilise la notification opt-in
  existante. La branche d'intégration n'est jamais fusionnée automatiquement.
- **Vue Missions** : nouvel onglet Travail listant les missions avec statut,
  progression, durée, coût, jetons, tâches, worktree/branche, vérification
  déterministe, relecture LLM, replans et rapport final. La vue se met à jour
  sur `mission://update`.
- **Replanification automatique** : un échec de tâche ou de vérification
  déterministe déclenche au plus un replan, avec refus des échecs dus à un
  refus d'approbation. Les tâches échouées/en attente sont remplacées, le
  contexte d'échec est enveloppé comme contenu non fiable, et les tâches et
  missions portent désormais timestamps, `subagent_ids`, coût et compteur de
  replans.
- **Coûts et observabilité** : registre `orchestration_calls` (schéma v34)
  alimenté par un provider métré pour le planificateur, le vérificateur, le
  replan, la revue de merge, les résumés de chat, l'extraction de mémoire, la
  reformulation d'image, les automatisations, le serveur local et la vision
  des captures. Le coût et les jetons par mission sont affichés dans la vue,
  le rapport et le tableau de bord des coûts (catégorie Orchestration).
- **Preuve déterministe obligatoire** : une mission qui modifie des fichiers
  sans `verify_command` ni `fleet.testCommand` échoue avant exécution. Le
  rapport de test expose le code de sortie, repris dans les preuves, le
  rapport de mission et la fusion. Le vérificateur traite cette preuve comme
  autorité pour les critères couverts et ne bloque pas pour des logs ou diffs
  supplémentaires non demandés.
- **Routage d'outils sécurisé** : le socle (fichiers, shell, web, RAG, mémoire,
  sous-agents, missions, worktrees, ArtCraft) reste toujours exposé ; les
  autres outils (navigateur/Playwright, Computer Use, images, OCR, MCP,
  connecteurs, compétences) sont chargés à la demande via `search_tools`.
  Réglage `agent.toolRouting` (actif par défaut), kill switch
  `GLM_DISABLE_TOOL_ROUTER`, exclusion de la découverte dans les sous-agents.
- **Computer Use KDE** : clavier/pointeur via `ydotool` et `ydotoold` sous KDE
  Plasma, `press_key` pour les combinaisons (`ctrl+l`, `ctrl+shift+t`, `f5`…),
  erreurs explicites si `ydotoold` ou `/dev/uinput` manquent, avertissement
  `glm doctor`, `optdepends` et documentation BigLinux.
- **Benchmark agentique** : binaire
  `glm-agent-benchmark --features benchmark`, cinq tâches fixtures (bug,
  document, audit, recherche web, mission longue), copie isolée de la base,
  comptage des approbations nécessaires, détection des tests/checkers
  modifiés et rapport JSON (succès, durée, coût, jetons, replans). Voir
  [BENCHMARK.md](BENCHMARK.md).
- La table `missions` est incluse dans les sauvegardes et les fusions de
  restauration.

### Modifié
- Le prompt agentique privilégie `run_mission` pour les missions complexes et
  réserve `plan_mission` + `spawn_subagent` + `verify_mission` au contrôle
  manuel étape par étape.
- Les outils de mission sont masqués aux sous-agents et en effort faible ;
  `mission_status`, `wait_mission` et `list_missions` sont reconnus en lecture
  seule.
- Le prompt agentique oriente les capacités hors socle vers `search_tools` et
  interdit de conclure qu'un outil manque sans avoir cherché.
- Le README annonce 52 outils d'agent.
- Les diffs des sous-agents excluent les caches et dépendances reconstruisibles
  (`__pycache__`, `node_modules`, `target`, `dist`…), pour éviter les échecs
  d'application de patches binaires et garder des diffs exploitables.
- Le tableau de bord des coûts distingue les dépenses de chat, flotte,
  sous-agents et orchestration.
- **Version 2.18.0** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD`, `packaging/` et la documentation.
  Schéma SQLite v34, aucune nouvelle dépendance Rust ou npm.
- Stabilisation du test E2E de la palette : le focus de l'entrée est attendu
  avant le scénario `Échap`.

### Benchmark
- Passe complète sur `deepseek-chat` : avant corrections 3/5 (284,9 s,
  0,2838 $, 56 approbations, 3 replans), après corrections 5/5 (182,5 s,
  0,1624 $, 37 approbations, 0 replan). Détails, tâches et JSON dans
  [BENCHMARK.md](BENCHMARK.md) et `benchmarks/results/`.

### Vérifié
- Validation finale (composants de `pnpm check` + feature benchmark) : lint,
  typecheck, **700 tests Rust passés / 24 ignorés**, **327 tests Vitest /
  73 fichiers**, **39 tests E2E / 11 fichiers**, axe 0 violation,
  `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`
  et `cargo clippy -p glm-desktop --features benchmark --all-targets -- -D
  warnings` OK, **3 tests `benchmark::tests`** avec la feature `benchmark`.
- Audits : `cargo audit` sans vulnérabilité (2 avertissements `unmaintained`
  autorisés : chrono 0.4.46 et ttf-parser 0.25.1) ; `cargo deny check` OK ;
  `pnpm audit --prod --audit-level=high` sans vulnérabilité.

### Assets
- `glm-desktop-2.18.0-1-x86_64.pkg.tar.zst` (20 990 344 octets, SHA256
  `afed2d274a87c18f2662f27d5bbc48b3ffd70c992517b491945dec0a9139788f`) ;
- `GLM-Desktop_2.18.0_amd64.AppImage` (122 960 376 octets, SHA256
  `a66e75e2635e863d7bd91bdc42950f3f4de9f1d945e93c382ee000183e0dc70a`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.18.0-1`,
  `glm --version` = `glm 2.18.0`, `pacman -Qkk` = 23 fichiers /
  0 fichier modifié.
- Base migrée de v32 à v34 (`missions`, `orchestration_calls`) avec sauvegarde
  pré-migration automatique (`glm-pre-migration-v32-1797806347598.db`).
- `glm doctor` OK (exit 0) : `BigLinux · Wayland (KDE Plasma)`,
  `Outils … ✓ clavier/souris KDE ✓ daemon input` ; seul avertissement
  `zram 0.0 Go` (système, non bloquant).
- Prérequis KDE : `ydotool 1.0.4-3` installé, `ydotool.service` utilisateur
  actif et activé, socket `/run/user/1000/.ydotool_socket`, `ydotoold` avec
  `/dev/uinput` ouvert (ACL `uaccess`, sans ajout au groupe `input`).
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.18.0`
  (commit `e48e81e`, tag signé GPG `v2.18.0`, 7 assets).

### Limites
- Les tâches d'une même mission s'exécutent séquentiellement ; le parallélisme
  intra-mission des tâches indépendantes n'est pas encore activé.
- La découverte d'outils du routeur est lexicale (nom, description, synonyms) ;
  une sélection sémantique par embeddings n'est pas encore branchée.
- Le benchmark repose sur des fixtures courtes et synthétiques ; la tâche
  `research` dépend du réseau et des fournisseurs de recherche web.
- Computer Use sous KDE exige une configuration système explicite (`ydotool`,
  `ydotoold`, `/dev/uinput`) ; l'application la détecte et l'explique, mais ne
  modifie pas les groupes utilisateurs à la place de l'utilisateur.

## [2.17.0] — 2026-12-20

### Ajouté
- **Planification et vérification explicite des missions dans le chat** :
  `plan_mission` rend le planificateur DAG de la flotte disponible dans la
  conversation (rôles de sous-agents, dépendances, périmètre, critères
  d'acceptation) ; `spawn_subagent` accepte désormais `template` pour choisir un
  rôle prédéfini ou personnalisé ; `verify_mission` rassemble les rapports,
  diffs et notes, puis produit un verdict PASS/FAIL fail-closed. Le prompt
  agentique impose le cycle planifier → exécuter → vérifier pour les missions
  complexes. Les outils de mission sont masqués aux sous-agents et en effort
  faible.

### Modifié
- **Lectures sûres exécutées en parallèle dans le chat principal** : lorsqu'un
  tour ne contient que des lectures sans état, sans approbation ni liste noire
  (`read_file`, listages, recherche, RAG, `web_search`, statut de tâche ou de
  sous-agent), elles partent via `JoinSet` au lieu d'être exécutées l'une après
  l'autre. Les résultats sont réassemblés dans l'ordre des appels ; tout lot
  mixte, stateful ou soumis à approbation reste séquentiel. Le budget
  d'itérations, les checkpoints et les règles d'approbation ne changent pas.
- **Décision d'approbation partagée** entre le chat et les sous-agents
  (`tools::approval_required`), sans modifier la politique
  SAFE/WRITE/DESTRUCTIVE existante.
- **Budget d'historique adaptatif** : l'UI transmet la fenêtre du modèle ciblé
  (bot compris) et `PromptBudget::for_context_window` réserve 24 000 tokens au
  prompt système, aux outils et à la génération, puis alloue le reste plafonné
  à 32 000 tokens (128 messages), avec repli historique sur 6 000 tokens/40
  messages si la fenêtre est inconnue. Pour Ollama, la fenêtre native est
  plafonnée par le `num_ctx` configuré afin de ne pas annoncer plus que ce que
  le client envoie réellement ; les autres providers locaux sont plafonnés à
  32 768 tokens.
- **Version 2.17.0** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.
- Documentation d'architecture et décisions D052/D053/D054 mises à jour.

### Vérifié
- `pnpm check` vert : lint, typecheck, **325 tests Vitest / 72 fichiers**,
  **38 tests E2E / 11 fichiers**, `cargo fmt --all -- --check`, clippy workspace
  `-D warnings`, **676 tests Rust passés / 24 ignorés**, axe 0 violation.
- Audits : `cargo audit` sans vulnérabilité (2 avertissements `unmaintained` :
  chrono 0.4.46 et ttf-parser 0.25.1) ; `cargo deny check` OK ;
  `pnpm audit --prod --audit-level=high` sans vulnérabilité.

### Assets
- `glm-desktop-2.17.0-1-x86_64.pkg.tar.zst` (20 822 176 octets, SHA256
  `83576b0dd2fd129250e739432b5fa3628257667ce1b96c29e398962c75abf8b1`) ;
- `GLM-Desktop_2.17.0_amd64.AppImage` (122 776 056 octets, SHA256
  `47f01071fb2d69c9c2a1e205515e1cf5cd30760938e37123f42d7009a4119231`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.17.0-1`,
  `glm --version` = `glm 2.17.0`, `glm doctor` OK
  (`BigLinux · Wayland (KDE Plasma)`), `pacman -Qkk` = 23 fichiers /
  0 fichier modifié.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.17.0`
  (commit `ae12a94`, tag signé GPG `v2.17.0`, 7 assets).

### Limites
- Le parallélisme est couvert par tests unitaires (exécution `JoinSet` et ordre
  des résultats), pas encore par un test E2E avec un provider réel.
- Le budget adaptatif est couvert par les tests `glm-core`, commandes et
  frontend, mais pas encore mesuré sur des modèles réels de 8k/32k/128k.
- Le plan est exécuté par le modèle avec les outils de sous-agents existants :
  il n'y a pas encore de scheduler de mission autonome côté backend. Les appels
  du planificateur et du vérificateur contrôlent le plafond avant l'appel, mais
  leurs tokens ne sont pas encore ajoutés au coût par message.
- Aucun changement de schéma SQLite, aucune nouvelle dépendance, aucune
  modification visuelle de l'interface (seul le payload Tauri change).

## [2.16.19] — 2026-12-20

### Corrigé
- **Revert complet du routage intelligent des outils introduit en 2.16.18**
  (`828f998`, `tool_router.rs` supprimé, `chat.rs` et `lib.rs` restaurés à
  l'identique de 2.16.17). Ce filtrage masquait les outils de délégation
  (`spawn_subagent`, `delegate_to_bot`, `wait_subagent`), la mémoire
  (`save_memory`, outils MCP `memory`), les sous-agents, les serveurs MCP et
  les compétences dès que la requête ne contenait pas les bons mots-clés,
  ce qui cassait ces fonctionnalités.
- Tous les outils du registre sont de nouveau envoyés au modèle à chaque
  tour, comme avant 2.16.18 : délégation, mémoire, agents et sous-agents,
  MCP, connecteurs, compétences, ArtCraft, Computer Use. Rien d'autre n'a été
  retiré ou modifié.
- **Version 2.16.19** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.

### Vérifié
- Rust : `cargo fmt --check`, `cargo clippy -p glm-desktop --lib -D warnings`,
  tests `tools` / `commands` (dont délégation, mémoire, compétences, outils
  MCP et ArtCraft) et non-régression.
- Application installée sur BigLinux/KDE Plasma : lancement et `glm doctor` OK.

### Assets
- `glm-desktop-2.16.19-1-x86_64.pkg.tar.zst` (20 784 283 octets, SHA256
  `f17f015e37225e7e5d9102e5a78b4423577be750732382c49043d5beba4b3c38`) ;
- `GLM-Desktop_2.16.19_amd64.AppImage` (122 726 904 octets, SHA256
  `50fcfef1aaa0276e3632cb40f0b6225d41f72971d6be2392ed71cf62ccfc7e34`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.19-1`,
  `glm --version` = `glm 2.16.19`, `glm doctor` OK (`BigLinux · Wayland
  (KDE Plasma)`), `pacman -Qkk` = 23 fichiers / 0 fichier modifié, démarrage
  installé `GLM_STARTUP_MS=1239`.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.19`
  (commit `d4249c1`, tag signé GPG `v2.16.19`, 7 assets).

## [2.16.18] — 2026-12-20

### Ajouté / Modifié
- **Routage intelligent des outils** (`apps/desktop/src-tauri/src/tool_router.rs`) :
  le registre complet (outils intégrés, compétences, MCP, connecteurs) reste
  chargé pour l'exécution et les approbations, mais seuls les outils
  pertinents pour la demande courante et le contexte immédiat sont exposés au
  modèle — fini l'envoi des ~180 définitions MCP/integrations à chaque tour.
  - socle `CORE_TOOLS` (13 outils : fichiers, shell, web, RAG, mémoire,
    délégation) toujours disponible ;
  - groupes intégrés activés par déclencheurs bilingues (fichiers, tâches
    d'arrière-plan, sous-agents/worktrees, navigateur Playwright, images,
    OCR, Computer Use, prompts/ressources MCP) ;
  - serveurs MCP activés uniquement si pertinents (docs Context7, Git, Time,
    Memory, Fetch, YouTube, Studio, ArtCraft, plugin…) ; les doublons
    `mcp__glm-builtin__web_search/web_fetch`, `mcp__playwright__*` et
    `mcp__filesystem__*` restent masqués par défaut (les outils intégrés les
    couvrent) ;
  - connecteurs sélectionnés par service (Gmail, Slack, GitHub, Notion…), et
    au maximum 3 outils `skill__*` dont la description correspond à la
    demande (les corps des compétences pertinentes sont déjà injectés dans
    le prompt système) ;
  - journal diagnostic `GLM_TOOLS_SELECTED n sur N (...)`.
  - Exemple : une recherche simple n'expose plus qu'une quinzaine d'outils au
    lieu de tout le catalogue, ce qui divise fortement les tokens de prompt
    et évite les dépassements `num_ctx` avec Qwen3.5 local.
- Tests `tool_router` ajoutés (sélection simple, MCP ciblés, compétences
  plafonnées, réduction réelle du catalogue) ; clippy `-D warnings` OK.
- **Version 2.16.18** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.

### Vérifié
- Rust : `cargo fmt --check`, `cargo clippy -p glm-desktop --lib -D warnings`,
  tests `tool_router::tests` (4).
- Application installée sur BigLinux/KDE Plasma : lancement et `glm doctor` OK.

### Assets
- `glm-desktop-2.16.18-1-x86_64.pkg.tar.zst` (20 805 044 octets, SHA256
  `46b34cda0dae3874b60f8f68cc58eedf3f782243fe0c05e92f06f70c8a735dbf`) ;
- `GLM-Desktop_2.16.18_amd64.AppImage` (122 755 576 octets, SHA256
  `6e4d9574e423c75371c11da13c24f1439311f80c81135d4d63473aaf07163731`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.18-1`,
  `glm --version` = `glm 2.16.18`, `glm doctor` OK (`BigLinux · Wayland
  (KDE Plasma)`), `pacman -Qkk` = 23 fichiers / 0 fichier modifié, démarrage
  installé `GLM_STARTUP_MS=1109`.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.18`
  (commit `406f34a`, tag signé GPG `v2.16.18`, 7 assets).

## [2.16.17] — 2026-12-20

### Corrigé
- **Erreur Ollama 500 « No user query found in messages » avec Qwen3.5 local** :
  quand le prompt dépasse `num_ctx` (par exemple 29 799 tokens dès « salut »
  avec les outils et serveurs MCP connectés), Ollama tronque les messages et
  le template Qwen3.5 perd la requête utilisateur. `is_context_overflow`
  reconnaît désormais cette erreur et l'agrandissement automatique de
  `num_ctx` (32768 → 65536 → … jusqu'à 262144) s'applique, au lieu
  d'afficher un 500 définitif. Tests unitaires ajoutés : détection de
  l'erreur et doublement de `num_ctx` (32768 → 65536) sur réponse 500 simulée.
- **Version 2.16.17** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.

### Vérifié
- Rust : `cargo fmt --check`, tests `glm-llm` (nouveaux tests
  `doubles_num_ctx_when_qwen_template_loses_the_user_query` et
  `detects_context_overflow_errors`) ; frontend : lint, typecheck, 324 tests.
- Application installée sur BigLinux/KDE Plasma : lancement et `glm doctor` OK.

### Assets
- `glm-desktop-2.16.17-1-x86_64.pkg.tar.zst` (20 773 619 octets, SHA256
  `2581445b4be760277ea3855289988f97d12f85ea83dc1f9e6e3b950d9b28b87a`) ;
- `GLM-Desktop_2.16.17_amd64.AppImage` (122 726 904 octets, SHA256
  `324cb5760d8ee18806307c2265724d0926f5446c6e875a4b94096a438fcde953`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.17-1`,
  `glm --version` = `glm 2.16.17`, `glm doctor` OK (`BigLinux · Wayland
  (KDE Plasma)`), `pacman -Qkk` = 23 fichiers / 0 fichier modifié, démarrage
  installé `GLM_STARTUP_MS=1137`.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.17`
  (commit `e6d3132`, tag signé GPG `v2.16.17`, 7 assets).

## [2.16.16] — 2026-12-20

### Corrigé
- **Composer rectangulaire aux angles arrondis** : abandon de la pilule
  `28px` — le composer utilise `border-radius: var(--radius-m)` (10 px),
  gardant le contour lisible `rgba(255, 255, 255, 0.16)`.
- **Bouton d'envoi recentré** : il était 2 px trop bas (écart haut 12 px /
  bas 8 px) et à 8 px du bord droit. Marge `margin: 0 2px 2px 0` → bouton
  centré verticalement (10 px haut/bas) et à 10 px du bord droit ; les
  boutons d'attache sont aussi recentrés (`margin-bottom: 4px`).
- Test `LayoutSpacing` aligné, aucun autre style modifié.
- **Version 2.16.16** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.

### Vérifié
- Frontend : `pnpm lint`, `pnpm typecheck`, **324 tests Vitest / 72 fichiers**.
- Application installée sur BigLinux/KDE Plasma : capture d'écran vérifiée
  (angles 10 px, bouton centré).

### Assets
- `glm-desktop-2.16.16-1-x86_64.pkg.tar.zst` (20 770 035 octets, SHA256
  `12d91cbe0933414b37ccf12efa0a53b13bcf8fa66fab53326483c26acdc8780d`) ;
- `GLM-Desktop_2.16.16_amd64.AppImage` (122 722 808 octets, SHA256
  `35f8f35962baa6e7be358759f0653b1d71759b18aaa498f4556ced53af16d548`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.16-1`,
  `glm --version` = `glm 2.16.16`, `glm doctor` OK (`BigLinux · Wayland
  (KDE Plasma)`), `pacman -Qkk` = 23 fichiers / 0 fichier modifié ; capture
  d'écran du composer confirmant les angles 10 px et le bouton centré.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.16`
  (commit `1e68cf6`, tag signé GPG `v2.16.16`, 7 assets).

## [2.16.15] — 2026-12-20

### Corrigé
- **Contour du composer** : le rayon de 20 px laissait deux petits segments
  droits aux extrémités et le contour sombre s'estompait aux courbes. Le
  composer utilise désormais une pilule complète (`border-radius: 28px`, soit
  la demi-hauteur) et un contour légèrement plus lisible
  (`rgba(255, 255, 255, 0.16)`) ; test `LayoutSpacing` ajouté. Aucun autre
  style modifié.
- **Version 2.16.15** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.

### Vérifié
- Frontend : `pnpm lint`, `pnpm typecheck`, **324 tests Vitest / 72 fichiers**.
- Application installée sur BigLinux/KDE Plasma : lancement et `glm doctor` OK.

### Assets
- `glm-desktop-2.16.15-1-x86_64.pkg.tar.zst` (20 777 309 octets, SHA256
  `8743d2a458d5b0dbf764dfd173d63de71c50ed674750e4d3c84eb8fdb06b3fd7`) ;
- `GLM-Desktop_2.16.15_amd64.AppImage` (122 726 904 octets, SHA256
  `5498df37cdea9069514939259bc7c1cb59bc38917e66d818c556462e0245af89`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.15-1`,
  `glm --version` = `glm 2.16.15`, `glm doctor` OK (`BigLinux · Wayland
  (KDE Plasma)`), `pacman -Qkk` = 23 fichiers / 0 fichier modifié ; capture
  d'écran du composer confirmant la pilule complète et le contour continu.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.15`
  (commit `5dc6ab1`, tag signé GPG `v2.16.15`, 7 assets).

## [2.16.14] — 2026-12-20

### Corrigé
- **Dialogue « Nouveau sous-agent » inutilisable depuis la discussion** : il
  était rendu à l'intérieur de `.subagent-rail`, qui porte
  `pointer-events: none`, donc le fond de modale héritait de
  `pointer-events: none` et tous les clics passaient à travers (champs,
  boutons Annuler/Fermer, X et clic extérieur inactifs, modale impossible à
  fermer). Le dialogue est désormais monté dans `document.body` via
  `createPortal`, `.modal-backdrop` force `pointer-events: auto`, et la touche
  Échap ferme la modale. Tests ajoutés : portail hors du bandeau, fermeture
  par X / Annuler / clic extérieur / Échap, et contrat CSS.
- **Version 2.16.14** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.

### Vérifié
- Frontend : `pnpm lint`, `pnpm typecheck`, **323 tests Vitest / 72 fichiers**
  (dont les nouveaux tests du dialogue sous-agent et du contrat CSS `.modal-backdrop`).
- Application installée sur BigLinux/KDE Plasma : lancement et `glm doctor` OK.

### Assets
- `glm-desktop-2.16.14-1-x86_64.pkg.tar.zst` (20 781 452 octets, SHA256
  `0a6b8c52a52b1b3e31565ad4acb466000b79cba57cae6876478dc42f945f9ebf`) ;
- `GLM-Desktop_2.16.14_amd64.AppImage` (122 726 904 octets, SHA256
  `6beab1eaeae37ad8df066f59f33fa3a6839255a25707efbff7019e7c1188488c`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.14-1`,
  `glm --version` = `glm 2.16.14`, `glm doctor` OK (`BigLinux · Wayland
  (KDE Plasma)`), `pacman -Qkk` = 23 fichiers / 0 fichier modifié, démarrage
  installé `GLM_STARTUP_MS=555`.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.14`
  (commit `d1d01ab`, tag signé GPG `v2.16.14`, 7 assets).

## [2.16.13] — 2026-12-20

### Corrigé
- **Place de la liste des sessions dans la barre latérale (fenêtre non
  plein écran 1280×840)** : la navigation compactée en 2.16.10 occupait
  presque toute la hauteur et la zone des sessions était réduite à ~55 px
  (titre « Aujourd'hui » et session à peine visible). La navigation est
  resserrée (entrées 27 px, en-têtes 9 px, marges réduites), les blocs
  supérieurs/inférieurs sont plus compacts, et `.sidebar-sessions` garantit
  désormais `min-height: 120px` (≈185 px dans la fenêtre 1280×840) tout en
  gardant les 14 entrées de navigation visibles ; la liste des sessions
  défile si elle dépasse. Tests `LayoutSpacing` et `ShellIntegrity` alignés.
- **Version 2.16.13** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.

### Vérifié
- Frontend : `pnpm lint`, `pnpm typecheck`, **321 tests Vitest**.
- Application installée sur BigLinux/KDE Plasma : capture d'écran confirmant
  la session de chat pleinement visible sous « Aujourd'hui » avec toutes les
  sections de navigation.

### Assets
- `glm-desktop-2.16.13-1-x86_64.pkg.tar.zst` (20 787 738 octets, SHA256
  `7ffc575068438588acbd596d835fe7db08c1b06ac30c1d2345f299da9009faca`) ;
- `GLM-Desktop_2.16.13_amd64.AppImage` (122 726 904 octets, SHA256
  `d1a13769413dd0b8956ad817fd5b586b8c43ec223829aef2ab65a506d54c7fa0`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.13-1`,
  `glm --version` = `glm 2.16.13`, `glm doctor` OK (`BigLinux · Wayland
  (KDE Plasma)`), `pacman -Qkk` = 23 fichiers / 0 fichier modifié ; capture
  d'écran de l'application installée (1280×840) confirmant la session de chat
  entièrement visible sous « AUJOURD'HUI » et les 14 entrées de navigation
  affichées.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.13`
  (commit `48f3437`, tag signé GPG `v2.16.13`, 7 assets).

## [2.16.12] — 2026-12-20

### Corrigé
- **Réglages de la galerie, de la vision et d'Ollama refusés** : la liste
  blanche `SETTING_PREFIXES` de `set_setting` n'incluait pas `images.`,
  `vision.` ni `ollama.`, d'où le bandeau rouge « Clé de réglage inconnue :
  images.provider » dans la Galerie et l'échec silencieux de l'enregistrement
  du provider/modèle/cloud de la galerie, des réglages vision et du contexte
  Ollama par provider. Les trois préfixes sont ajoutés (23 préfixes) ainsi
  qu'un test Rust `accepts_settings_keys_used_by_gallery_vision_and_ollama`.
- **Clés API disparues sur BigLinux/KDE** : les clés OpenRouter, DeepSeek,
  Nvidia et Deploy Portal étaient stockées dans KWallet alors que
  gnome-keyring avait pris la main sur `org.freedesktop.secrets`, d'où
  « OpenRouter (clé absente) » et l'erreur de liste des modèles. Les secrets
  ont été migrés dans le Secret Service actif et la clé Minisign de l'updater
  conservée/vérifiée ; `docs/BIGLINUX.md` documente le choix d'un seul
  fournisseur Secret Service.
- **Version 2.16.12** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.

### Vérifié
- Rust : `cargo fmt --check`, test `accepts_settings_keys_used_by_gallery_vision_and_ollama`
  et tests `commands_settings` ; frontend : `pnpm lint`, `pnpm typecheck`,
  **321 tests Vitest**.
- Secret Service : `secret-tool lookup` renvoie les 4 clés provider
  (longueurs 73/35/70/24) et la clé Minisign (348 octets) ; `secret-tool
  search --all service glm-desktop` liste les 5 entrées.
- Application installée sur BigLinux/KDE Plasma : `glm doctor` OK, lancement
  et vérification de la Galerie après installation.

### Assets
- `glm-desktop-2.16.12-1-x86_64.pkg.tar.zst` (20 783 382 octets, SHA256
  `9c6f885469d35eec9137fca836d5c72231473d22db731c352252e99abd7a5826`) ;
- `GLM-Desktop_2.16.12_amd64.AppImage` (122 726 904 octets, SHA256
  `90669c4588b7d06a57d701f4488366416b8b896cb579a8c43d641f7cc55eecd7`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.12-1`,
  `glm --version` = `glm 2.16.12`, `glm doctor` OK (`BigLinux · Wayland
  (KDE Plasma)`), `pacman -Qkk` = 23 fichiers / 0 fichier modifié,
  lancement de l'application installée OK.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.12`
  (commit `99a11a1`, tag signé GPG `v2.16.12`, 7 assets).

## [2.16.11] — 2026-12-20

### Modifié
- **Panneau latéral droit plus large** : `--panel-w` passe de
  `clamp(300px, 30vw, 420px)` à `clamp(340px, 34vw, 560px)` — soit ~435 px
  dans la fenêtre par défaut 1280×840 et jusqu'à 560 px en plein écran, au
  lieu de 384/420 px. Les onglets Artifacts, Flotte, Tâches et Aperçu et leur
  contenu disposent de plus d'espace ; le test `LayoutSpacing` est aligné.
- **Version 2.16.11** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.

### Vérifié
- Frontend : `pnpm lint`, `pnpm typecheck`, tests Vitest (321).
- Application installée sur BigLinux/KDE Plasma : capture d'écran confirmant
  l'élargissement du panneau droit.

### Assets
- `glm-desktop-2.16.11-1-x86_64.pkg.tar.zst` (20 796 772 octets, SHA256
  `f435d94f274e5716590ab3a3622d4bfc10f75f410aa21060b7b3078642b5a368`) ;
- `GLM-Desktop_2.16.11_amd64.AppImage` (122 726 904 octets, SHA256
  `8c57b0077ed7ce730e90a62bb20bb79edd148618ccffc51d22e4f9fb49406a87`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.11-1`,
  `glm --version` = `glm 2.16.11`, `glm doctor` OK (`BigLinux · Wayland
  (KDE Plasma)`), `pacman -Qkk` = 23 fichiers / 0 fichier modifié, démarrage
  installé `GLM_STARTUP_MS=707`.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.11`
  (commit `09dac46`, tag signé GPG `v2.16.11`, 7 assets).

## [2.16.10] — 2026-12-20

### Corrigé
- **Barre latérale : toutes les sections et icônes de navigation sont
  affichées dans la fenêtre par défaut (1280×840)** — la zone
  `.sidebar-nav` était plafonnée à `max-height: 40%` et `.sidebar-sessions`
  imposait `min-height: 96px`, ce qui coupait sous « Flotte » les entrées
  « Automatisations », « Documents », « Images », « Coûts », « Doctor » et
  « Réglages » (et leurs icônes). La navigation prend désormais sa hauteur
  naturelle tant qu'elle tient dans la fenêtre (elle reste défilable sur les
  fenêtres plus petites), avec des espacements d'entrées légèrement
  resserrés ; la session liste se comprime au profit de la navigation.
- Test de non-régression CSS ajouté dans `LayoutSpacing.test.ts`.
- **Version 2.16.10** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.

### Vérifié
- Frontend : `pnpm lint`, `pnpm typecheck`, tests Vitest (dont le nouveau test
  de navigation).
- Rust : `cargo fmt --check` ; binaire construit avec la clé Minisign
  `DAE756E4A10391AB`.
- Application réelle sur BigLinux/KDE Plasma : capture d'écran après
  installation confirmant l'affichage de « Documents », « Galerie », « Coûts »,
  « Doctor », « Réglages » et leurs icônes dans la fenêtre par défaut
  1280×840 — voir section Installation.

### Assets
- `glm-desktop-2.16.10-1-x86_64.pkg.tar.zst` (20 778 895 octets, SHA256
  `f0ae7adb88c48321da9e223c934643df056ace704ffc8eba9a05e87e1e4c6307`) ;
- `GLM-Desktop_2.16.10_amd64.AppImage` (122 731 000 octets, SHA256
  `cf1373b4addc7e534859f7db12c034f5ed9fbab74e7179689add0e5429f1c9ff`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.10-1`,
  `glm --version` = `glm 2.16.10`, `glm doctor` OK (`BigLinux · Wayland
  (KDE Plasma)`), `pacman -Qkk` = 23 fichiers / 0 fichier modifié, démarrage
  installé `GLM_STARTUP_MS=552` ; capture d'écran de l'application installée
  confirmant la barre latérale complète (Botothèque, Mémoire, Conversation,
  MCP, Compétences, Connexions, Studio, Flotte, Automatisations, Documents,
  Galerie, Coûts, Doctor, Réglages) avec leurs icônes.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.10`
  (commit `5dcd25f`, tag signé GPG `v2.16.10`, 7 assets).

## [2.16.9] — 2026-12-20

### Ajouté
- **Adaptation BigLinux / KDE Plasma (KWin)** :
  - détection du bureau et de la distribution dans `glm-core::platform`
    (`XDG_CURRENT_DESKTOP`, `KDE_FULL_SESSION`,
    `HYPRLAND_INSTANCE_SIGNATURE`, `/etc/os-release`) ;
  - affichage : Wayland natif conservé sur Hyprland/Omarchy comme sur KDE
    Plasma/BigLinux, identifiant `glm-desktop` aligné sur le `.desktop`
    (icône et nom corrects dans KWin), `glm doctor` affiche désormais
    `BigLinux · Wayland (KDE Plasma)` ;
  - captures d'écran : l'outil est choisi automatiquement selon le
    compositeur — `spectacle -b -n -f -o` sous KDE Plasma, `grim` sous
    Hyprland/wlroots — pour `screenshot` (Computer Use) et `glm doctor` ;
  - clavier et pointeur Computer Use : message explicite sous KDE Plasma
    (`wtype` et `wlrctl` nécessitent un compositeur wlroots), la capture
    Spectacle restant disponible ;
  - documentation dédiée `docs/BIGLINUX.md` (règles de fenêtre KWin, raccourci
    `Meta+G`, fallback NVIDIA `WEBKIT_DISABLE_DMABUF_RENDERER=1`, Spectacle,
    Ollama en service utilisateur, dictée Whisper/Piper) ; README,
    `COMPUTER_USE`, `OMARCHY`, `ARCHITECTURE`, `DECISIONS` et textes UI fr/en
    mis à jour ; `PKGBUILD` : `spectacle` et `xdg-desktop-portal-kde` ajoutés
    aux `optdepends`, `BIGLINUX.md` installé dans `/usr/share/doc`.
- **Rotation des clés de signature** (les clés privées précédentes étaient
  absentes de l'installation BigLinux) :
  - nouvelle clé OpenPGP `166A0B192E8AD055CAFF87104E658590796DC912`
    (`Action Azero <actionazero@gmail.com>`, expiration 2028-12-19), ajoutée
    en tête de `packaging/glm-desktop-signing.asc` avec les anciennes clés
    conservées pour vérifier les releases passées ; `scripts/sign-release.sh`,
    README et SECURITY mis à jour ;
  - nouvelle clé Minisign `DAE756E4A10391AB` : clé privée stockée dans le
    Secret Service (`service=glm-desktop`, `account=signing/updater-key`),
    clé publique embarquée dans `apps/desktop/src-tauri/src/updater.rs` et
    fixture de test re-signée ; les installations 2.16.8 doivent être mises
    à jour manuellement une fois (leur binaire embarque l'ancienne clé
    `7FB346E3F413B8C1`), puis l'updater intégré fonctionne avec la nouvelle
    clé ;
  - `docs/RELEASE.md` et `docs/DECISIONS.md` mis à jour.
- **Version 2.16.9** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation. Aucun changement de
  schéma SQLite, aucune nouvelle dépendance.

### Vérifié
- Rust : `cargo fmt --check`, tests `glm-core::platform` (4), `glm-cli` doctor
  (3), `glm-desktop` Computer Use (5) et `updater` (4, fixture Minisign
  re-signée avec la nouvelle clé) ; le binaire release embarque la nouvelle
  clé publique Minisign `DAE756E4A10391AB`.
- Frontend : `pnpm lint`, `pnpm typecheck`, **320 tests Vitest / 72 fichiers**.
- BigLinux réel (KDE Plasma 6 Wayland, GTX 1660 Ti) : lancement de
  l'application et `glm doctor` avec `BigLinux · Wayland (KDE Plasma)` ;
  captures `spectacle` fonctionnelles ; `grim` et `wtype` confirmés
  incompatibles avec KWin (« compositor doesn't support... ») et remplacés
  par un message clair.
- Signatures : `SHA256SUMS` et assets vérifiés GPG avec la nouvelle clé
  (`Bonne signature`), paquet signé Minisign pour l'updater.

### Assets
- `glm-desktop-2.16.9-1-x86_64.pkg.tar.zst` (20 792 446 octets, SHA256
  `cf949df018afed0e2f6aed1fd60671132ad6a6165cfc5d3927c0ce47eb4cf0db`) ;
- `GLM-Desktop_2.16.9_amd64.AppImage` (122 731 000 octets, SHA256
  `c5aca28693d82fdf60657dfb3d274359e2b766020c6cd3de1e0069a2caffd87f`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig`.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.9-1`,
  `glm --version` = `glm 2.16.9`, `glm doctor` OK (`BigLinux · Wayland
  (KDE Plasma)`, captures ✓), `pacman -Qkk` = 23 fichiers / 0 fichier
  modifié, démarrage installé `GLM_STARTUP_MS=702` ; le binaire installé
  embarque la nouvelle clé Minisign `DAE756E4A10391AB`.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.9`
  (commit `c91713f`, tag signé GPG `v2.16.9`, 7 assets).

## [2.16.8] — 2026-12-19

### Ajouté / Corrigé
- **Suite ArtCraft connectée automatiquement, sans configuration ni bouton** :
  - au démarrage, détection du gateway unifié `craft-ai-mcp` et des CLI
    `*-cli` installés (19 applications : VectorCraft, WordCraft, PDFCraft,
    PhotoCraft, FilmCraft, SoundCraft, EffectCraft, AniCraft, DesignCraft,
    DeckCraft, GridCraft, FigCraft, CADCraft, LightCraft, MaterialCraft,
    TextureCraft, SolidCraft, NoteCraft, Craft Anything) ;
  - génération automatique du registre `artcraft/mcp/apps.json` dans les
    données GLM avec les arguments MCP propres à chaque app et des racines
    `ArtCraftAgents/read` + `ArtCraftAgents/write` dans le dossier de travail ;
    enregistrement/mise à jour du serveur MCP `artcraft` (`craft-ai-mcp
    --stdio`, `CRAFT_MCP_DIR`) dans `mcp_servers` ; aucune config utilisateur
    ni clé ne sont nécessaires ;
  - méta-outils `mcp__artcraft__craft_list_apps`, `craft_find_tools`,
    `craft_describe_tool`, `craft_call_tool` exposés dès le démarrage
    (connexion MCP à la demande), sans attendre la fin des autres connexions ;
  - les outils MCP annotés `readOnlyHint` (dont `craft_list_apps`,
    `craft_find_tools`, `craft_describe_tool`) ne demandent plus
    d'approbation ; le gateway reste lancé à la demande par app.
- **Compétence intégrée `artcraft-suite`** : catalogue des 19 apps, méthode
  directe en 4 appels (`list_apps` → `find_tools` → `describe_tool` →
  `call_tool`), dossiers de travail et pièges à éviter (pas de shell, pas de
  registre, pas de paramètres inventés). Elle est auto-chargée sur les
  demandes ArtCraft/créatives (logo, SVG, PDF, document, montage, etc.).
- **Moteur de compétences plus précis** : stopwords français/anglais élargis
  (`ton`, `mon`, `pour`, `usage`, etc.) et rejet des keywords génériques ;
  une demande ArtCraft ne déclenche plus « Écriture créative » ou « Rédaction
  professionnelle ».
- **Prompt agentique renforcé (core)** : priorité aux outils intégrés et MCP
  déjà connectés avant le shell/le web, appels indépendants regroupés,
  interdiction de reconfigurer ou reverse-engineer une intégration existante,
  rappel que le sandbox shell a son `HOME` dans le dossier de travail et ne
  voit pas le vrai dossier personnel ; section dédiée « Suite ArtCraft déjà
  connectée » quand le serveur est actif.
- **Descriptions shell clarifiées** : `run_command`/`run_shell` indiquent
  explicitement que `HOME` = dossier de travail dans le sandbox.
- **Version 2.16.8** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation de release. Aucun
  changement de schéma SQLite (v32), aucune nouvelle dépendance.

### Vérifié
- Tests Rust ajoutés : provisioning automatique (registre, args par app,
  racines, ligne `mcp_servers`, idempotence, absence de suite), exposition
  automatique des 4 outils ArtCraft, approbation des seuls outils MCP non
  read-only, prompt agentique ArtCraft, correspondance de la compétence
  `artcraft-suite` sans faux positifs. Total **656 tests Rust passés /
  24 ignorés**.
- **Gateway réel** : les 19 applications ArtCraft répondent via
  `craft-ai-mcp --stdio` avec les arguments générés (19/19, outils listés).
- **Application réelle (binaire candidat extrait du paquet 2.16.8, base
  isolée copiée de la base réelle, sans entrée `artcraft`)** :
  - au démarrage : `mcp_servers.artcraft` créé et actif, registre 19 apps et
    dossiers `ArtCraftAgents/{read,write}` créés, skill `artcraft-suite`
    installée ;
  - prompt « Connecte ArtCraft et dis-moi quelles applications de la suite
    sont disponibles… » : réponse en **~7 s**, **1 seul appel outil**
    (`mcp__artcraft__craft_list_apps`), les 19 apps listées, aucune
    configuration manuelle.
- **Scénario complet sur l'application réelle** (binaire debug + frontend de
  production, base isolée) : « Connecte la suite ArtCraft et crée dans
  VectorCraft un logo simple (cercle bleu + texte GLM) puis exporte-le en SVG
  dans ArtCraftAgents/write » :
  - compétence `artcraft-suite` chargée à 100 % (seule, sans faux positifs) ;
  - **17 appels MCP ArtCraft** + 1 lecture du SVG, tous via
    `mcp__artcraft__*`, aucune commande de configuration/recherche ;
  - **~31 s** au total (contre > 9 min et échec sur 2.16.7), SVG de
    2 097 octets créé et vérifié, réponse finale correcte avec le chemin.
- Frontend : **320 tests Vitest / 72 fichiers**, **38 tests E2E / 11 fichiers**,
  axe-core 0 violation, `cargo fmt --check`, clippy
  `--workspace --all-targets -D warnings` verts (Prettier global ignore
  `.video-v2/`, dossier utilisateur non suivi laissé intact).
- Audits `pnpm audit --prod --audit-level=high`, `cargo audit` (0
  vulnérabilité, 2 avertissements `unmaintained` autorisés : `chrono`,
  `ttf-parser`), `cargo deny check` OK.

### Assets
- `glm-desktop-2.16.8-1-x86_64.pkg.tar.zst` (20 757 737 octets, SHA256
  `51ef56acdf3a8161bdb78938c6498f69fddbfc1cea924e18a88bf8b68b82f774`) ;
- `GLM-Desktop_2.16.8_amd64.AppImage` (119 138 808 octets, SHA256
  `97b463a48c8053ec0afe15888be3a4dd00c49986ad949e646c6a9791b649a517`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=2078`), serveur `artcraft` provisionné
  automatiquement.

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.8-1`,
  `glm --version` = `glm 2.16.8`, `glm doctor` OK, `pacman -Qkk` =
  22 fichiers / 0 fichier modifié ; démarrage installé sur base isolée
  `GLM_STARTUP_MS=591`.
- **Vérification sur l'application installée** (base isolée copiée de la base
  réelle, entrée `artcraft` supprimée avant lancement) : le démarrage recrée
  `mcp_servers.artcraft`, le registre 19 apps et la skill ; le prompt
  « Connecte ArtCraft et liste les applications de la suite disponibles »
  répond en **9 s** avec **1 appel** `mcp__artcraft__craft_list_apps` et les
  19 apps listées, sans aucune configuration manuelle.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.8`
  (commit `a63cd8e`, tag signé GPG `v2.16.8`, 7 assets).

## [2.16.7] — 2026-12-19

### Corrigé
- **Rail des sous-agents remis à zéro à chaque nouveau chat** :
  - le bandeau ne considère plus que les missions rattachées à la
    **session de chat active** (`parentSession`) : changer de conversation ou
    cliquer sur « Nouveau chat » masque immédiatement les missions et
    l'historique « Terminés (N) » des autres conversations, et le rail
    disparaît complètement quand la nouvelle conversation n'a encore aucune
    mission ;
  - l'état local du bandeau (historique déplié, popover de détail ouvert) est
    réinitialisé à chaque changement de session ;
  - les missions, rapports et diffs des anciennes conversations restent
    consultables en rouvrant leur session ; aucune donnée n'est supprimée de
    la base ;
  - les cartes de délégation Dots et le lancement manuel restent inchangés.
- **Version 2.16.7** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation de release. Aucun
  changement de schéma SQLite (v32), aucune nouvelle dépendance.

### Vérifié
- Tests ciblés : rail limité à la session active, disparition des missions et
  de l'historique d'une autre session, remise à zéro (historique replié +
  popover fermé) au changement de chat, retour à zéro sur une session vide.
- **Tests sur l'application réelle** (candidat paquet 2.16.7, UI Wayland
  plein écran, base isolée copiée de la base réelle avec une session
  « Ancienne conversation » rattachée à 3 missions terminées) :
  - ouverture de l'ancienne conversation : rail « Terminés (3) » + « Lancer » ;
  - « Nouveau chat » (Ctrl+Shift+N) : le rail disparaît complètement (aucun
    « Terminés », aucun « Lancer »), la nouvelle session est créée vide ;
  - réouverture de l'ancienne conversation : « Terminés (3) » + « Lancer »
    réapparaissent (historique conservé par session, rien supprimé en base).
- Lint, typecheck, **320 tests Vitest / 72 fichiers**, **650 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings` verts
  (le contrôle Prettier global ignore le dossier utilisateur non suivi
  `.video-v2/`, laissé intact).
- Audits `pnpm audit --prod --audit-level=high`, `cargo audit` (0
  vulnérabilité, 2 avertissements `unmaintained` autorisés : `chrono`,
  `ttf-parser`) et `cargo deny check` OK.

### Assets
- `glm-desktop-2.16.7-1-x86_64.pkg.tar.zst` (20 740 987 octets, SHA256
  `9e378d682da8f4b69690c1258c6ac2dc92bd9f17c3c24684f9442821ccc11df5`) ;
- `GLM-Desktop_2.16.7_amd64.AppImage` (119 126 520 octets, SHA256
  `a08bd88af5d2402075c6bb891413e81baa992b20bfb134fe65f73cf1298fb973`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=3864`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.7-1`,
  `glm --version` = `glm 2.16.7`, `glm doctor` OK, `pacman -Qkk` =
  22 fichiers / 0 fichier modifié ; démarrage installé sur base isolée
  `GLM_STARTUP_MS=515`.
- **Vérification sur l'application installée** (base isolée avec session
  « Ancienne conversation » rattachée à 3 missions terminées) : l'ancienne
  conversation affiche « Terminés (3) » + « Lancer » ; « Nouveau chat »
  (Ctrl+Shift+N) masque totalement le rail (aucun « Terminés », aucun
  « Lancer »).
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.7`
  (commit `30c5ae6`, tag signé GPG `v2.16.7`, 7 assets).

## [2.16.6] — 2026-12-19

### Corrigé
- **Barre des sous-agents saturée par les missions terminées** :
  - le rail n'affiche plus par défaut que les sous-agents **actifs**
    (`running` / `queued`) ; les missions `done`, `failed`, `stopped` et
    `interrupted` ne s'accumulent plus en pastilles dans la barre et le
    compteur ne compte que les missions actives ;
  - les missions terminées restent accessibles à la demande via un bouton
    compact repliable **« Terminés (N) »** dans le rail : un clic déplie
    leurs pastilles pour consulter le rapport, les logs, le diff ou reprendre
    une mission interrompue, sans encombrer la barre par défaut ;
  - le popover de détail se ferme automatiquement dès que la mission
    correspondante n'est plus affichée (fin de mission ou historique replié) ;
  - les cartes de délégation Dots dans le chat et le lancement manuel restent
    inchangés.
- **Version 2.16.6** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation de release. Aucun
  changement de schéma SQLite (v32), aucune nouvelle dépendance.

### Vérifié
- Tests ciblés : rail limité aux missions actives, compteur actif, historique
  replié/déplié à la demande, disparition immédiate d'une pastille à la fin
  d'une mission, accès conservé au diff d'un sous-agent terminé.
- **Tests sur l'application réelle** (candidat paquet 2.16.6, UI Wayland
  plein écran, base isolée copiée de la base réelle avec 10 missions
  terminées) :
  - au démarrage, aucune pastille terminée n'est affichée : rail compact
    « Terminés (10) » + « Lancer » ;
  - un clic sur « Terminés (10) » déplie les 10 pastilles et ouvre le détail
    d'une mission (rapport/logs) ;
  - délégation réelle Rédacteur : pendant l'exécution, le rail affiche
    uniquement `1 · 1 EN COURS · Rédacteur · Terminés (10) · Lancer` ; à la
    fin, la pastille active disparaît et le rail revient à « Terminés (11) ».
- Lint, typecheck, **318 tests Vitest / 72 fichiers**, **650 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings` verts
  (le contrôle Prettier global ignore le dossier utilisateur non suivi
  `.video-v2/`, laissé intact).
- Audits `pnpm audit --prod --audit-level=high`, `cargo audit` (0
  vulnérabilité, 2 avertissements `unmaintained` autorisés : `chrono`,
  `ttf-parser`) et `cargo deny check` OK.

### Assets
- `glm-desktop-2.16.6-1-x86_64.pkg.tar.zst` (20 728 651 octets, SHA256
  `5fdcea3a79fffd309b503e050b550e38e042ac0b45bba516255a4efb70eefb83`) ;
- `GLM-Desktop_2.16.6_amd64.AppImage` (119 126 520 octets, SHA256
  `20eaf90a4831fc04464bae94ba23de2660fbf7b2eb5ad33f552235521d58a886`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=3865`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.6-1`,
  `glm --version` = `glm 2.16.6`, `glm doctor` OK, `pacman -Qkk` =
  22 fichiers / 0 fichier modifié ; démarrage installé sur base isolée
  `GLM_STARTUP_MS=601`.
- **Vérification sur l'application installée** (base isolée copiée de la base
  réelle avec 10 missions terminées) : rail compact « Terminés (10) » +
  « Lancer », aucune pastille terminée affichée.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.6`
  (commit `2a0e811`, tag signé GPG `v2.16.6`, 7 assets).

## [2.16.5] — 2026-12-19

### Corrigé
- **Gel de l'interface pendant les longues réponses / sous-agents** :
  - diagnostic sur la base et les journaux réels : `coredumpctl` montrait
    `WebKitWebProcess` en SIGABRT (`WatchDogQueue`) avec « WebProcess didn't
    exit as expected after the UI process connection was closed » — conséquence
    de la fermeture du processus UI, pas la cause ; la portée applicative avait
    consommé 2 min 51 s de CPU en 4 min 56 s (pic 555 Mo), sans OOM ni erreur
    GPU ; la capture du 11:48:44 montrait encore « GLM écrit… », le bouton
    d'arrêt et « 1 EN COURS » alors que le sous-agent était terminé à 11:48:20
    et la réponse enregistrée à 11:48:33 : le rendu WebKitGTK était saturé et
    ne traitait plus les événements ;
  - reproduction en plein écran sur 2.16.4 : le streaming d'une réponse
    Markdown avec tableaux consommait **100 à 135 % CPU** dans
    `WebKitWebProcess` en continu, un sous-agent en cours 50 à 65 % ; causes
    cumulées : Markdown (remark-gfm/math + KaTeX) reparsé à chaque frame,
    `MessageItem` ré-rendu à chaque mise à jour de sous-agent (Markdown non
    mémoïsé), et animations CSS infinies (`subagent-pulse`, `caret-pulse`,
    `shimmer`) entretenant un repaint continu sous WebKitGTK ;
  - **buffer de streaming coalescé** : deltas regroupés à ~10 mises à jour/s
    jusqu'à 4 000 caractères puis ~4/s au-delà (longs rapports/tableaux),
    avec flush immédiat en fin de génération ou d'erreur — aucun texte perdu,
    rendu Markdown conservé ;
  - **animations CSS infinies du chat supprimées** (pulsation sous-agent,
    caret et shimmer remplacés par des indicateurs statiques) ;
  - `Markdown` mémoïsé, plugins mathématiques (`remark-math`/`rehype-katex`)
    chargés uniquement si le texte contient `$`, et `ChatView` ne s'abonne
    plus à l'objet `stream` complet.
- **Version 2.16.5** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation de release. Aucun
  changement de schéma SQLite (v32), aucune nouvelle dépendance.

### Vérifié
- Tests ciblés : coalescence des tokens à 100 ms, ralentissement à 250 ms
  au-delà de 4 000 caractères, flush immédiat en cas d'erreur, garde-fou CSS
  interdisant les animations infinies du chat.
- **Mesures sur l'application réelle** (UI Wayland plein écran, base isolée) :
  - 2.16.4 : streaming plein écran ~9 000 caractères/tableaux →
    `WebKitWebProcess` **100–135 % CPU** ; sous-agent en cours **50–65 %** ;
  - 2.16.5 : streaming plein écran ~12 000 caractères/tableaux →
    `WebKitWebProcess` **30–60 % CPU** (4 mises à jour/s sur la partie longue),
    retour à **1–2 %** au repos ; délégation réelle Rédacteur → **27–34 %**
    pendant l'exécution, carte « Délégation à Rédacteur · Terminé » et rapport
    affichés, interface réactive.
- `pnpm check` vert : **316 tests Vitest / 72 fichiers**, **650 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`.
- Audits `pnpm audit --prod --audit-level=high`, `cargo audit`, `cargo deny`
  OK (2 avertissements `unmaintained` autorisés).

### Assets
- `glm-desktop-2.16.5-1-x86_64.pkg.tar.zst` (20 740 271 octets, SHA256
  `c680e2a04383c8b1d5f782b53b8d3904b157e98bef9a4660d4edded7bb490e16`) ;
- `GLM-Desktop_2.16.5_amd64.AppImage` (119 126 520 octets, SHA256
  `0ec16fa4d860678cff63638c3dc66b42e0d3ebb5eb13aaaecac68ac929014164`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1139`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.5-1`,
  `glm --version` = `glm 2.16.5`, `glm doctor` OK, `pacman -Qkk` =
  22 fichiers / 0 fichier modifié ; démarrage installé sur base isolée
  `GLM_STARTUP_MS=701`.
- **Vérification sur l'application installée** (base isolée, UI Wayland
  plein écran, provider réel `deepseek-v4.1-flash-1214`) :
  - délégation Rédacteur : `WebKitWebProcess` **26–39 % CPU** pendant
    l'exécution, rapport de 1 706 caractères, carte « Délégation à Rédacteur ·
    Terminé » et rapport affichés ;
  - streaming d'une réponse Markdown de ~10 800 caractères avec tableaux :
    `WebKitWebProcess` **45–69 % CPU** (contre **100–135 %** mesurés en
    2.16.4), retour à **1–2 %** au repos, aucun nouveau coredump.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.5`
  (commit `9e7b296`, tag signé GPG `v2.16.5`, 7 assets).

## [2.16.4] — 2026-12-19

### Corrigé
- **Rapports des bots Dots toujours livrés** :
  - **synthèse finale forcée sans outils** quand le budget d'itérations est
    épuisé ou que le modèle n'a produit aucun texte : les bots Researcher
    consommaient leurs 20 itérations en recherches et rendaient un rapport
    vide ou un simple récit de démarche ; ils rédigent désormais un rapport
    final exploitable transmis à GLM et affiché dans la carte de délégation ;
  - **repli déterministe** sur les derniers résultats d'outils si la synthèse
    finale échoue (jamais de rapport vide) ;
  - **compaction du contexte des sous-agents** : résultats d'outils limités à
    6 000 caractères dans la conversation et anciens résultats tronqués
    (seuls les 5 plus récents restent complets), évitant l'explosion à
    1,4 M tokens d'entrée par bot ;
  - prompts sous-agents renforcés : usage parcimonieux des outils et rapport
    final obligatoire ; prompt parent : attendre `wait_subagent` et ne relancer
    un bot que sur échec ou rapport réellement inutilisable, jamais pendant
    qu'il travaille.
- **Version 2.16.4** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation de release. Aucun
  changement de schéma SQLite (v32), aucune nouvelle dépendance.

### Vérifié
- Tests ciblés : synthèse finale sans outils après épuisement du budget
  (rapport non vide, tokens/coût cumulés), repli sur résultats d'outils,
  compaction des anciens résultats sans toucher aux récents, délégation réelle
  d'un bot sur serveur Ollama factice.
- **Tests sur l'application réelle** (UI Wayland, base isolée) :
  - serveur OpenAI mocké : bot forcé à 20 itérations d'outils puis appel de
    synthèse finale avec 0 outil → statut `done`, `budget_exhausted`,
    rapport final non vide affiché (carte « Délégation à Researcher ·
    Terminé » + « Rapport final du bot », rail Researcher) ; 21 requêtes bot
    dont la synthèse finale (43 messages, 1 662 caractères, contexte contenu) ;
  - provider réel `deepseek-v4.1-flash-1214` : « Demande au bot Rédacteur
    d'écrire un slogan court pour GLM Desktop, puis attends son rapport » →
    `delegate_to_bot` + `wait_subagent`, rapport Rédacteur de 1 627 caractères
    en 1 itération, synthèse GLM correcte.
- `pnpm check` vert : **312 tests Vitest / 71 fichiers**, **650 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`.
- Audits `pnpm audit --prod --audit-level=high`, `cargo audit`, `cargo deny`
  OK (2 avertissements `unmaintained` autorisés).

### Assets
- `glm-desktop-2.16.4-1-x86_64.pkg.tar.zst` (20 738 109 octets, SHA256
  `e3e2ff16b4ff3a5cda57f394e46d3bebe4fc1a4a03c1b4c857c6a795d67d05b9`) ;
- `GLM-Desktop_2.16.4_amd64.AppImage` (119 126 520 octets, SHA256
  `8dd1b3c4dce7ab272c20b70838496bf2379080540617f4c1ac1491ebce295cfe`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1293`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.4-1`,
  `glm --version` = `glm 2.16.4`, `glm doctor` OK ; démarrage installé sur
  base isolée `GLM_STARTUP_MS=543`.
- **Vérification sur l'application installée** (base isolée, serveur OpenAI
  mocké) : bot Researcher poussé à 20 itérations d'outils puis synthèse finale
  sans outil → statut `done`, rapport final non vide de 111 caractères
  (43 messages, 1 662 caractères dans le contexte), transmis à GLM.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.4`
  (commit `a0486e8`, tag signé GPG `v2.16.4`, 7 assets).

## [2.16.3] — 2026-12-19

### Corrigé
- **Plafond quotidien fiable et visible** :
  - un plafond actif à **0 $ bloque désormais tous les envois** (au lieu de
    désactiver le plafond) avec un message explicite ; nouvel interrupteur
    « **Plafond quotidien actif** » pour autoriser des dépenses illimitées
    (les coûts restent suivis dans Coûts) ;
  - **alerte à 80 %** (et plus seulement blocage à 100 %) affichée dans la
    barre supérieure, la page Coûts et Réglages → Modèles & Providers, avec
    dépense du jour, plafond et pourcentage ;
  - la dépense quotidienne agrège **chat + flotte + sous-agents** (bots Dots)
    via `cost_since_all`, et le contrôle s'applique aussi à la régénération,
    l'édition, la reprise, les sous-agents et la flotte ;
  - coût calculé côté backend avec **repli sur le catalogue de prix du modèle**
    quand l'UI n'envoie pas de prix (évite `cost_usd` NULL et un budget qui ne
    se déclenche jamais) ;
  - seuil d'alerte des budgets mensuels corrigé à 80 % inclus.
- **Version 2.16.3** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation de release. Aucun
  changement de schéma SQLite (v32), aucune nouvelle dépendance.

### Vérifié
- Tests ciblés : plafond 0 bloquant, interrupteur désactivant le plafond,
  alerte à 80 % exacte, agrégation chat + flotte + sous-agents, repli de prix
  backend, statut du plafond dans les Réglages et le store de coûts.
- **Tests sur l'application réelle** (UI Wayland, base isolée, serveur OpenAI
  mocké) : plafond actif à 0 $ → bandeau d'alerte, envoi refusé avec message
  explicite et **0 requête** au provider ; plafond à 5 $ → envoi autorisé et
  coût `0,0000654 $` enregistré même avec prix UI nuls (repli backend) ;
  plafond à 0,00001 $ après dépense → blocage avec bandeau ; plafond désactivé
  à 0 $ → envoi autorisé et coût enregistré.
- `pnpm check` vert : **312 tests Vitest / 71 fichiers**, **648 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`.
- Audits `pnpm audit --prod --audit-level=high`, `cargo audit`, `cargo deny`
  OK (2 avertissements `unmaintained` autorisés).

### Assets
- `glm-desktop-2.16.3-1-x86_64.pkg.tar.zst` (20 727 234 octets, SHA256
  `49b0b550a0ae276996756c9ce7998e7acbfb590d8e02fb165f92f56f027d1609`) ;
- `GLM-Desktop_2.16.3_amd64.AppImage` (119 118 328 octets, SHA256
  `681af3531ad3eca1d8356bf7f28297b478c88b1fecd14e958088866754e8f412`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1234`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.3-1`,
  `glm --version` = `glm 2.16.3`, `glm doctor` OK ; démarrage installé sur
  base isolée `GLM_STARTUP_MS=516`.
- **Vérification sur l'application installée** (base isolée, serveur OpenAI
  mocké, plafond actif à 0 $) : bandeau « Budget quotidien atteint », envoi
  refusé avec message explicite « Budget quotidien à 0 $ : aucun envoi
  autorisé… », 0 message créé et 0 requête au provider.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.3`
  (commit `187a079`, tag signé GPG `v2.16.3`, 7 assets).

## [2.16.2] — 2026-12-19

### Corrigé
- **Délégation Dots fiable** : la règle de collaboration est déplacée en fin de
  prompt système (consigne prioritaire, exemples de routage vers Designer,
  Rédacteur, Coder, Researcher, Analyste de données, SQL, Sécurité, DevOps,
  Tuteur, Traducteur, Chef de projet, Chef de produit, et catalogue des bots
  actifs) et la description de `delegate_to_bot` est renforcée. Une demande
  naturelle sans nommer les bots déclenche désormais la délégation.
- **Témoin visible dans la conversation** : chaque appel `delegate_to_bot`
  affiche une carte « Bots Dots mobilisés » avec avatar Dot, nom du bot,
  mission, statut en direct (en attente / en cours / terminé / échec), erreur
  éventuelle et rapport final repliable.
- **Rail des sous-agents repositionné** : il quitte le flottant en haut à
  droite (qui recouvrait les messages) pour s'afficher dans le flux juste
  au-dessus du composer ; les pastilles de bots affichent le nom du bot et le
  popover s'ouvre vers le haut.
- **Version 2.16.2** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation de release. Aucun
  changement de schéma SQLite (v32), aucune nouvelle dépendance.

### Vérifié
- `pnpm check` vert : **310 tests Vitest / 71 fichiers**, **644 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`.
- Tests ciblés : carte de délégation (statut en direct, rapport, absence sans
  appel), rail Dot avec nom du bot, prompt de délégation, auto-délégation
  refusée, mission réelle d'un bot délégué.
- **Test sur l'application réelle** (UI Wayland, base isolée) : avec un
  serveur OpenAI local mocké, le payload envoyé au modèle contient la règle
  Dots, le catalogue et l'outil `delegate_to_bot` ; les sous-agents ne
  reçoivent pas l'outil de délégation ; les cartes « Bots Dots mobilisés »
  (Designer, Rédacteur) et le rail au-dessus du composer affichent les statuts
  en direct puis les rapports. Test réel avec le provider configuré
  (`deepseek-v4.1-flash-1214`) sur « tu peux me créer une page web pour une
  pub sur le Maroc » : délégation automatique Designer + Rédacteur et témoin
  affiché dans l'interface.

### Assets
- `glm-desktop-2.16.2-1-x86_64.pkg.tar.zst` (20 725 151 octets, SHA256
  `76a19b09cd871ac04588c0d033f1068da1761927c8e3cf4c0fc32300ce2ea938`) ;
- `GLM-Desktop_2.16.2_amd64.AppImage` (119 110 136 octets, SHA256
  `020b2b1e26dd30bbb184ddf8009d89579ab8314cc184b2f114cd9196c5ff329b`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1333`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.2-1`,
  `glm --version` = `glm 2.16.2`, `glm doctor` OK ; démarrage installé sur
  base isolée `GLM_STARTUP_MS=501`.
- **Vérification sur l'application installée** (base isolée, serveur OpenAI
  mocké) : le payload parent contient `delegate_to_bot`, la règle Dots et le
  catalogue ; les sous-agents ne reçoivent pas `delegate_to_bot` ; les cartes
  « Bots Dots mobilisés · 2 » (Designer et Rédacteur, statut Terminé, rapports)
  et le rail « 2 · Designer · Rédacteur » au-dessus du composer sont visibles.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.2`
  (commit `872a727`, tag signé GPG `v2.16.2`, 7 assets).

## [2.16.1] — 2026-12-19

### Corrigé
- **Collaboration des bots compagnons (Dots) rétablie** : le prompt système
  liste désormais les bots actifs (identifiant, nom, résumé de persona) et
  invite GLM à décomposer chaque tâche pour déléguer les volets spécialisés.
- **Nouvel outil `delegate_to_bot(bot, task)`** : résout un bot par identifiant
  ou par nom, refuse l'auto-délégation et le lance comme sous-agent en
  arrière-plan avec sa persona, son modèle/provider, ses paramètres
  d'échantillonnage, son allowlist d'outils/compétences, ses mémoires
  pertinentes et son budget propre (20 itérations par défaut). Le suivi passe
  par les outils existants (`wait_subagent`, `subagent_status`,
  `cancel_subagent`), le rail des sous-agents (avatar Dot), l'injection des
  rapports dans la boucle parente et la reprise après interruption. Les
  statistiques du bot incluent désormais ses missions déléguées.
- **Garde-fous** : un sous-agent ne peut jamais relancer `delegate_to_bot` ni
  `spawn_subagent` ; en effort faible, la délégation est masquée comme
  `spawn_subagent` ; `delegate_to_bot` est ajouté à la liste noire de l'API
  locale et aux marqueurs d'injection.
- **Version 2.16.1** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation de release. Aucun
  changement de schéma SQLite (v32), aucune nouvelle dépendance.

### Vérifié
- `pnpm check` vert : **307 tests Vitest / 70 fichiers**, **644 tests Rust
  passés / 24 ignorés** (637 avant + 7 nouveaux tests), **38 tests E2E / 11
  fichiers**, axe-core 0 violation, `cargo fmt --check`, clippy
  `--workspace --all-targets -D warnings`.
- Audits : `pnpm audit --prod --audit-level=high` OK, `cargo audit` OK
  (2 avertissements `unmaintained` autorisés), `cargo deny check` OK.
- Tests ciblés : bots résolus par id/nom, allowlist de bot filtrée, prompt de
  délégation (effort faible et bot restreint), auto-délégation refusée, mission
  réelle d'un bot délégué via serveur Ollama factice (rapport et statistiques),
  rendu Dot dans le rail des sous-agents.

### Assets
- `glm-desktop-2.16.1-1-x86_64.pkg.tar.zst` (20 723 804 octets, SHA256
  `20cf1670992a3c05dbda539a5a3e3bdd92b582582bfda387b1ba8c5a53af7098`) ;
- `GLM-Desktop_2.16.1_amd64.AppImage` (119 122 424 octets, SHA256
  `900bc56557f900fbf7294e7b9ed39a3315adbe2959bb51829fff2dc151c3b45e`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1268`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.1-1`,
  `glm --version` = `glm 2.16.1`, `glm doctor` OK ; démarrage installé sur
  base isolée `GLM_STARTUP_MS=556`.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.1`
  (commit `c2d8ee3`, tag signé GPG `v2.16.1`, 7 assets).

## [2.16.0] — 2026-12-18

### Ajouté
- **Douze nouvelles compétences intégrées (26 → 38)** : `sql-optimisation`,
  `regex-maitre`, `performance-web`, `api-rest`, `conteneurs-docker`,
  `seo-audit`, `accessibilite-web`, `veille-concurrentielle`,
  `plan-formation`, `automatisation-cli`, `maths-resolution`,
  `veille-technologique`. Chacune fournit un guide dense (méthode, format de
  sortie, checklist, pièges, critère de sortie) déclenché par correspondance
  nom/description/mots-clés.
- **Six serveurs MCP préconfigurés supplémentaires (5 → 11)** : Context7
  (`npx -y @upstash/context7-mcp`), Sequential Thinking
  (`npx -y @modelcontextprotocol/server-sequential-thinking`), Memory
  (`npx -y @modelcontextprotocol/server-memory`) et, via `uvx`, Fetch
  (`mcp-server-fetch`), Git (`mcp-server-git`) et Time (`mcp-server-time`).
  Paquets vérifiés sur npm et PyPI ; insertion `INSERT OR IGNORE` idempotente
  au démarrage sans écraser les serveurs existants.
- **Six nouveaux bots prédéfinis (12 → 18)** : SQL, Designer, Dataviz,
  Négociateur, Architecte et Chef de projet, avec personas françaises denses
  (≥ 8 lignes) et avatars déterministes existants.
- **Six nouveaux outils d'agent (39 → 45)** : `directory_tree`, `find_file`,
  `count_lines` (lecture seule), `list_processes` et `http_request` (Safe,
  lecture seule réseau/processus), `append_file` (ajout sans écrasement,
  approbation requise). Helpers d'arborescence/recherche respectant les
  dossiers ignorés et chemins sensibles.
- **i18n** : mention des 38 compétences intégrées dans l'aide d'injection
  automatique (fr/en).

### Changé
- **Version 2.16.0** alignée dans le workspace Cargo, `Cargo.lock`, les
  manifests npm/Tauri, le `PKGBUILD` et la documentation de release
  (départ réel du dépôt : 2.15.7, dérive signalée dans `SESSION_STATE.md`).
- **Compatibilité** : aucun changement de schéma SQLite (v32), aucune nouvelle
  dépendance Cargo/pnpm ; les serveurs MCP sont des commandes externes.

### Vérifié
- `pnpm check` vert : **306 tests Vitest / 70 fichiers**, **637 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`.
- Tests ciblés : `cargo test -p glm-core -p glm-memory` (18 presets, 11
  serveurs MCP), `builtin_library_is_complete_and_dense` (38 skills denses),
  outils `directory_tree`/`find_file`/`count_lines`/`append_file`/
  `list_processes`/`http_request`.

### Assets
- `glm-desktop-2.16.0-1-x86_64.pkg.tar.zst` (20 711 080 octets, SHA256
  `10bbb20bbd245c225e54b3bc3e3035d2aa6181a7805b32c469b9b06515bd3782`) ;
- `GLM-Desktop_2.16.0_amd64.AppImage` (119 093 752 octets, SHA256
  `42d6b67fb880b5987a630dcf92e5a35e41b6fa264bd298f0a2e725d09c234f95`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=660`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.16.0-1`,
  `glm --version` = `glm 2.16.0`, `glm doctor` OK ; démarrage installé sur
  base isolée `GLM_STARTUP_MS=552`.
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.0`
  (commit `00e68ed`, tag signé GPG `v2.16.0`, 7 assets).

## [2.15.7] — 2026-12-18

### Modifié
- **Réglages → Modèles & Providers → Modèles par défaut** : chaque usage
  (Chat, Code, Vision) dispose désormais d’une liste déroulante des modèles
  réellement détectés sur les providers actifs (groupés par provider via
  `list_all_models`, avec rafraîchissement, compteur et erreurs par
  provider), au lieu du seul bouton « Utiliser la sélection ».
- **Effacement des défauts** : option « Non défini » dans chaque liste et
  bouton corbeille dédié pour vider `models.default.<usage>` et laisser
  l’usage sans modèle par défaut ; un défaut enregistré pointant vers un
  modèle indisponible reste visible dans le sélecteur.
- Design aligné sur Graphite Aurora (ligne de réglage, sélecteur natif,
  bouton icône, état de détection et bouton Actualiser dans l’en-tête de
  section).

### Vérifié
- `pnpm check` vert : **306 tests Vitest / 70 fichiers**, **634 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`.
- Tests Vitest : `SettingsDefaults.test.tsx` (modèles des providers actifs
  uniquement, optgroups, choix/enregistrement, effacement par bouton et
  « Non défini », défaut indisponible conservé).

### Assets
- `glm-desktop-2.15.7-1-x86_64.pkg.tar.zst` (20 667 194 octets, SHA256
  `cca281925be31d61468e488d222efde8c8df827b798afeb14dec58487660b0e2`) ;
- `GLM-Desktop_2.15.7_amd64.AppImage` (119 069 176 octets, SHA256
  `458b8a149ef788942ad74f1fef979422364d918e96310f1af77c80a7dff78f84`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1162`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.15.7-1`,
  `glm --version` = `glm 2.15.7`, `glm doctor` OK ; démarrage installé sur
  base isolée `GLM_STARTUP_MS=519` (RSS 607 Mio, PSS 312 Mio).
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.7`
  (commit `281e317`, tag signé GPG `v2.15.7`, 7 assets).

## [2.15.6] — 2026-12-18

### Corrigé
- **Page Compétences figée / non défilante** : les règles de layout
  `.skills-view`, `.skills-column`, `.skills-header`, `.skills-title` et
  `.skills-subtitle` étaient définies dans `mcp.css`, chargé uniquement avec
  la vue MCP (lazy). En ouvrant Compétences directement, la page n’avait plus
  `overflow-y: auto`, `flex: 1` ni `min-height: 0`, restait coupée sous le
  viewport sans pouvoir défiler. Ces règles sont déplacées dans `skills.css`
  (chargé avec le chunk Compétences) ; `mcp.css` conserve uniquement les
  règles MCP. Test de contrat CSS ajouté dans `LayoutSpacing.test.ts`.

### Vérifié
- `pnpm check` vert : **303 tests Vitest / 69 fichiers**, **634 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`.

### Assets
- `glm-desktop-2.15.6-1-x86_64.pkg.tar.zst` (20 672 031 octets, SHA256
  `d84ab8ab452dd5351f57b5393819d6f0d02b9371a7db47916cf401dfea816d50`) ;
- `GLM-Desktop_2.15.6_amd64.AppImage` (119 069 176 octets, SHA256
  `09462e434d66debb211a137889f7ac18fa98965c76e89ed1fd9dc54608e46e57`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1114`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.15.6-1`,
  `glm --version` = `glm 2.15.6`, `glm doctor` OK ; démarrage installé sur
  base isolée `GLM_STARTUP_MS=520` (RSS 612 Mio, PSS 315 Mio).
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.6`
  (commit `7c00a62`, tag signé GPG `v2.15.6`, 7 assets).

## [2.15.5] — 2026-12-18

### Corrigé
- **Lecture vocale des messages à bascule** : le bouton haut-parleur d’un
  message lance désormais la lecture via le moteur vocal annulable
  (`voice_speak_text`) et devient un bouton **Arrêter la lecture** actif
  (icône carré, `aria-pressed`) pendant la lecture ; un second clic arrête la
  lecture (`voice_speak_stop`) sans toucher à l’écoute continue ni déclencher
  de barge-in. La fin naturelle de lecture réinitialise automatiquement le
  bouton via `voice://state` ; cliquer sur un autre message bascule la
  lecture proprement.
- **Backend voix** : commande `voice_speak_stop` et méthode
  `VoiceEngine::stop_speaking` (arrêt de Piper/aplay, file vidée, état
  Idle/Listening émis sans barge-in) ; `speak_text` refuse un texte sans
  contenu lisible.

### Vérifié
- `pnpm check` vert : **302 tests Vitest / 69 fichiers**, **634 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`.
- Tests Vitest : `MessageSpeech.test.tsx` (bascule lecture/arrêt, état actif,
  synchronisation `voice://state`, reset en fin de lecture).
- Test Rust : refus d’une lecture sans texte lisible et arrêt idempotent.

### Assets
- `glm-desktop-2.15.5-1-x86_64.pkg.tar.zst` (20 657 957 octets, SHA256
  `2efa09cfdcc00e617d5dbadbf07f862161f0db4d8a129ea77cf091d887a2bc5c`) ;
- `GLM-Desktop_2.15.5_amd64.AppImage` (119 073 272 octets, SHA256
  `2faa307a33866b153604ea3925af4ce43dea53ff63cddcb77dce4e843b8dc277`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1135`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.15.5-1`,
  `glm --version` = `glm 2.15.5`, `glm doctor` OK ; base réelle en schéma v32 ;
  démarrage installé sur base isolée `GLM_STARTUP_MS=604` (RSS 626 Mio,
  PSS 324 Mio).
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.5`
  (commit `1cae788`, tag signé GPG `v2.15.5`, 7 assets).

## [2.15.4] — 2026-12-18

### Modifié
- **Souvenirs injectés dans le composer** : la ligne de puces « Souvenirs
  utilisés » au-dessus du texte est supprimée. Les souvenirs injectés sont
  désormais accessibles via un bouton icône cerveau compact dans la barre
  d’actions du composer (style icône de l’application), actif avec un badge
  compteur quand des souvenirs sont utilisés ; le survol affiche leur contenu
  et le clic ouvre le panneau Mémoire utilisateur.

### Vérifié
- `pnpm check` vert : **300 tests Vitest / 68 fichiers**, **633 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`.
- Tests Vitest : `ComposerMemory.test.tsx` (absence de puces, compteur,
  tooltip, ouverture du panneau, bouton disponible sans souvenir).

### Assets
- `glm-desktop-2.15.4-1-x86_64.pkg.tar.zst` (20 654 074 octets, SHA256
  `a961975cfd4e4fd19988943fa4ec209f5e046874e58723d025c6eaf5a8a44573`) ;
- `GLM-Desktop_2.15.4_amd64.AppImage` (119 060 984 octets, SHA256
  `163c9281fdffdf830208cb8ed6f27fd501ff8de7a6fc12728b95c032094f1541`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1148`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.15.4-1`,
  `glm --version` = `glm 2.15.4`, `glm doctor` OK ; base réelle en schéma v32 ;
  démarrage installé sur base isolée `GLM_STARTUP_MS=553` (RSS 606 Mio,
  PSS 313 Mio).
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.4`
  (commit `4ecbb54`, tag signé GPG `v2.15.4`, 7 assets).

## [2.15.3] — 2026-12-18

### Corrigé
- **Réglages → Images — ligne « Modèle / checkpoint »** : le sélecteur et son
  statut de détection ne débordent plus sur le libellé et l'aide à gauche ;
  la colonne de texte prend l'espace restant (`flex: 1 1 0`) et le champ modèle
  est contraint à sa colonne (largeur fluide, `min-width: 0`, sélecteur et
  bouton Actualiser dans la même largeur), y compris sur fenêtres étroites.

### Vérifié
- `pnpm check` vert (**298 tests Vitest / 67 fichiers**, **633 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`).
- Tests ciblés `SettingsImages.test.tsx` et `GalleryView.test.tsx` verts.

### Assets
- `glm-desktop-2.15.3-1-x86_64.pkg.tar.zst` (20 660 579 octets, SHA256
  `3f52351a47a51cd3754e7803e21072296ce9e7d819d3cc99e666bc9baebcad0a`) ;
- `GLM-Desktop_2.15.3_amd64.AppImage` (119 065 080 octets, SHA256
  `d8517c981f94e15204da0aaf149bbc6a27f3679de72fcd816860df6039c1ec1a`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1099`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.15.3-1`,
  `glm --version` = `glm 2.15.3`, `glm doctor` OK ; base réelle en schéma v32 ;
  démarrage installé sur base isolée `GLM_STARTUP_MS=506` (RSS 619 Mio,
  PSS 325 Mio).
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.3`
  (commit `91f92f4`, tag signé GPG `v2.15.3`, 7 assets).

## [2.15.2] — 2026-12-18

### Corrigé
- **Choix du provider et du modèle de génération dans la Galerie** : le
  studio de génération propose désormais un sélecteur de provider
  (ComfyUI, A1111, OpenAI, Gemini, OpenRouter), un sélecteur de compte cloud,
  la case « Cloud autorisé » et une liste déroulante des modèles détectés par
  `images_models` (triée, avec compteur, statut d'erreur et bouton
  Actualiser). Chaque changement est persisté dans `images.*` et attendu
  avant `images_generate` : le modèle choisi est réellement utilisé.
- **Détection des modèles fiable** : la Galerie charge `get_settings`,
  `list_providers` puis `images_models` au démarrage, présélectionne le
  provider cloud compatible et n'affiche plus « aucun modèle » pendant le
  chargement.
- **Filtre de la Galerie** : libellé clarifié en « Filtrer par provider »,
  liste complète des providers génératifs même sans image.
- **Réglages → Images** : modèles triés, sélection contrôlée et persistée,
  présélection automatique du provider cloud compatible lorsqu'il manque.

### Refonte visuelle
- **Galerie alignée sur Graphite Aurora** : studio de génération unifié
  (prompt + Générer/Décliner, contrôles Format/Provider/Modèle/Compte cloud,
  résumé du format avec aperçu et guides, options d'ancrage/adaptation/export),
  boutons et sélecteurs cohérents avec le reste de l'application, cartes,
  badges, panneau de déclinaison et états vides restylés avec les tokens du
  thème (violet/teal, surfaces et rayons communs).
- **Modales harmonisées** : détail d'image et déclinaison utilisent les
  classes de modales de l'application (en-tête avec icône, corps, actions) et
  suivent le thème clair/sombre/OLED.

### Vérifié
- `pnpm check` vert : **298 tests Vitest / 67 fichiers**, **633 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation
  sur la Galerie (remplie + modale de déclinaison) et les 14 vues, clippy
  `--workspace --all-targets -D warnings`.
- Tests Vitest : choix provider + modèle dans la Galerie (appels
  `set_setting` et `images_models`, valeur du sélecteur mise à jour), choix
  modèle dans Réglages, filtre providers complet, i18n fr/en.
- E2E `gallery.spec.ts` : sélection OpenRouter → Seedream, preset, génération
  mockée, déclinaison 2 presets, exports PNG/ZIP et audits axe-core.

### Assets
- `glm-desktop-2.15.2-1-x86_64.pkg.tar.zst` (20 667 946 octets, SHA256
  `1f5b1fdc2482208db59805b0a1aaea6c3198cb104cd21095a164d83763ba7f90`) ;
- `GLM-Desktop_2.15.2_amd64.AppImage` (119 069 176 octets, SHA256
  `7ddb40c4f9dcb3902e21c0a98b3cfb987da4d130efce6a221024a84455c2a08b`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1107`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.15.2-1`,
  `glm --version` = `glm 2.15.2`, `glm doctor` OK ; base réelle en schéma v32 ;
  démarrage installé sur base isolée `GLM_STARTUP_MS=510` (RSS 618 Mio,
  PSS 324 Mio).
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.2`
  (commit `5249e5e`, tag signé GPG `v2.15.2`, 7 assets).

## [2.15.1] — 2026-12-18

### Corrigé
- **Sélecteur de modèles d'images** : le champ « Modèle / checkpoint » de
  Réglages → Images utilise désormais une liste déroulante native des modèles
  détectés par `images_models` (OpenRouter, ComfyUI, A1111, OpenAI, Gemini)
  au lieu d'un `datalist` peu visible sous WebKit ; le modèle courant reste
  sélectionnable, le bouton Actualiser relance la détection et la saisie
  manuelle n'est conservée que si aucun modèle n'est détecté.
- **Filtre Provider de la Galerie** : le sélecteur affiche tous les providers
  génératifs connus (ComfyUI, A1111, OpenAI, Gemini, OpenRouter, Importées)
  même lorsque la galerie est vide, au lieu du seul « Tous ».

### Vérifié
- `pnpm check` vert : **297 tests Vitest / 67 fichiers**, **633 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core 0 violation,
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`.
- Tests Vitest : sélection d'un modèle dans la liste détectée
  (`images.model` mis à jour), présence de tous les providers génératifs dans
  le filtre Galerie sans image, parité i18n fr/en.

### Assets
- `glm-desktop-2.15.1-1-x86_64.pkg.tar.zst` (20 656 244 octets, SHA256
  `084197b100984556e50e30400d15eae39c3da71870b58f0b902e03e17aa50a9a`) ;
- `GLM-Desktop_2.15.1_amd64.AppImage` (119 060 984 octets, SHA256
  `c11210990248c4eaa439ff815ca1affc88ef9aeabd353971e71163309e084af7`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1117`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.15.1-1`,
  `glm --version` = `glm 2.15.1`, `glm doctor` OK ; base réelle déjà en
  schéma v32 (migration v31 → v32 effectuée en 2.15.0, sauvegardes présentes) ;
  démarrage installé sur base isolée `GLM_STARTUP_MS=493` (RSS 620 Mio,
  PSS 325 Mio).
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.1`
  (commit `6e59bca`, tag signé GPG `v2.15.1`, 7 assets).

## [2.15.0] — 2026-12-18

### Ajouté
- **Catalogue de presets réseaux sociaux (T9.1)** : source de vérité
  unique `apps/desktop/src/lib/socialPresets.json` (24 presets : Instagram,
  TikTok, YouTube, X, LinkedIn, Facebook, Pinterest, Threads, 5 carrés
  génériques et Personnalisé 128–4096 px) avec zones sûres, stratégies par
  défaut, helpers TS et lecture Rust via `include_str!` ; tests de cohérence
  (ratios, doublons, zones sûres bornées).
- **Sélecteur de format et store Galerie (T9.2)** : sélecteur groupé
  recherche/favoris (3 derniers formats persistés), option Personnalisé
  validée, aperçu au bon ratio, i18n fr/en et accessibilité axe-core.
- **Génération adaptée et recadrage exact (T9.3)** : taille provider
  approchée puis recadrage couverture `crate image` aux dimensions exactes
  avec ancrage centre/haut/bas, refus d'upscale > 110 %, enrichissement du
  prompt par le provider LLM courant (« Adapter au réseau »), métadonnées
  sociales persistées et affichées dans le détail.
- **Déclinaison multi-réseaux (T9.4)** : file de jobs en arrière-plan
  (`image_jobs`/`image_job_items`, progression par preset, annulation
  globale, reprise silencieuse `interrupted` au démarrage), stratégies
  dérivation/régénération par défaut issues du catalogue, résultats groupés
  dans la Galerie (badge réseau + source commune), UI de sélection/stratégie.
- **Zones sûres et export (T9.5)** : overlay des guides en aperçu et dans la
  visionneuse, copie marquée « Exporter avec guides » (jamais par défaut),
  export PNG/JPEG à qualité réglable, nommage
  `<plateforme>-<preset>-<slug>.<ext>` et export ZIP d'une déclinaison.
- **Intégration agent et documentation (T9.6)** : outil `generate_image`
  acceptant un `preset` (dimensions exactes, métadonnées plateforme) et note
  `youtube-thumbnail` → `youtube_set_thumbnail` dans la compétence
  `video-producer` ; README, CHANGELOG et compteurs mis à jour.

### Modifié
- **Schéma SQLite v32** : migration idempotente avec sauvegarde
  pré-migration ajoutant `preset_id`, `platform`, `prompt_used`,
  `source_image_id`, `group_id` aux images et les tables
  `image_jobs`/`image_job_items` (stratégie, statut, progression, erreurs) ;
  métadonnées exposées dans `GalleryImage`.
- **Commande `images_generate`** enrichie (`preset_id`, dimensions
  personnalisées, ancrage, prompt utilisé), nouvelles commandes
  `images_enhance_prompt`, `images_decline`, `images_jobs_list`,
  `images_job_cancel`, `images_export` (format/qualité/guides),
  `images_export_zip` ; événement `images://job`.
- **Aucune nouvelle dépendance** : réutilisation de la crate `image` et de
  `zip` déjà présentes dans le workspace/Tauri.

### Vérifié
- `pnpm check` vert : **296 tests Vitest / 67 fichiers**, **633 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core
  **0 violation** sur la Galerie (remplie + modale de déclinaison) et les
  14 vues auditées, `cargo fmt --check`, clippy
  `--workspace --all-targets -D warnings`.
- Tests Rust : recadrage couverture/ancrages/garde-fou 110 %, migration v32
  idempotente, file de déclinaison 3 presets (2 dérivées + 1 régénérée avec
  provider mocké), annulation globale, reprise `interrupted`, overlay zones
  sûres PNG/JPEG, ZIP multi-fichiers, outil `generate_image` avec preset.
- Tests Vitest : catalogue, store Galerie (sélection, favoris, persistance,
  personnalisé), file client (ordre, annulation, interrupted),
  enrichissement prompt, détail métadonnées, guides et nommage export.
- E2E Playwright `gallery.spec.ts` : choix preset, génération mockée,
  déclinaison 2 presets (dériver + régénérer), exports PNG et ZIP.
- Audits : `pnpm audit --prod --audit-level=high` OK, `cargo audit` aucune
  vulnérabilité (2 avertissements `unmaintained` : `chrono`, `ttf-parser`),
  `cargo deny check` vert.

### Assets
- `glm-desktop-2.15.0-1-x86_64.pkg.tar.zst` (20 657 837 octets, SHA256
  `8654d55937241e665f4e9214c0497adfecaa5f0b3c8f71372bf7bac02bc9ec5d`) ;
- `GLM-Desktop_2.15.0_amd64.AppImage` (119 056 888 octets, SHA256
  `78b2ad56e4ac480b3bba8f7b04c048243be65ab95abf42e2a24feb9bcd879af2`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1155`).

### Installation
- `pkexec pacman -U` OK : `pacman -Q glm-desktop` = `2.15.0-1`,
  `glm --version` = `glm 2.15.0`, `glm doctor` OK ; base réelle migrée
  v31 → v32 avec sauvegarde pré-migration (`glm-pre-migration-v31-*.db`) ;
  démarrage installé sur base isolée `GLM_STARTUP_MS=541` (RSS 585 Mio,
  PSS 298 Mio).
- Release GitHub : `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.0`
  (commit `806f289`, tag signé GPG `v2.15.0`, 7 assets).

## [2.14.1] — 2026-12-17

### Ajouté
- **Provider d'images OpenRouter** : nouveau provider cloud opt-in
  (`images.provider=openrouter`) utilisant la clé du provider OpenRouter du
  trousseau et l'API Images dédiée (`GET /api/v1/images/models`,
  `POST /api/v1/images`) avec les modèles d'image disponibles
  (`google/gemini-nano-banana-3` par défaut), dimensions/ratio/résolution
  négociés selon les capacités du modèle.
- **Découverte dynamique des providers et modèles d'images** : commande Tauri
  `images_models` et sélection dans Réglages → Images (bouton Actualiser,
  compteur de modèles, erreurs explicites) — checkpoints ComfyUI
  (`/object_info/CheckpointLoaderSimple`), modèles A1111
  (`/sdapi/v1/sd-models`), modèles OpenAI (`/v1/models` filtrés image),
  modèles Imagen Gemini (`/v1beta/models`) et 69 modèles OpenRouter.
- **Sélection fiable du provider cloud** : OpenRouter privilégie le provider
  `openrouter` (et non DeepSeek/le premier provider OpenAI-compatible) ;
  l'écran de réglages présélectionne le provider compatible avec clé et
  filtre les listes selon le provider d'images ; la galerie reconnaît les
  images `openrouter`.
- **Normalisation PNG** : les réponses JPEG/WebP/GIF (notamment OpenRouter)
  sont décodées et converties en PNG avant stockage dans la galerie.

### Vérifié
- `pnpm check` vert : **279 tests Vitest / 63 fichiers**, **623 tests Rust
  passés / 24 ignorés**, **37 tests E2E**, axe-core **0 violation** sur 14
  vues, `cargo fmt --check` et clippy `--workspace --all-targets -D warnings`.
- Tests Rust : découverte des modèles pour les 5 providers (mocks HTTP),
  sélection OpenRouter vs DeepSeek, génération OpenRouter avec conversion
  JPEG → PNG, normalisation des erreurs.
- Tests Vitest : sélection OpenRouter, chargement dynamique des modèles,
  opt-in cloud et galerie.
- Validation réelle OpenRouter : 69 modèles d'image listés, génération
  réelle 1024×1024 PNG via `images::generate_bytes`.
- Audits : `pnpm audit --prod --audit-level=high` OK, `cargo audit` aucune
  vulnérabilité (2 avertissements `unmaintained` : `chrono`, `ttf-parser`),
  `cargo deny check` vert.

### Assets
- `glm-desktop-2.14.1-1-x86_64.pkg.tar.zst` (20 463 857 octets, SHA256
  `3e31c6a4f8f3bc2a105de8d6147eb2a4eb228bf2671256f7d68dda14a214ff65`) ;
- `GLM-Desktop_2.14.1_amd64.AppImage` (118 901 240 octets, SHA256
  `1a251668e3c9a6e04678cf08832350d106af0faa68bd36f8e7e4ea61b025b7ec`) ;
- `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=580`).

## [2.14.0] — 2026-12-17

### Ajouté
- **Capacités agent YouTube & Studio vidéo, zéro UI (T8.1–T8.11)** : aucune
  nouvelle vue, aucun composant, aucun réglage UI, aucune clé i18n dans
  `apps/desktop/src/` ; pilotage par conversation, CLI `glm` et `glm doctor`.
- **Crate `glm-youtube` (T8.1)** : client Data API v3 typé (chaîne, vidéos,
  recherche, playlists, commentaires, sous-titres, Analytics v2), upload
  resumable par chunks 8 Mio avec pause/reprise via URL `location`, retry
  429/5xx avec `Retry-After`, compteur de quota local avec coûts officiels
  (10 000 u/j, buckets séparés 100 appels/j pour `search.list` et
  `videos.insert`), avertissement à 80 % et refus au-delà, limites
  configurables sans UI (`youtube.quota.*`).
- **OAuth2 Desktop et CLI YouTube (T8.2)** : flux loopback + PKCE, scopes
  `youtube.upload`, `youtube.force-ssl`, `yt-analytics.readonly` (jamais
  monétaire), client OAuth + refresh/access tokens exclusivement dans le
  Secret Service, métadonnées non secrètes en SQLite, commandes
  `glm youtube login --client <json>|status|logout`, lignes YouTube et Studio
  dans `glm doctor`.
- **Schéma SQLite v31 (T8.3)** : migration idempotente avec sauvegarde
  pré-migration ajoutant `youtube_accounts`, `youtube_quota_usage`,
  `studio_jobs`, `studio_assets` ; fixture legacy v24 migrée jusqu'à v31.
- **Serveur MCP `glm-youtube` (T8.4)** : `glm mcp serve-youtube` (stdio,
  protocole 2025-06-18) avec 15 outils (chaîne, vidéos, recherche, upload
  non bloquant + statut, mise à jour, miniature, playlists, commentaires,
  modération + suppression, Analytics, sous-titres), garde de publication
  `public`/`publish_at` exigeant `confirmed_by_user=true`, défaut privé,
  enregistré activé par défaut dans `mcp_servers`.
- **Compétence `youtube-manager` (T8.5)** : workflow métier complet
  (connexion Google Cloud, métadonnées SEO, publication pas-à-pas,
  planification RFC 3339, playlists, commentaires, rapport hebdo Analytics,
  tableau des coûts de quota, erreurs `quotaExceeded`/`invalid_grant`).
- **Crate `glm-studio` (T8.6)** : storyboard JSON strict avec liste d'erreurs,
  slides SVG 1920×1080 rendues par `rsvg-convert`, montage `ffmpeg` (zoompan
  Ken Burns, transitions `xfade`, sous-titres burn-in, mixage voix + musique
  fournie avec ducking `sidechaincompress`, H.264/AAC 1080p `+faststart`),
  miniature 1280×720, contrôle qualité `ffprobe`, jobs persistés en
  arrière-plan avec progression, annulation, reprise `interrupted` et
  relance ; exemple canonique `docs/STORYBOARD.md`.
- **Voix off et sous-titres (T8.7)** : détection Piper (stack voix locale,
  export WAV) puis `edge-tts` optionnel, un audio par scène, durée mesurée
  par `ffprobe` qui recalcule la timeline, SRT global calé sur les durées
  réelles, moteur actif affiché par `glm doctor`.
- **Serveur MCP `glm-studio` et compétence `video-producer` (T8.8)** :
  `glm mcp serve-studio` avec `studio_create_video`,
  `studio_job_status` (images d'outil miniature + 3 frames),
  `studio_list_jobs`, `studio_cancel_job`, `studio_render_thumbnail`, aucun
  outil bloquant ; compétence builtin de cadrage, script, storyboard, visuels,
  suivi de job, contrôle qualité et proposition de publication privée
  (total 26 compétences intégrées).
- **Plugins de capacité déclaratifs (T8.9)** : crate `glm-plugins`, manifeste
  `plugin.json` strict (`permissions`, `skills`, `mcp_servers`, `bin`),
  validation des collisions et permissions, skills enregistrés avec origine
  plugin, serveurs MCP avec `bin/` dans le `PATH`, aucun code exécuté au
  chargement ; CLI `glm plugins list|check|install|remove`,
  `docs/PLUGIN_GUIDE.md`, exemple fonctionnel `examples/plugin-hello`.
- **Validation réelle (T8.10)** : connexion OAuth réelle sur la chaîne
  Action Azero, upload privé réel `RjgXZ0uaKXU` (vidéo Studio 12,14 s),
  miniature, playlist privée `PLUTjgMeWJmn8`, planification `publishAt`
  J+1 puis remise en privé, rapport Analytics 28 jours, rendu réel Piper de
  67,07 s en 1920×1080 H.264/AAC contrôlé visuellement (correction
  sous-titres/frames), outil `youtube_delete_comment` ajouté, limitation
  commentaires du compte documentée, `glm doctor` v31 avec sauvegarde
  pré-migration, `glm plugins list` et absence totale de diff UI.
- **Documentation (T8.11)** : README (section capacités agent, prérequis,
  compteurs), `docs/ARCHITECTURE.md`, `docs/STORYBOARD.md`,
  `docs/PLUGIN_GUIDE.md`, `docs/SESSION_STATE.md`.

### Dépendances système
- `ffmpeg` / `ffprobe` : encodage vidéo, mixage audio, mesure des durées et
  contrôle qualité du Studio (déjà présent sur la machine de validation).
- `librsvg` (`rsvg-convert`) : rendu PNG des slides SVG et miniatures.
- TTS : la voix Piper locale de l'application (`piper` + `.onnx`) est
  réutilisée ; `edge-tts` reste un repli optionnel.
- Ajoutées au `PKGBUILD` (`depends`) pour le paquet Arch 2.14.0.

### Vérifications
- `pnpm check` vert : **278 tests Vitest / 63 fichiers**, **618 tests Rust
  passés / 24 ignorés**, **37 tests E2E**, axe-core **0 violation** sur 14
  vues, `cargo fmt --check` et clippy `--workspace --all-targets -D warnings`.
- Test T6.1 `semantic_recall_merges_fts_and_vectors_with_rrf_order` stabilisé
  (vecteur non colinéaire et tri FTS déterministe `bm25, rowid`).
- Audits : `pnpm audit --prod --audit-level=high` OK ; `cargo audit` aucune
  vulnérabilité (2 avertissements `unmaintained` sans correctif : `chrono`,
  `ttf-parser`) ; `cargo deny check` vert (advisories, bans, licenses,
  sources).
- Assets : `glm-desktop-2.14.0-1-x86_64.pkg.tar.zst` (20 021 476 octets,
  SHA256 `ea7a024cc125eac899e73ea2965d4e96e8ff4929b92eed79016f97e9ea50e52a`),
  `GLM-Desktop_2.14.0_amd64.AppImage` (118 499 832 octets, SHA256
  `377b37907dec2eda9dee10ba3cc30ba90be7cb5732fed18a7dcfe34ab3c6ac2f`),
  `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=545`).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.14.0-1`, `glm --version` = `glm 2.14.0`, `glm doctor` OK (YouTube
  Action Azero connecté, Studio ffmpeg/rsvg/Piper, schéma SQLite v31),
  `glm plugins list` OK, démarrage installé sur base isolée
  `GLM_STARTUP_MS=494` ; `PKGBUILD` ajoute `ffmpeg` et `librsvg` aux
  dépendances.

### Notes
- Aucune nouvelle dépendance UI, aucun changement sous `apps/desktop/src/`.
- Validation réelle YouTube exécutée sur la chaîne Action Azero (upload privé,
  miniature, playlist, planification, Analytics, chaîne complète Studio →
  YouTube) ; seuls les commentaires réels restent bloqués par la restriction
  du compte (« Ce compte n'est pas autorisé à créer des commentaires ») et
  sont couverts par les tests mockés.

## [2.13.0] — 2026-12-17

### Ajouté
- **Mémoire vectorielle (T6.1)** : embeddings asynchrones par souvenir
  utilisateur (v30, cache scopé provider/modèle), rappel hybride cosinus
  (seuil configurable, défaut 0,35) + FTS5 fusionnés en RRF, réglage
  `memory.semanticRecall`, chips des souvenirs injectés au-dessus du composer,
  compteur d'index dans `glm doctor`.
- **Défense anti prompt-injection (T6.2)** : module `glm-tools::injection`
  (heuristiques fr/en, sévérité, 23 échantillons + faux positifs), contenus
  externes encapsulés comme non fiables, marquage des `tool_calls`
  (`injection_severity`/`injection_excerpt`), bannière repliable, politique
  `security.injectionPolicy` (`log` par défaut, `strict` avec approbation
  explicite du prochain outil d'écriture).
- **Adaptateurs (T6.3)** : 23 adaptateurs intégrés tous routables (nouveaux
  modes d'injection config 0600 sans secret en clair), Amazon Q retiré au
  profit de Kiro, sonde réelle `glm doctor agents --deep` avec statut
  persistant sans secret, badges Routable / Validé (sonde) / Non testé et
  filtre dans la galerie, `docs/ADAPTERS.md` généré depuis le registre.
- **Coûts (T6.4)** : agrégats SQL 30 jours jour × provider × modèle, commande
  `cost_report`, vue Coûts (barres Chart.js, tableau, répartition chat/flotte/
  sous-agents), budgets mensuels par provider, bannière Topbar et toast à 80 %
  / dépassement, total du mois dans `glm doctor`.
- **Replan adaptatif (T6.5)** : après l'échec d'une tâche avec dépendantes, un
  seul replan du sous-DAG restant (`fleet.autoReplan`, historique persistant
  `fleet_replans`, badge « Replanifié » et historique dans FleetView).
- **Revue LLM avant merge (T6.6)** : constats JSON bloquants/non-bloquants
  persistés sur la proposition, section repliable dans MergeDialog, revue
  toujours fail-open et jamais bloquante.
- **Fiabilité par adaptateur (T6.7)** : agrégats 30 jours par agent (succès,
  durée moyenne, coût), mini-stats sur les cartes, chip « Recommandé » dans la
  mission si au moins 5 runs d'historique.
- **Auto-RAG en conversation (T6.8)** : réglage `documents.autoRag` désactivé
  par défaut, recherche silencieuse top-3 avec seuil de score, bloc contexte
  non fiable, sources affichées sous la réponse, toggle Réglages et icône
  rapide dans le Composer.

### Vérifications
- `pnpm check` vert : **278 tests Vitest / 63 fichiers**, Rust **550 passés /
  24 ignorés**, **37 tests E2E**, axe-core **0 violation** sur 14 vues, fmt et
  clippy `-D warnings`.
- Migration v30 idempotente avec sauvegarde pré-migration, test de restauration
  legacy v24 toujours vert (`schema_version = 30`).
- Audits : `pnpm audit --prod --audit-level=high` OK ; `cargo audit` aucune
  vulnérabilité (2 avertissements `unmaintained` sans correctif : `chrono`,
  `ttf-parser`) ; `cargo deny check` vert (advisories, bans, licenses,
  sources).
- Assets : `glm-desktop-2.13.0-1-x86_64.pkg.tar.zst` (19 472 524 octets,
  SHA256 `e147ea5292da94c81496ec262065289cd27e430eaa7f6d778518c5a11adde7ef`),
  `GLM-Desktop_2.13.0_amd64.AppImage` (118 446 584 octets, SHA256
  `a21f5f92aa1dd5eee93b85554248274abb1669cbce3d2ddab879b469eb923dc3`),
  `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=604`).
- Installation locale : `pkexec pacman -U` OK, `glm --version` = `glm 2.13.0`,
  `glm doctor` OK (schéma SQLite v30, 28/28 souvenirs indexés), démarrage
  installé sur base isolée `GLM_STARTUP_MS=514`.

## [2.12.2] — 2026-12-17

### Corrigé
- **Champs de formulaire de la modale « Nouvelle mission »** : les styles
  partagés `.field`, `.field-hint` et `input`/`select`/`textarea` étaient dans
  `bots.css`, chargé en lazy par la Botothèque ; la zone de texte de mission
  s'affichait donc avec les styles bruts du navigateur. Ils sont déplacés
  dans `app.css` (chargé au boot) avec un test de régression.

### Vérifications
- `pnpm check` vert : **263 tests Vitest / 58 fichiers**, Rust **515 passés /
  23 ignorés**, `cargo fmt --check`, clippy `-D warnings`, **36 tests E2E**,
  axe-core 0 violation.
- Assets : `glm-desktop-2.12.2-1-x86_64.pkg.tar.zst` (19 237 029 octets,
  SHA256 `996b44f609cf9bbe5c09f70b69a0ed89cc9da31bcc5cdc472d54dc8db1239112`),
  `GLM-Desktop_2.12.2_amd64.AppImage` (118 290 936 octets, SHA256
  `65d1f2a1becad36e64fe8afb127d802131b580d0ff23f44e104608def863f178`),
  `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées.

## [2.12.1] — 2026-12-17

### Corrigé
- **Bouton Conversation de la topbar** : les styles `.voice-badge` et
  `@keyframes voice-pulse` étaient dans `conversation.css`, chargé en lazy
  uniquement en ouvrant la vue Conversation ; avant cela le bouton
  s'affichait sans pilule ni espacement. Ils sont déplacés dans `app.css`
  (chargé au boot) avec un test de régression.

### Vérifications
- `pnpm check` vert : **262 tests Vitest / 58 fichiers**, Rust **515 passés /
  23 ignorés**, `cargo fmt --check`, clippy `-D warnings`, **36 tests E2E**,
  axe-core 0 violation.
- Assets : `glm-desktop-2.12.1-1-x86_64.pkg.tar.zst` (19 239 062 octets,
  SHA256 `70cd6fbad39ad7def80d9d51e705706808cb284b030d38c328769ba1cc00cb35`),
  `GLM-Desktop_2.12.1_amd64.AppImage` (118 299 128 octets, SHA256
  `1cb3eea17aa2e781dad190ada09de2bd83b2cd7e1d8174a236be27a26976cc5c`),
  `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées.

## [2.12.0] — 2026-12-17

### Sécurité
- `run_command` sandboxé par défaut via bwrap (réseau coupé, tmpfs `/tmp`,
  racine = dossier de travail) ; `unsandboxed` exige une approbation
  persistante explicite et est journalisé `privileged` (T1.1).
- Classification structurée des commandes (interpréteurs à script non lu,
  base64, sous-shells, `eval`/`source`) avec escalade `Write` minimale et
  affichage classe + raison dans la modale d'approbation (T1.2).

### Agentique
- Orchestrateur de flotte : planificateur LLM JSON strict + DAG `fleet_tasks`
  (migration v25), contexte des dépendances, relance isolée, fallback
  broadcast, graphe de tâches dans la flotte (T2.1).
- RAG : embeddings réels Ollama `/api/embed` → OpenAI-compatible → repli local,
  cache scopé provider/modèle/dim (v26), réindexation automatique débouncée,
  modèle actif dans `glm doctor` (T2.2).
- Sous-agents persistés `subagent_runs` (v27), reprise `interrupted` avec
  journal, injection du rapport final dans la boucle parente (T2.3).
- Résilience : backoff exponentiel 200→1600 ms, classification d'erreurs
  (429/Retry-After, réseau, timeout, modèle, 4xx), `tool_calls.error_class`
  (v28), re-prompt correctif unique des sous-agents, reconnexion MCP avec
  backoff et logs stderr (T2.4).
- MCP : protocole 2025-06-18 (compat 2024-11-05), ping/requêtes serveur,
  resources/prompts (`glm_prompt_list`, `glm_resource_read`), health-check
  30 s (T2.5).
- Contexte : estimation de tokens multilingue, marge par provider, résumé
  glissant `session_summaries` (v29) affiché replié dans le chat (T2.6).

### Interface
- Computer Use Wayland (`screenshot`/grim, `cursor_move`/`click`/wlrctl,
  `type_text`/wtype) désactivé par défaut, portée d'approbation `computer`,
  réglage dédié et capture inline dans le chat ; `docs/COMPUTER_USE.md`
  (T3.1).
- Recherche hybride FTS5 + RRF câblée dans la sidebar (debounce 200 ms,
  réponses obsolètes ignorées, extraits surlignés) (T3.2).
- Commandes mortes câblées : suppression MCP, restauration d'une compétence
  intégrée, actualisation d'un run de flotte ; les autres documentées comme
  réservées CLI/serveur dans `docs/ARCHITECTURE.md` (T3.3).

### Qualité et performance
- Lint réel : ESLint 9 (presets `typescript-eslint` strict,
  `react-hooks`, `jsx-a11y`), Prettier et `pnpm lint:fix` ; les violations
  existantes sont corrigées (accessibilité des fonds de modale, assertions
  non nulles, hooks, dépendances d'effets) et `pnpm lint` est exécuté par
  `pnpm check` et la CI GitHub (T4.1).
- Audit axe-core étendu aux 9 vues secondaires (Botothèque, MCP, Compétences,
  Flotte, Documents, Galerie, Studio, Automatisations, Conversation) ;
  l'arbre Studio vide n'expose plus un rôle `tree` sans enfant valide (T4.2).
- Performance frontend : `SettingsView.tsx` réduit à une coque (navigation,
  dialogues) avec sections et éditeur de provider chargés à la demande ;
  listes virtualisées au-delà de 100 items dans Documents, Galerie et le flux
  d'événements des Connexions ; `chat.css` découpé en feuilles par vue
  importées par les composants lazy (le bundle CSS initial passe de ~9 400
  lignes monolithiques à 3 347 lignes + chunks de vue séparés) (T4.3).
- Suppression du crate `glm-avatars` (7 lignes inutilisées) : le rendu Dot
  est entièrement porté par l'UI TypeScript (`apps/desktop/src/lib/dot.ts`,
  `DotAvatar.tsx`) ; workspace Rust à 10 crates (T4.4).
- Documentation remise à jour : D004 (~1 580 clés i18n par langue),
  `docs/MIGRATION_V20.md` archivé (schéma courant v29), compteurs adaptateurs
  harmonisés (24 déclarés / 12 routables / 7 validés), README (T4.5).
- **Release 2.12.0** : versions alignées dans le workspace Cargo/lock,
  package.json, tauri.conf.json, PKGBUILD, packaging et README ; `glm
  --version` = `glm 2.12.0` (T5.1).
- **Packaging Computer Use** : `wtype` (dépôt `extra`) et `wlrctl` (AUR)
  ajoutés aux `optdepends` du PKGBUILD et aux prérequis README, OMARCHY et
  COMPUTER_USE ; paquet Arch reconstruit avec `makepkg -f --nodeps` (T5.2).
- **Validations réelles** : sandbox `run_command` (réseau coupé, `~/.ssh`
  bloqué, `unsandboxed` refusé sans approbation persistante puis exécuté et
  journalisé `privileged`), flotte DAG à deux tâches `opencode` réelles sur
  Ollama local (injection résumé/diff, relance isolée, merge `--3way` avec
  tests verts), RAG PDF réel avec `nomic-embed-text` (cosinus 0,64, recherche
  vectorielle, réindexation automatique), Computer Use Wayland (capture
  inline, `click`/`type_text` sous approbation, erreur propre X11/XWayland),
  restauration d'un bundle v24 exporté par l'ancienne release vers le schéma
  v29 avec compteurs vérifiés (T5.3).
- **Correctif Computer Use** : `assetProtocol` autorise
  `screenshots/**` pour l'affichage inline des captures ; test d'erreur
  Wayland/X11 avant lancement (T5.3).
- **Compatibilité sauvegardes** : fixture `legacy-v24.glmbackup` (sans secret)
  et test Rust de restauration `Overwrite` → migration v29, compteurs et
  sauvegarde pré-restauration vérifiés (T5.4).

### Vérifications de release

- `pnpm check` vert : **261 tests Vitest / 58 fichiers**, workspace Rust
  **515 passés / 23 ignorés**, `cargo fmt --check`, clippy `-D warnings`,
  **36 tests E2E / 10 fichiers**, axe-core **0 violation sur 13 vues**.
- `glm --version` → `glm 2.12.0` ; `glm doctor` → diagnostic OK avec
  `Embeddings ✓ ollama · nomic-embed-text`.
- Assets : `glm-desktop-2.12.0-1-x86_64.pkg.tar.zst` (19 238 429 octets,
  SHA256 `d73c7bf478577ebca429691b4d2c1f74ebbece0dff178735449b08c4a7258d2e`),
  `GLM-Desktop_2.12.0_amd64.AppImage` (118 295 032 octets, SHA256
  `9f445fff2cae7e11c4747b734c9c081999b08fbcc4585562e17d98ef3faa637c`),
  `SHA256SUMS`, signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  avec `GLM_STARTUP_MS=1219` sur base isolée.

## [2.11.3] — 2026-12-16

### Corrigé — parole animée des avatars pendant le travail de l'agent, sans zoom

- **Animation de parole rétablie** : quand un avatar `speaking` est affiché
  pendant que l'agent travaille (réponse en streaming), la bouche s'ouvre et se
  ferme via la classe `dots-talk` pilotée par l'ordonnanceur JS unique
  (`dotAnimation.ts`, bascule toutes les 160 ms, transition
  `transform 150 ms`), sans animation CSS infinie sur les groupes SVG.
- **Zoom avant/arrière supprimé** : les transformations `scale(...)` des états
  actifs `thinking`/`speaking` (`body.dots-tick`) sont retirées ; ils conservent
  leur léger déplacement (translation/rotation). L'avatar au repos reste sans
  zoom (pas de `dots-inhale`). Le clignement des yeux, `happy`, `error`, les
  transitions et le respect de `prefers-reduced-motion` / Apparence →
  Animations sont inchangés.
- Tests mis à jour : `dotAnimation.test.ts` vérifie l'ouverture/fermeture de la
  bouche (`dots-talk`), le clignement et l'absence de zoom ; `LayoutSpacing.test.ts`
  exige la règle de parole et interdit `scale(` sur les états actifs comme les
  animations SVG infinies.
- **Rotation des clés de signature** : nouvelles clés GPG
  `46FCE34AF0175C79A90B3D75821961D28AC97C4C` (ancienne clé publique conservée
  dans `packaging/glm-desktop-signing.asc` pour vérifier les releases ≤ 2.11.2)
  et Minisign `7FB346E3F413B8C1` (clé publique mise à jour dans `updater.rs`,
  clé privée stockée dans le Secret Service, signature de test mise à jour).
- **Vérifié** : `pnpm check` vert : **251 tests Vitest / 57 fichiers**,
  workspace Rust **478 passés / 23 ignorés**, fmt, clippy `-D warnings`,
  **27 tests E2E / 10 fichiers**, axe-core : 0 violation. Audits : `cargo audit`
  0 vulnérabilité (2 avertissements « unmaintained » tolérés : `chrono`,
  `ttf-parser`), `cargo deny check` OK, `pnpm audit --prod` sans vulnérabilité
  connue.
- **Build** : `glm-desktop-2.11.3-1-x86_64.pkg.tar.zst` (19 064 794 octets,
  SHA256 `d0140ce75b3c9f0703b0d864da4df8e1cd6a5d9461b0058aa8f2c3db8250ddfd`)
  et `GLM-Desktop_2.11.3_amd64.AppImage` (118 135 288 octets, SHA256
  `32f1ba1dcaadf44e3d9977e9035424ff28cc54e61f4cd0e29f1c1cdb08a1f854`),
  lancée sur cette machine (`GLM_STARTUP_MS=1776`, reste active, aucun crash) ;
  signatures `.asc` / `.minisig` et `SHA256SUMS` vérifiées.
- **Application installée** : `pkexec pacman -U` → `glm-desktop 2.11.3-1`,
  `glm --version` → `glm 2.11.3`. Bundle frontend `dist` : `dots-talk` présent
  (CSS + JS), `dots-inhale` absent. `pacman -Qkk glm-desktop` : 22 fichiers,
  0 fichier modifié. Lancement de `/usr/bin/glm-desktop` sur base neuve isolée :
  `GLM_STARTUP_MS=631`, CPU au repos `0,0 %` app / `0,7 %` WebKit, RSS 235 Mo
  / 284 Mo, aucun coredump ; AppImage lancée avec `GLM_STARTUP_MS=1776`.

## [2.11.2] — 2026-12-16

### Retiré — intégration ArtCraft supprimée (MCP générique conservé)

- Suppression complète de l'intégration ArtCraft ajoutée en 2.10–2.11 :
  modules Rust `glm-tools::artcraft` et `src-tauri/src/artcraft.rs`, commandes
  Tauri, outils `artcraft__*` et classification/approbations associées,
  garde-fou du serveur local, extension `McpClient::connect_in`/annotations,
  tables et méthodes de registre/artefacts, compteurs de sauvegarde associés.
- Suppression côté interface : `ArtCraftSettings`, `lib/artcraft.ts`, rangée
  d'accueil, section Réglages → ArtCraft, entrée de la palette, types IPC,
  i18n fr/en, styles CSS, mock E2E et spec `artcraft.spec.ts`.
- La palette Ctrl+K revient à **9 sources** (sessions, messages, documents,
  bots, compétences, connecteurs, automatisations, prompts, réglages) ;
  `docs/ARTCRAFT.md` et les captures ArtCraft sont retirées ; README, README
  GitHub, ARCHITECTURE, PERFORMANCE, SECURITY, CONTRIBUTING et template de
  fonctionnalité sont nettoyés. Le client MCP générique reste disponible pour
  connecter manuellement un serveur MCP (dont les CLI ArtCraft si besoin).
- **Migration SQLite v24** idempotente : nettoyage des tables
  `external_tools` / `artcraft_artifacts` et des réglages `artcraft.*`
  résiduels. Testée sur copie de la base réelle v23 : sauvegarde automatique
  pré-migration `glm-pre-migration-v23-*.db` (15 679 488 octets,
  `user_version=23`, tables préservées dans la sauvegarde), passage en v24,
  tables supprimées, sessions/messages conservés. Preuve round-trip backup sur
  copie réelle migrée v24 :
  `PREUVE backup reel: schema=v24 sessions=1 messages=0 bots=12 templates=10
  agents=0 docs=0 chunks=0 automations=0 prompts=0 settings=25 connections=11
  providers=5 images=0 memories=0 user_memories=135 runs=0 bundle=4130171
  octets restauration=overwrite compteurs_identiques=true
  pre_restore_integrite=ok`.
- **Vérifié** : `pnpm check` vert : **251 tests Vitest / 57 fichiers**,
  workspace Rust **478 passés / 23 ignorés**, fmt, clippy `-D warnings`,
  **27 tests E2E / 10 fichiers**, axe-core : 0 violation. Audits inchangés :
  `cargo audit` 0 vulnérabilité (2 avertissements « unmaintained » tolérés),
  `cargo deny check` OK, `pnpm audit --prod` sans vulnérabilité connue.
- **Build** : `glm-desktop-2.11.2-1-x86_64.pkg.tar.zst` (19 068 027 octets,
  SHA256 `ec50b5db57bd484280a7497b38dbf67d318e5b2edf1ca873209c138efbfe59e5`)
  et `GLM-Desktop_2.11.2_amd64.AppImage` (118 196 728 octets, SHA256
  `46081f7a3c97a84231b29599d96d30c6bb019ad071b4d910ebed25cbdcdf80c2`),
  lancée sur cette machine (`GLM_STARTUP_MS=1012`, aucun crash) ; signatures
  `.asc` / `.minisig` et `SHA256SUMS` vérifiées.
- **Application installée** : `pkexec pacman -U` → `glm-desktop 2.11.2-1`,
  `glm --version` → `glm 2.11.2`. Bundle frontend `dist` : **0 occurrence**
  `artcraft`. Lancement de `/usr/bin/glm-desktop` sur copie de la base réelle
  v23 : sauvegarde pré-migration `glm-pre-migration-v23-1797449248346.db`
  (15 679 488 octets), migration v24, tables `external_tools` et
  `artcraft_artifacts` supprimées, session conservée, CPU au repos `0,1 %` app
  / `0,1 %` WebKit (RSS 236 Mo / 274 Mo), aucun coredump ; redémarrage à chaud
  `GLM_STARTUP_MS=440`.

## [2.11.1] — 2026-12-16

### Corrigé — avatar Dot sans zoom de respiration au repos

- Suppression **uniquement** de l'animation de zoom avant/arrière (respiration)
  de l'avatar au repos : la règle `.dot--idle` transformée par
  `body.dots-inhale` et l'intervalle de respiration de `dotAnimation.ts` sont
  retirés. Le clignement des yeux (`dots-blink`), les états actifs
  `thinking`/`speaking` (`dots-tick`), les animations `happy`/`error`, les
  transitions et le respect de `prefers-reduced-motion` / Apparence →
  Animations restent inchangés.
- Tests mis à jour : `dotAnimation.test.ts` vérifie l'absence de respiration
  et conserve clignement + états actifs ; `LayoutSpacing.test.ts` interdit la
  règle de zoom `.dot--idle` / `dots-inhale` et garde les contrôles
  anti-animation SVG infinie.
- **Vérifié** : `pnpm check` vert (253 tests Vitest / 58 fichiers, 487 tests
  Rust passés / 23 ignorés, 30 E2E / 11 fichiers), audits inchangés
  (`cargo audit` 0 vulnérabilité / 2 avertissements « unmaintained » tolérés,
  `cargo deny check` OK, `pnpm audit --prod` sans vulnérabilité connue).
- **Build** : `glm-desktop-2.11.1-1-x86_64.pkg.tar.zst` (19 196 379 octets,
  SHA256 `e5edcef0390e3416aed432e26e926f4d57302f0a9b1dcb980b25c12dd3b37869`)
  et `GLM-Desktop_2.11.1_amd64.AppImage` (118 323 704 octets, SHA256
  `6999d72c8d04af6d9057b4ce761b37a81c31b87e462d56633fb91d38101b8961`),
  lancée sur cette machine (`GLM_STARTUP_MS=1082`, aucun crash) ; signatures
  `.asc` / `.minisig` et `SHA256SUMS` vérifiées.
- **Application installée** : `pkexec pacman -U` → `glm-desktop 2.11.1-1`,
  `glm --version` → `glm 2.11.1`. Build frontend vérifié : `dots-inhale` et
  `.dot--idle` absents du bundle `dist`, `dots-blink` et `dots-tick` toujours
  présents. Lancement de `/usr/bin/glm-desktop` sur copie de la base réelle :
  `GLM_STARTUP_MS=470`, CPU au repos `0,0 %` app / `0,0 %` WebKit, RSS 247 Mo
  / 288 Mo, aucun coredump.

## [2.11.0] — 2026-12-16

### Consolidé — gouvernance, données, palette, accessibilité et E2E

- **Gouvernance** : `SECURITY.md` réécrit en anglais (versions supportées,
  signalement privé GitHub Security Advisories + contact PGP, délais 72 h /
  7 jours, périmètre desktop/serveur local/CLI/connecteurs/ArtCraft/updater,
  hors périmètre explicite) ; `CONTRIBUTING.md` complété (setup, Conventional
  Commits, SemVer, i18n, `pnpm check`, guides « ajouter un connecteur /
  adaptateur / bot / outil ArtCraft », process de release complet) ;
  `bug_report.yml` exige désormais le diagnostic **complet `glm doctor`**
  (expurgé) et `feature_request.yml` couvre le domaine ArtCraft.
- **Données** : `DataCounts` et `ConflictCounts` incluent `externalTools` et
  `artcraftArtifacts` (compteurs, conflits, manifeste, dry-run, `countsMatch`
  et Doctor Données) sans nouvelle migration (schéma v23 conservé). Tests
  ajoutés : bundle avec/sans secrets (helper déterministe sans trousseau réel,
  `secrets.json` uniquement si opt-in, restauration filtrée : comptes connus
  acceptés, `signing/*` refusé, inconnus ignorés), conflits réels sur
  `external_tools` et `artcraft_artifacts` avec fusion sans écrasement et
  écrasement vérifié, compteurs ArtCraft dans `SettingsData` et
  `DoctorDialog`.
- **Preuve round-trip base réelle** : `manual_backup_real_db_proof` rejoué sur
  copie cohérente de la base réelle v23 (1 session, 27 messages, 12 bots,
  18 outils ArtCraft, 1 artefact de preuve) :
  `PREUVE backup reel: schema=v23 sessions=1 messages=27 bots=12
  templates=10 agents=0 docs=0 chunks=0 automations=0 prompts=0 settings=25
  connections=11 providers=5 images=0 memories=0 user_memories=88 runs=0
  external_tools=18 artcraft_artifacts=1 bundle=3668057 octets
  restauration=overwrite compteurs_identiques=true pre_restore_integrite=ok`.
- **Palette Ctrl+K : 10 sources** — ajout du groupe `artcraft` (apps du
  registre `external_tools` + artefacts récents `artcraft_artifacts`, tables
  v23 existantes, **aucun nouvel index**) : lancement direct d'une app via
  `artcraft_open`, ouverture d'un artefact via `artcraft_artifact_open`, repli
  sur Réglages → ArtCraft pour une app manquante. i18n fr/en
  (`palette.group.artcraft`), clavier inchangé (flèches, Home/End, Entrée,
  Échap, focus piégé), tests Rust 10 groupes + recherche ArtCraft +
  `took_ms < 100`, E2E `palette.spec.ts` 10 groupes + lancement app/artefact.
- **Accessibilité et clavier** : utilitaire `lib/focusTrap.ts` appliqué aux
  modales (`ConfirmDialog`, `DoctorDialog`, `ApprovalDialog`, `Palette`) avec
  Tab/Shift+Tab cyclique et retour du focus au déclencheur ; `Palette` sans
  `autoFocus` pour préserver le focus précédent. `accessibility.spec.ts`
  imprime le résumé axe-core : **0 violation** sur accueil, chat, connexions et
  réglages ; tests clavier étendus (Doctor, confirmation, palette).
- **E2E renforcés** (30 tests / 11 fichiers, tous locaux et déterministes) :
  - `chat.spec.ts` : conversation streaming complète contre un mini-serveur
    HTTP mock OpenAI-compatible local (SSE), session créée et conservée avec
    titre, message assistant et tokens ;
  - `connection.spec.ts` : cycle de vie connecté → 401 → réessayer →
    déconnecté avec journal visible dans la configuration et événement dans le
    flux ;
  - `backup.spec.ts` : round-trip stateful export → dry-run → restauration →
    compteurs ArtCraft vérifiés dans Doctor Données ;
  - `palette.spec.ts` : 10 groupes + lancement app/artefact ArtCraft ;
  - `accessibility.spec.ts` : 6 tests dont 4 vues axe-core et clavier modales
    + palette.
- **Documentation et distribution** : README v2.11.0 (canaux réels paquet
  Arch local + AppImage uniquement, section « Vérifier les téléchargements »
  avec commandes GPG actualisées, palette 10 sources), `ARCHITECTURE.md`
  (section ArtCraft, migration v23, palette 10 sources, compteurs backup),
  `ARTCRAFT.md`, `PERFORMANCE.md` actualisé après installation,
  `RELEASE.md` et `packaging/README.md` nettoyés. La recette de dépôt
  alternatif et toutes ses mentions ont été supprimées du dépôt ; aucune
  mention de canaux de distribution non pris en charge dans la documentation
  courante.

### Vérifié

- **`pnpm check` vert** : **253 tests Vitest / 58 fichiers**, workspace Rust
  **487 passés / 23 ignorés**, `cargo fmt --check`, clippy
  `--workspace --all-targets -D warnings`, **30 tests E2E / 11 fichiers**,
  rapports axe : `accueil=0 violation`, `chat=0 violation`,
  `connexions=0 violation`, `réglages=0 violation`.
- **Preuves data** : `cargo test -p glm-desktop backups::tests` (4 tests,
  secrets/conflits/3 modes/corruption) ; preuve réelle ci-dessus.
- **Audits** : `cargo audit` 0 vulnérabilité (2 avertissements
  « unmaintained » tolérés : `chrono` RUSTSEC-2026-0543, `ttf-parser`
  RUSTSEC-2026-0192), `cargo deny check` OK, `pnpm audit --prod` sans
  vulnérabilité connue.
- **Build** : `makepkg -f --nodeps` et
  `pnpm tauri build --bundles appimage` produisent :
  - `glm-desktop-2.11.0-1-x86_64.pkg.tar.zst` (19 197 943 octets, SHA256
    `96c0471118cb4c04245af1a72ef597070e952a229115c33befda56b29f5996e6`) ;
  - `GLM-Desktop_2.11.0_amd64.AppImage` (118 315 512 octets, SHA256
    `eaf091d22c550b7e620e02f44887887dd21263a3c2ddb3bb422c6ef17ec44f7f`),
    lancée sur cette machine (`timeout 10` → reste active, aucun crash,
    `GLM_STARTUP_MS=1102`) ;
  - signatures `.asc` et `.minisig` vérifiées (`gpg --verify`, `sha256sum -c`).
- **Application installée** : `pkexec pacman -U` → `glm-desktop 2.11.0-1`,
  `glm --version` → `glm 2.11.0`. Lancement de `/usr/bin/glm-desktop` sur une
  copie de la base réelle v23 : `GLM_STARTUP_MS=510`, **18 entrées**
  `external_tools` (17 installées + ArtCraft Studio non détectée), **17 apps
  avec cache MCP**, CPU au repos `glm-desktop 0,1 %` /
  `WebKitWebProcess 0,1 %` (RSS 232 Mo / 390 Mo), aucun coredump ; mesures
  reportées dans `docs/PERFORMANCE.md`.

### Limites

- Les bundles contenant des secrets les stockent en clair dans le ZIP
  (avertissement et confirmation explicites) ; ils ne sont pas chiffrés.
- Les tests E2E navigateur utilisent des mocks locaux (serveur SSE et état
  connecteurs inclus) ; les tests Rust couvrent le backend réel, la migration
  et le round-trip SQLite.
- **ArtCraft Studio** n'est pas installée sur cette machine (carte « non
  détectée » + guide, aucun outil simulé) ; le mode fenêtre live via
  `craft-ai-mcp` reste désactivé tant que le réglage Launcher n'est pas activé
  et confirmé.
- Les apps communautaires SolidCraft, MailCraft et NoteCraft restent hors
  périmètre des 17 apps ArtCraft.

## [2.10.0] — 2026-12-16

### Ajouté — intégration native de la suite ArtCraft (Jalon 1)

- **Détection et registre** : les **17 applications Crafting** installées sont
  détectées par leurs binaires natifs, CLI et fichiers `.desktop`
  (`ai.storyteller.*`), avec version réelle et sondage du serveur **MCP
  officiel** de chaque CLI (557 outils découverts au total : PhotoCraft 20,
  VectorCraft 34, FilmCraft 17, LightCraft 16, PdfCraft 217, EffectCraft 27,
  AniCraft 5, DesignCraft 26, FigCraft 25, TextureCraft 23, MaterialCraft 21,
  SoundCraft 17, WordCraft 19, DeckCraft 25, CADCraft 12, GridCraft 22,
  Craft Anything 31). Aucune interface d'automatisation absente : les 17 apps
  exposent un MCP stdio fonctionnel hors ligne.
- **Migration SQLite v23** idempotente : tables `external_tools` (chemin,
  version, interface, état, erreur, cache d'outils, dernier contrôle) et
  `artcraft_artifacts` (app, action, chemin, session, date). Testée sur une
  **copie de la base réelle v22** (1 session, 27 messages) : version passée à
  v23, sauvegarde automatique pré-migration créée
  (`backups/glm-pre-migration-v22-1797436082603.db`, 13 791 232 octets,
  `PRAGMA user_version=22`, mêmes compteurs) et vérifiée.
- **Réglages → ArtCraft** : grille de cartes des 17 apps (icône, nom, version,
  dot installée / non détectée / en cours, chemin, badges MCP et nombre
  d'outils, racines confinées), champs « dossier de la suite » et « dossier de
  travail des artefacts » configurables, actions **Ouvrir / Arrêter / Tester /
  Logs** (PID suivi, logs dans `logs/artcraft/<app>.log`), guide d'installation
  par app manquante, et **carte dédiée ArtCraft Studio « non détectée »** avec
  lien de téléchargement (aucun faux outil).
- **Accès rapide** : rangée ArtCraft sur l'accueil (lancement direct ou accès
  aux réglages) et section ArtCraft ajoutée à la palette Ctrl+K.
- **Pilotage agents** : chaque outil MCP découvert est exposé sous
  `artcraft__<app>__<outil>` avec son schéma JSON, classé
  **SAFE / WRITE / DESTRUCTIVE / PRIVILEGED** (annotations MCP + nom), soumis à
  l'allowlist des bots, à la liste noire prioritaire, aux budgets et au
  contrôle des références sensibles. **Approbation UI obligatoire à chaque
  appel** pour toute écriture/suppression/export, sans auto-approbation
  possible (ni mode confiance, ni approbation persistante) ; les outils
  `artcraft__*` sont bloqués côté serveur local OpenAI.
- **Artefacts** : instantané du dossier de travail avant/après chaque appel
  MCP pour enregistrer les fichiers créés/modifiés, décodage des images PNG
  inline dans `<workspace>/inline/`, provenance (app, outil, chemin, session)
  dans `artcraft_artifacts` et dans le résultat de conversation ; liste dans
  Réglages → ArtCraft et bouton « Ouvrir dans l'app » qui relance le binaire
  natif d'origine.
- **Documentation** : `docs/ARTCRAFT.md` (inventaire réel, tableau
  version/binaire/interface/mode/priorité, limites), README « Intégrations
  externes »/fonctionnalités, suppression de `packaging/nix`,
  `packaging/flathub`, `flake.nix`, `flake.lock` et des promesses Nix/Flatpak
  (distribution = paquet Arch local + AppImage ; dépôt alternatif non publié, décision
  explicite).

### Vérifié

- **Test réel par app** :
  `cargo test -p glm-desktop artcraft::tests::real_mcp_smoke_for_installed_apps -- --nocapture`
  → `17 app(s) ArtCraft testée(s) en réel via MCP.` et
  `557 outil(s) ArtCraft exposé(s) via 17 app(s) en cache.` Chaque app est
  pilotée par son serveur MCP officiel (documents/rendus/PDF/audio/etc.) et
  produit au moins un artefact non vide vérifié sur disque.
- **`pnpm check` vert** : **253 tests Vitest / 58 fichiers**, workspace Rust
  **485 passés / 23 ignorés**, `cargo fmt --check`, clippy
  `--workspace --all-targets -D warnings`, **25 tests E2E / 11 fichiers**
  (dont `e2e/artcraft.spec.ts` : détection mock, ouverture, pilotage,
  artefact, rangée d'accueil ; axe-core et layout 4 résolutions inchangés).
- **Audits** : `cargo audit` 0 vulnérabilité (2 avertissements « unmaintained »
  tolérés : `chrono` RUSTSEC-2026-0543, `ttf-parser` RUSTSEC-2026-0192),
  `cargo deny check` OK (advisories/bans/licenses/sources),
  `pnpm audit --prod` sans vulnérabilité connue.
- **Packaging** : `makepkg -f --nodeps` et
  `pnpm tauri build --bundles appimage` produisent les artefacts signés :
  - `glm-desktop-2.10.0-1-x86_64.pkg.tar.zst` (19 197 353 octets, SHA256
    `0fca1d2fcb572f2ae901f218bdd6b31f6dae237c1dc5c58bf9adc817aad0cc26`) ;
  - `GLM-Desktop_2.10.0_amd64.AppImage` (118 319 608 octets, SHA256
    `ac971871241938e94ad01e91c3f933aa2aa7eb8b4bc82b61d18e1ad4d9bae1de`),
    lancée sur cette machine (`timeout 10` → reste active, aucun crash) ;
  - signatures `.asc` et `.minisig` vérifiées (`gpg --verify`, `sha256sum -c`).
- **Application installée** : `pkexec pacman -U` → `glm-desktop 2.10.0-1`,
  `glm --version` → `glm 2.10.0`. Lancement de `/usr/bin/glm-desktop` sur une
  copie de la base réelle v22 : migration v23 + sauvegarde pré-migration
  (`13791232` octets, `user_version=22`), **18 entrées** `external_tools`
  (17 installées + ArtCraft Studio non détectée), **17 apps avec cache MCP**
  et **557 outils** ; CPU au repos `glm-desktop 0,0 %` /
  `WebKitWebProcess 0,0 %`, aucun coredump. L'archive du tag `v2.10.0` a pour
  SHA256 `c825aaab941a9e8fa76a959fbc79b9954f64d881c55f5617072c62822cd67c62`
  (recette dépôt alternatif locale mise à jour, aucune publication dépôt alternatif).

### Limites

- **ArtCraft Studio** n'est pas installée sur cette machine (téléchargement
  Linux officiel = Flatpak) : carte dédiée « non détectée » + guide, aucun
  outil MCP simulé. Procédure d'ajout dans `docs/ARTCRAFT.md`.
- Le mode « fenêtre live » via la passerelle `craft-ai-mcp` exige le réglage
  ArtCraft Launcher › Settings › AI agents (laissé désactivé) ; l'intégration
  passe par les serveurs MCP headless officiels de chaque app.
- Les apps communautaires (SolidCraft, MailCraft, NoteCraft) sont hors du
  périmètre des 17 apps ArtCraft.
- **dépôt alternatif** : aucune publication effectuée et aucune publication prévue
  (décision explicite) ; Nix et Flatpak/Flathub sont retirés et non pris en
  charge.

## [2.9.2] — 2026-12-16

### Rétabli — avatars Dot animés sans surcharge WebKit

- La suppression 2.9.1 des animations SVG infinies avait figé les avatars.
  Elles sont rétablies **sans** réintroduire le bug CPU : respiration
  (`dots-inhale`), clignement des yeux (`dots-blink`) et oscillation rapide
  des états `thinking`/`speaking` (`dots-tick`) sont désormais des
  **transitions HTML courtes** portées par l’enveloppe `.dot`, déclenchées
  par un ordonnanceur unique (`lib/dotAnimation.ts`) :
  - respiration : transition `transform` de 500 ms toutes les 4,5 s ;
  - clignement : 100 ms toutes les 5 s si un `.dot` est monté ;
  - états actifs : bascule toutes les 900 ms uniquement si un
    `.dot--thinking`/`.dot--speaking` existe ;
  - respect de `body.no-animations` (Apparence → Animations) et
    `prefers-reduced-motion` ; nettoyage des classes et intervalles au
    démontage.
- Aucune animation SVG interne ni animation CSS infinie sur `.dot` :
  `LayoutSpacing.test.ts` garde ce contrat, `dotAnimation.test.ts` vérifie
  l’ordonnanceur.
- **Vérifié** : sonde WebKitGTK sur le build : vide animé ~2,5 % CPU WebKit,
  conversation affichée ~9,5 % (contre ~45 % avec les animations SVG
  d’origine, et 0 % statique en 2.9.1) ; pas de gel ni de crash. Build
  release relancé sur copie de la base réelle (session 25 messages) pendant
  12 s : `glm-desktop` **5,7 % CPU / 239 Mo**, `WebKitWebProcess` **5,2 % CPU
  / 341 Mo** (total ~11 % d’un cœur contre ~75 % avant), aucun coredump.
- **Tests** : `pnpm check` vert : **251 tests Vitest / 57 fichiers**,
  workspace Rust, clippy `-D warnings`, **23 tests E2E / 10 fichiers**.

### Vérifié

- Paquet `glm-desktop-2.9.2-1-x86_64.pkg.tar.zst` (19 074 121 octets, SHA256
  `89d359c3be08309a08f78830534861851c2bd9c1b2329a7f9f8f871f2f778977`),
  AppImage `GLM-Desktop_2.9.2_amd64.AppImage` (118 192 632 octets, SHA256
  `af9160fad338409f2debf91c58a9912d6d2a6731afcd668e1f7146635a9f370b`),
  signatures `.asc`/`.minisig` et `SHA256SUMS` publiés ; paquet installé via
  `pkexec pacman -U`, `glm-desktop 2.9.2-1`, `glm --version` → `glm 2.9.2`.
- `cargo audit` 0 vulnérabilité, `cargo deny check` OK,
  `pnpm audit --prod` sans vulnérabilité connue.

### Limites

- Les transitions restent espacées (respiration toutes les 4,5 s) pour
  économiser WebKitGTK ; elles sont moins continues qu’un cycle CSS permanent.
- Le clignement n’est pas déclenché sur les avatars hors écran (seuls les
  avatars montés sont animés, ce qui est le comportement voulu).

## [2.9.1] — 2026-12-16

### Corrigé — gel/crash WebKitWebProcess (CPU 100 % au repos)

- **Diagnostic** : `coredumpctl info 32978` montrait `WebKitWebProcess`
  (SIGABRT, thread `WatchDogQueue`) avec le message GLib (symbolisé via
  debuginfod) : « WebProcess didn't exit as expected after the UI process
  connection was closed » ; l’unité applicative avait consommé **1 h 53 min
  de CPU en 53 min** (pic 1,9 Go). Reproduit en lançant l’application sur une
  copie de données vide ou la base réelle : `WebKitWebProcess` ~40-55 % +
  processus `glm-desktop` ~30 % au repos. Isolation dans WebKitGTK : les
  animations CSS infinies sur les SVG `.dot-body-group` (`dot-breathe`,
  `dot-think`, `dot-look`, `dot-talk`) et `.dot-eye` (`dot-blink`) ainsi que
  le halo (`halo-pulse`) forçaient un repaint/compositing continu ; leur
  suppression ramène le WebProcess à ~0 % au repos (mesuré sur la page build).
- **Corrections** :
  - suppression des animations SVG infinies des avatars Dot et du halo
    (`apps/desktop/src/styles/app.css`) ; les états `thinking`, `speaking`,
    `happy`, `error` restent distincts par la géométrie/animations finies ;
  - suppression du `document.title` de debug dans `MessageList.tsx` (le titre
    de fenêtre reste « GLM Desktop ») ;
  - garde-fou Vitest dans `LayoutSpacing.test.ts` interdisant le retour de
    `dot-breathe`, `dot-blink`, `halo-pulse`, `dot-talk` ou d’une animation
    infinie sur `.dot`.
- **Vérifié** : la sonde WebKitGTK passe de 45 % à **0 %** au repos (vide ou
  messages chargés) et le processus principal redescend ; l’application
  installée `glm-desktop 2.9.1-1` est relancée sur une copie de la base réelle
  (session 25 messages) : `glm-desktop` **0,0 % CPU / 239 Mo**, 
  `WebKitWebProcess` **0,0 % CPU / 389 Mo** sur 6 s après démarrage (contre
  ~30 % + ~45 % avant), aucun nouveau coredump WebKit.

### Corrigé — les liens de la conversation ne s’ouvraient pas

- **Cause** : les ancres Markdown/WebDialog/AgentGallery utilisaient
  `target="_blank"` sans gestion Tauri : la WebView ne crée pas de nouvelle
  fenêtre et le clic ne faisait rien (le lien restait inerte).
- **Corrections** :
  - commande Tauri `open_external_url` (`commands_links.rs`) : validation
    stricte des schémas (`http`, `https`, `mailto` uniquement, refus
    `javascript:`, `data:`, `file:`, `ftp:`, URL vides/espaces/trop longues),
    lancement de `xdg-open` (repli `gio open`), sans attente ni héritage
    stdout/stderr ;
  - composant `ExternalLink` + helper `lib/links.ts` : intercepte le clic
    (`preventDefault`) et ouvre le navigateur système via Tauri en production
    ou `window.open(..., "noopener,noreferrer")` en aperçu ; appliqué à
    `Markdown` (liens et autoliens GFM), `WebDialog` et `AgentGallery` ;
  - tests : 2 tests Rust de validation d’URL, 3 tests Vitest
    `Markdown.test.tsx` (lien Markdown, autolien + mailto, schéma dangereux
    refusé), 1 E2E `links.spec.ts` (clic sur lien blogspot + lien Markdown,
    `window.open` local appelé, URL d’application inchangée).
- **Vérifié** : `open_external_url` valide et refuse les schémas dangereux ;
  `xdg-open`/`gio` présents ; test E2E liens vert ; le clic ouvre le
  navigateur système sans naviguer la WebView.

### Vérifié

- `pnpm check` vert : **249 tests Vitest / 56 fichiers**, workspace Rust,
  clippy `-D warnings`, `cargo fmt --check`, **23 tests E2E / 10 fichiers**.
- `cargo audit` (0 vulnérabilité), `cargo deny check` OK,
  `pnpm audit --prod` sans vulnérabilité connue.
- Paquet `glm-desktop-2.9.1-1-x86_64.pkg.tar.zst` (19 072 991 octets, SHA256
  `47ea5034d5dabdca5e50b369334f2b620b62a2b850c8ad8947fd532a77445318`),
  AppImage `GLM-Desktop_2.9.1_amd64.AppImage` (118 192 632 octets, SHA256
  `ba4ac05d29408ec249b2e8e7738aa6060af8dc886fea94d14e6bb56d153f93a5`),
  signatures `.asc`/`.minisig` et `SHA256SUMS` publiés ; paquet installé via
  `pkexec pacman -U` et vérifié (`glm-desktop 2.9.1-1`,
  `glm --version` → `glm 2.9.1`).
- dépôt alternatif : archive du tag `v2.9.1` vérifiée (`c7854191d870177d9564937da0171993217ec427238be87dbd04d2e63ad49c06`),
  reportée dans `recette de dépôt alternative (retirée)PKGBUILD` et `.SRCINFO` (commit de suivi).

### Limites

- Les animations non-SVG (spinners, curseur de streaming) restent actives
  lorsqu’une action est en cours ; elles sont brèves et sans impact au repos.
- L’ouverture externe s’appuie sur `xdg-open`/`gio` de l’hôte (paquet Arch) ;
  dans un bac à sable Flatpak sans portail, ce mécanisme pourra nécessiter une
  évolution vers un plugin opener natif.

## [2.9.0] — 2026-12-16

### Ajouté — maîtrise des données

- **Bundle `.glmbackup`** (ZIP) : `manifest.json` (format
  `glm-desktop-backup` v1, version d’application, schéma, compteurs, SHA256 de
  la base, `includesSecrets`, comptes de secrets), `glm.db` copié par l’API
  backup SQLite (`rusqlite::backup::Backup`) et `secrets.json` uniquement si
  l’option est activée et confirmée. Réglages, bots, rôles de sous-agents,
  agents personnalisés, métadonnées/extraits de documents, automatisations et
  prompts sont inclus dans l’instantané.
- **Secrets hors ligne par défaut** : commutateur désactivé, avertissement
  « secrets en clair », confirmation dédiée avant export ; à la restauration,
  commutateur séparé désactivé par défaut et filtrage des comptes reconnus
  (`signing/*` toujours refusé).
- **Restauration** : dry-run `backup_inspect` (SHA256, intégrité SQLite,
  schéma, compteurs, conflits d’identifiants, avertissements), stratégies
  **overwrite / merge / duplicate**, confirmation explicite, sauvegarde
  automatique préalable `backups/glm-pre-restore-….db` (rotation 3),
  vérification des compteurs en mode overwrite (`countsMatch`), redémarrage
  proposé.
- **Sauvegarde avant migrations futures** : dans `Db::open`, si
  `0 < user_version < SCHEMA_VERSION`, instantané SQLite
  `backups/glm-pre-migration-vN-….db` puis rotation des 3 dernières
  sauvegardes.
- **Doctor Données** : commande `data_doctor`, section Réglages → Données et
  section dans le dialog Doctor (intégrité SQLite, taille, schéma, compteurs,
  dernière sauvegarde, liste des sauvegardes, intégrité du dernier bundle,
  dates d’export/restauration).
- **Palette globale Ctrl+K / Cmd+K** : 9 groupes (conversations, messages
  hybrides, documents FTS, bots, compétences, connexions, automatisations,
  prompts, sections de réglages), récent d’abord à vide, filtre accents,
  navigation clavier complète (flèches, Home/End, Entrée, Échap), aucun
  nouvel index, réponse < 100 ms mesurée dans les tests Rust.
- **UI Réglages → Données** : export, inspection, compteurs, conflits,
  stratégies, options secrets, résultat et redémarrage ; `lib/backup.ts`
  fournit des mocks locaux pour l’E2E.
- **E2E étendus** : `chat.spec.ts` (2 tests), `connection.spec.ts` (2),
  `backup.spec.ts` (2), `palette.spec.ts` (1), `accessibility.spec.ts`
  (5 tests dont 4 vues axe-core et clavier des modales) — total **22 tests
  Playwright** dans 9 fichiers, tous avec des données/mocks locaux, sans
  service externe.
- **Accessibilité** : audit axe-core WCAG A/AA sur accueil, chat, connexions
  et réglages (0 violation critique/sérieuse), contraste `--text-3` renforcé,
  `aria-label` des boutons illustrés alignés sur le texte visible, fermeture
  Échap de la modale Connexions et audit clavier Doctor/confirmation.

### Vérifié

- Test manuel sur **copie de la base réelle** (`sqlite3 .backup` puis
  `GLM_REAL_DB=… cargo test -p glm-desktop manual_backup_real_db_proof --
  --ignored --nocapture`) : `PREUVE backup reel: schema=v22 sessions=0
  messages=0 bots=12 templates=10 agents=0 docs=0 automations=0 prompts=0
  settings=25 connections=11 bundle=3366813 octets restauration=overwrite
  compteurs_identiques=true`.
- Tests Rust backup : export/inspection/restauration merge/duplicate/overwrite,
  rejet d’un bundle corrompu/étranger, rotation à 3 sauvegardes
  pré-migration, cohérence d’instantané. Tests palette : 9 groupes, récent
  d’abord, recherche messages/prompts/automatisations/réglages fr/en,
  `took_ms < 100`.
- `pnpm check` vert : 55 fichiers Vitest / **245 tests**, Rust workspace,
  clippy `-D warnings`, `cargo fmt --check`, **22 tests E2E** Playwright dans
  9 fichiers.
- `axe-core` : 0 violation critique ou sérieuse sur accueil, chat,
  connexions et réglages ; audit clavier des modales vert.
- **Nix** : `nix build path:.#glm-desktop` → `NIX_EXIT=0`, paquet
  `/nix/store/fzv73zzbrlfsf4jhicch6pjs7ahk5s4x-glm-desktop-2.9.0`,
  `bin/glm --version` → `glm 2.9.0` (build sans checkPhase, tests validés par
  `pnpm check` et par le checkPhase Nix de la dérivation précédente).
- **dépôt alternatif** : archive GitHub du tag `v2.9.0` (4 409 139 octets) vérifiée,
  SHA256 `33454359112edaf2cadfe14469709aec64372472b1d38e1437506a582947e380` ;
  build réel `makepkg -f --nodeps` dans un répertoire temporaire depuis cette
  archive → `AUR_V290_EXIT=0`, paquet
  `glm-desktop-2.9.0-1-x86_64.pkg.tar.zst` (19 Mo). Aucun push dépôt alternatif (pas de
  compte/clé SSH).
- **Release 2.9.0** : paquet
  `glm-desktop-2.9.0-1-x86_64.pkg.tar.zst` (19 071 514 octets, SHA256
  `a016eef71df2e2ccc03bc3504eb5cadb7eb6f5892ad177088cb4e4689fe60baa`),
  AppImage `GLM-Desktop_2.9.0_amd64.AppImage` (118 184 440 octets, SHA256
  `06d47ca4d49a25398b1cef10c1bc6b1efc1da05329ece9886a82f69b8ade4520`),
  `SHA256SUMS` + signatures `.asc` et `.minisig` vérifiées ; paquet installé
  via `pkexec pacman -U` → `glm-desktop 2.9.0-1`, `glm --version` → `glm
  2.9.0`.

### Limites

- Les bundles contenant des secrets les stockent **en clair** dans le ZIP
  (avertissement et confirmation explicites) ; ils ne sont pas chiffrés.
- La restauration `overwrite` remplace la base complète : les vues déjà
  ouvertes peuvent nécessiter le redémarrage proposé pour refléter les données
  restaurées.
- La palette réutilise les capacités de recherche existantes (FTS/hybride) et
  ne crée pas de nouvel index sémantique ; les résultats sont limités par
  groupe (8, 11 pour les connecteurs).
- Les tests E2E utilisent des mocks locaux dans le navigateur : ils ne
  remplacent pas les validations natives Tauri ni les providers réels.

## [2.8.0] — 2026-12-16

### Ajouté — distribution, signature et gouvernance

- **Clé GPG dédiée au projet** `ED67AB3D65E2C7A572B9BA4F2D88547EB61A7D92`
  (`Action Azero <actionazero@gmail.com>`, RSA 4096, expiration 2028-12-15),
  clé publique versionnée dans `packaging/glm-desktop-signing.asc` et
  documentée dans `docs/RELEASE.md`. Le tag `v2.8.0` est signé (`git tag -s`,
  `tag.gpgsign=true`) ; les tags antérieurs restent inchangés.
- **Assets signés** : chaque asset de release (paquet Arch, AppImage) et
  `SHA256SUMS` reçoit une signature OpenPGP détachée `.asc`
  (`scripts/sign-release.sh`). Vérifié : `gpg --verify SHA256SUMS.asc
  SHA256SUMS` → bonne signature de `Action Azero`, `sha256sum -c SHA256SUMS`
  → 2/2 Réussi.
- **Updater vérifié cryptographiquement** : clé Minisign dédiée
  (`BA5BCCC0F09DEA03`), clé publique embarquée dans `updater.rs`, clé privée
  dans le Secret Service (`signing/updater-key`, jamais commitée). Le
  téléchargement exige l’asset `.pkg.tar.zst.minisig`, vérifie la signature
  Minisign pré-hachée en flux via `minisign-verify` **avant** de renommer le
  paquet, puis contrôle le SHA256. Signature produite par
  `scripts/sign-updater.sh` (`…pkg.tar.zst.minisig`). Tests Rust : signature valide
  acceptée (format Tauri base64 et Minisign brut), un octet modifié refusé,
  signature invalide refusée.
- **Gouvernance** : `SECURITY.md` (signalement privé, périmètre, vérification
  des releases), `CONTRIBUTING.md`, modèles d’issues
  `.github/ISSUE_TEMPLATE/{bug_report,feature_request}.yml` + `config.yml`.
- **Chaîne d’approvisionnement** : Dependabot groupé (Cargo, npm, GitHub
  Actions ; patch/mineur uniquement, pas d’automerge), `deny.toml`, job CI
  `audit` séparé : `cargo audit` et `cargo deny check` bloquants,
  `pnpm audit --prod --audit-level=high` non bloquant (`continue-on-error`).
- **Identifiant** `io.github.actionazero.GlmDesktop` aligné partout :
  `tauri.conf.json`, manifeste Flathub, AppStream, lanceur `.desktop`, icônes
  renommées, `docs/DECISIONS.md`, README. Plus aucune référence active à l’ancien
  identifiant.

### Sécurité — audit initial et corrections

- **`cargo audit` initial** : 2 vulnérabilités (calamine 0.38.0,
  `RUSTSEC-2026-0628` sévérité 7.5 ; libsqlite3-sys 0.38.2,
  `RUSTSEC-2026-0459` sévérité 6.8) et 2 avertissements « unmaintained »
  (chrono, ttf-parser). Corrections : calamine 0.40.0, rusqlite 0.44.0
  (libsqlite3-sys 0.41.0). **Final** : `cargo audit` → 0 vulnérabilité,
  2 avertissements autorisés (chrono, ttf-parser).
- **`cargo deny check`** : `advisories ok, bans ok, licenses ok, sources ok`
  (licence `bzip2-1.0.6` ajoutée à l’allowlist ; l’avertissement chrono
  `RUSTSEC-2026-0543` est ignoré explicitement avec justification, sans
  vulnérabilité associée). Les doublons restent en `warn` (pas de blocage).
- **`pnpm audit` initial** : 1 vulnérabilité faible (katex 0.16.47 imbriqué via
  rehype-katex/remark-math, `GHSA-238p-pmpm-9mq7`). Correction : override
  pnpm `katex@^0.19.1` dans `pnpm-workspace.yaml`. **Final** :
  `pnpm audit --prod` → `No known vulnerabilities found`.

### Distribution — builds réels

- **Nix** : flake racine `flake.nix` + `flake.lock`, dérivation
  `packaging/nix/glm-desktop.nix` avec `src = self`, `sqlite`, `git`,
  `tesseract` dans les dépendances de build, hachage `pnpmDeps`
  `sha256-tgWJt+BwY4ZtfQxJmJbf2LEoXkf1rtZjWzumQUYDXeg=`. Le `checkPhase`
  Nix a validé le workspace (204 tests desktop + tests des crates, dont OCR
  réel avec tesseract) ; le chemin d’installation des binaires cibles
  (`target/<triple>/release`) a été corrigé, puis le flake 2.9.0 a été
  construit avec succès : `NIX_EXIT=0`, sortie
  `/nix/store/fzv73zzbrlfsf4jhicch6pjs7ahk5s4x-glm-desktop-2.9.0`, et
  `…/bin/glm --version` → `glm 2.9.0`. Le flake du tag `v2.8.0` conserve le
  chemin d’installation initial (corrigé sur `main`).
- **Flatpak / Flathub** : runtime GNOME 51, extensions Rust/Node 22, sources
  hors ligne générées (`cargo-sources.json` 1 093 entrées,
  `pnpm-sources.json` 521 entrées en store pnpm v11), archive pnpm 12.26.0 et
  binaires `@pnpm/exe.linux-{x64,arm64}` comme sources. Build local réel :
  `flatpak-builder --user --force-clean --build-only …` → `FLATPAK_BUILD_EXIT=0`
  (compilation release 9 min 45 s, 34 Mo exportés, commit
  `33cd637afde61a477f736f194d7a4f468708f98ccea413caf69cf35deb738388`) ;
  installation utilisateur et vérification :
  `flatpak --user run --command=glm io.github.actionazero.GlmDesktop --version`
  → `glm 2.8.0`. `desktop-file-validate` et `appstreamcli validate` → succès.
  La soumission à Flathub n’est pas faite (aucun compte Flathub configuré) ;
  procédure prête dans `packaging/flathub/README.md`.
- **dépôt alternatif** : `PKGBUILD` et `.SRCINFO` portent la somme SHA256 réelle de
  l’archive GitHub du tag `v2.8.0` (calculée après publication du tag et
  reportée dans le commit de suivi), générée avec `updpkgsums` et
  `makepkg --printsrcinfo`. Aucun push dépôt alternatif (pas de compte/clé SSH) ; procédure
  dans `recette de dépôt alternative (retirée)README.md`.
- **Paquet local / AppImage** : `makepkg -f --nodeps` → paquet
  `glm-desktop-2.8.0-1-x86_64.pkg.tar.zst` (18 Mo) ; `pnpm tauri build
  --bundles appimage` → `GLM-Desktop_2.8.0_amd64.AppImage` (112,24 MiB,
  117 688 824 octets).

### Vérifié

- `pnpm check` vert : 55 fichiers Vitest / **245 tests**, Rust workspace
  (dont 4 tests updater), clippy `-D warnings`, `cargo fmt --check`, **10 tests
  E2E** Playwright.
- `cargo test -p glm-memory` et `cargo test --workspace` verts ; `cargo audit`
  et `cargo deny check` verts ; `pnpm audit --prod` sans vulnérabilité.
- Signature et somme des assets de la release vérifiées ; paquet installé via
  `pkexec pacman -U` et vérifié (`glm --version` = `2.8.0`,
  `glm-desktop` présent, entrée `.desktop` et icônes).
- `packaging/flathub/README.md`, `packaging/nix/README.md`,
  `recette de dépôt alternative (retirée)README.md` et README décrivent l’état réel, sans limite
  obsolète sur l’API locale (`tools` relayés et jamais exécutés côté serveur).

### Limites

- **Aucune publication dépôt alternatif ou Flathub** : les recettes et builds locaux sont
  prêts, mais la publication exige un compte dépôt alternatif (clé SSH) ou Flathub et un
  accord explicite sur le contenu soumis.
- La clé GPG créée pour le projet n’a pas de phrase secrète (génération
  batch sans protection) : la clé privée reste dans `~/.gnupg`, à protéger.
- Le build Nix complet recompile l’arbre Tauri en mode release (plusieurs
  minutes) ; `git` est requis dans le bac à sable pour les tests de worktrees.

## [2.7.3] — 2026-12-15

### Corrigé — bouton « Connecter avec OAuth » sans effet

- **Diagnostic** : dans `ConnectionsView.tsx`, `startOAuth()` commençait par
  `if (!selected || !draft.clientId.trim() || !clientSecret.trim()) return;`.
  Un clic sans Client ID / Client secret ne déclenchait donc **aucun appel**,
  aucun message et le bouton restait inchangé (capture du 23:28:20). De plus,
  le placeholder du secret affichait « Stocké dans le Secret Service » alors
  que le client secret n'est volontairement jamais persisté.
- **Corrections** :
  - validation explicite au clic : message immédiat **sous le bouton OAuth**
    (« Client ID et Client secret OAuth requis pour lancer la connexion. »)
    avec `role=alert`, effacé dès la saisie ; plus de retour silencieux ;
  - aide visible sous le bouton (« OAuth nécessite votre propre application
    développeur (Client ID + Client secret). Le secret n'est jamais écrit en
    base. ») et placeholder du secret corrigé (« Client secret requis
    (jamais stocké en base) ») ;
  - la configuration non secrète (Client ID, URLs OAuth optionnelles) est
    maintenant enregistrée via `connection_save_config` juste avant
    `connection_oauth_start`, pour que le flux utilise bien les valeurs
    saisies ;
  - en cas d'erreur de lancement, le message s'affiche aussi localement sous
    le bouton.
- **Tests** : nouveau test Vitest dans `ConnectionsStatus.test.tsx` : clic à
  vide → message d'erreur visible et aucun appel `connection_oauth_start` ;
  remplissage Client ID + Client secret → `connection_save_config` puis
  `connection_oauth_start` appelés avec les valeurs saisies. `pnpm check`
  vert (245 tests Vitest, Rust workspace, clippy `-D warnings`, 10 E2E).
- **Limite** : le Client ID et le Client secret OAuth restent ceux de votre
  propre application développeur chez le fournisseur (Google, Microsoft,
  GitHub, Slack ou Notion) ; GLM Desktop ne peut pas fournir ces
  identifiants à votre place.

## [2.7.2] — 2026-12-15

### Supprimé — connecteur Obsidian retiré

- À la demande de l'utilisateur, le connecteur **Obsidian** est retiré
  complètement de la bibliothèque de Connexions (il reste **11 connecteurs** :
  Telegram, WhatsApp, Discord, Matrix, Gmail, Google Calendar, IMAP/SMTP,
  Outlook/M365, Notion, GitHub, Slack). Plus aucune dépendance à Obsidian
  ouvert ni au plugin Local REST API.
- Retrait de `ConnectorId::Obsidian` et de toutes ses capacités
  (`search_notes`, `read_note`, `append_note`), de son icône, de sa carte, de
  ses traductions fr/en, de ses outils `connection_obsidian_*`, du flux, du
  journal, de la sync et du doctor. Le correctif TLS 2.7.1 est retiré avec le
  connecteur.
- **Migration SQLite v22** : suppression des lignes `connections`,
  `connection_logs`, `connection_events`, `connection_conversations` et des
  réglages `connection.obsidian.*` ; idempotente (`DELETE`). Au premier
  démarrage, l'application purge aussi le secret `connection/obsidian` du
  trousseau (marqueur unique `connections.obsidianRemoved`).
- Vérifié sur copie de la base utilisateur : v22, obsidian absent, Telegram
  et les autres données conservées ; le secret `connection/obsidian` n'est
  plus dans le trousseau ; nettoyage effectué et Obsidian fermé.
- Tests : registre `glm-connect` 11 connecteurs, `glm-desktop` 11 vues,
  migration v22 idempotente ; `pnpm check` vert (244 tests Vitest, Rust
  workspace, clippy `-D warnings`, 10 E2E).

## [2.7.1] — 2026-12-15

### Corrigé — Obsidian impossible à connecter

- **Diagnostic (preuve)** : capture du `22:35:14` sur Obsidian avec
  `erreur · réseau : error sending request for url (https://127.0.0.1:27124/)`.
  Le plugin `obsidian-local-rest-api` de la voûte `GLM VAULT` est bien
  installé et activé (`community-plugins.json`), configuré sur
  `port=27124`, `insecurePort=27123`, `enableInsecureServer=false`, avec un
  certificat auto-signé généré par le plugin (`crypto.cert`/`caCert`) ; la clé
  API du plugin (64 caractères) correspond exactement au secret
  `connection/obsidian` du trousseau. Au moment de l'audit, Obsidian n'était
  pas lancé (`127.0.0.1:27124` en refus de connexion) ; une fois Obsidian
  relancé, le port écoute en HTTPS avec le certificat auto-signé et
  `GET /` répond `200 {"status":"OK",...}` avec le jeton, alors que `reqwest`
  rejetait ce certificat non reconnu par les autorités système. Deux autres
  défauts réels ont été confirmés sur le plugin : `GET /search/simple/` répond
  `404` (le plugin attend `POST /search/simple/?query=…`), et le message
  d'erreur générique ne disait pas d'ouvrir Obsidian.
- **Corrections** :
  - `glm-connect` accepte le certificat auto-signé **uniquement** pour
    Obsidian en HTTPS sur la boucle locale (`127.0.0.1`, `localhost`, `::1`) ;
    tous les autres connecteurs (et Obsidian vers une URL distante) gardent la
    vérification TLS complète (`allow_self_signed_obsidian`, testé) ;
  - recherche Obsidian passée en `POST /search/simple/?query=…` avec corps
    vide, conforme au plugin ; le sync générique n'ajoute plus de faux
    événement quand le résultat est vide (`count_sync_items` = 0) ;
  - cause i18n actionnable : « Obsidian Local REST API injoignable sur
    127.0.0.1:27124 — ouvrez Obsidian, activez le plugin Local REST API (HTTPS
    port 27124) puis cliquez sur Réessayer » ; action corrective dédiée dans
    `glm doctor` ;
  - documentation : Obsidian doit rester ouvert avec le plugin Local REST API
    activé pour que le connecteur fonctionne.
- **Preuve réelle** (Obsidian lancé, plugin actif, jeton réel du trousseau) —
  `manual_obsidian_real_proof` :
  `PREUVE Obsidian réel: status=connected dernier_ping=Some(...)
  recherche=[] sync=Some("Sync search_notes : 0 élément(s)")` — ping HTTPS
  auto-signé réussi, recherche POST réelle, cycle de sync réussi et journal
  `success` avec 0 élément.
- **Tests** : `allow_self_signed_obsidian` (loopback HTTPS accepté, HTTP,
  hôte distant et autres connecteurs refusés) ; `manual_obsidian_real_proof`
  (ignoré par défaut) ; test UI `ConnectionsStatus.test.tsx` vérifiant la
  cause i18n Obsidian ; `pnpm check` vert (245 tests Vitest, Rust workspace,
  clippy `-D warnings`, 10 E2E).
- **Limite** : si Obsidian est fermé (ou plugin désactivé), la connexion reste
  en Erreur réseau avec reprise automatique et le message actionnable ;
  GLM Desktop ne lance pas Obsidian à votre place.

## [2.7.0] — 2026-12-15

### Diagnostic préalable — divergence Telegram (preuve)

- Capture du 2026-12-15 `20:22:00` : les 12 cartes sont « Connexion requise ».
  Recherche trousseau (`secret-tool search service glm-desktop`) : le secret
  `GLM Desktop — connexion Telegram`, attribut `account=connection/telegram`,
  existe avec `created = 2026-12-15 20:24:22` (UTC, soit `21:24:22` local,
  comme le confirme le journal SQLite), donc **postérieur à la capture**.
- Avant cette saisie, aucun jeton Telegram n'était présent dans le trousseau :
  la carte « Connexion requise » était l'état correct (bot créé côté Telegram
  mais jeton pas encore saisi dans l'app), ce n'était pas un bug de
  persistance. Après saisie, la base réelle montre `telegram|connected`,
  `Secret enregistré` à 21:24:22, `Test réussi` à 21:24:26 et une sync à
  21:25:18 ; le jeton `getMe` réel répond `@GLMDeskBot`.
- Faiblesse réelle néanmoins identifiée et corrigée : `store_secret` passait
  la carte en `connected` **avant** toute vérification live (risque de « vert
  fantôme »), et une erreur ne planifiait ni reprise ni code i18n.

### Audit initial des 12 connecteurs (avant correction)

- **Existant vérifié** : 12 connecteurs (`glm-connect`), capacités, OAuth2
  loopback PKCE, secrets au trousseau uniquement, lecture seule par défaut,
  toggle « permettre l'envoi », approbation des outils d'écriture, panneau
  12 cartes + recherche + catégories + intervalle 30 s–15 min, modale avec
  test/déconnexion/purge et 5 logs, flux basique, outils
  `connection_<id>_<capability>`, barre de source chat, boucle de fond
  asynchrone avec rate-limit 2 s/service.
- **Manques constatés** : « Connecté » sans ping live à la saisie du jeton ;
  erreurs brutes sans code/cause i18n ; pas de bouton Réessayer ni de
  Tester/Déconnecter sur les cartes ; pas de journal par cycle avec nombre
  d'éléments ; les connecteurs en erreur n'étaient jamais retentés (pas de
  backoff) ; HTTP 429 non géré spécifiquement ; Telegram `getUpdates` sans
  offset persisté (relecture) et `list_channels` brut ; pas de conversations
  accumulées ; Flux en simple toggle non cliquable/non filtré ; aucune section
  Connexions dans `glm doctor` ; badge de source avec icône générique ;
  approbation persistante/mode confiance pouvait auto-approuver un envoi de
  connecteur ; premier cycle de sync après attente complète de l'intervalle ;
  alias d'arguments `to`/`channel` non normalisés (révélé par le test réel).
- **Validation historique** : GitHub réel (PAT, liste dépôts), Telegram et
  Slack via mocks (v1.7.0), Obsidian local testé (logs de test réussi),
  WhatsApp passerelle Baileys non installée, IMAP/SMTP sans serveur réel,
  Gmail/Calendar/Outlook/Discord/Matrix/Notion validés sur mocks/unités.

### Jalon 1 — Système complété (uniforme sur les 12 connecteurs)

- **États réels vérifiés** : `connection_set_token` et
  `connection_set_password` enregistrent le secret au trousseau puis
  effectuent un **ping live** (`getMe`, `/user`, `/me`, IMAP, etc.) ; la carte
  ne passe « Connecté » qu'après succès, avec identité (`@GLMDeskBot`,
  `@login`, etc.) stockée et affichée dans la modale. Un jeton non vérifié
  reste « Connexion requise ». Chaque cycle de sync met à jour `last_test` et
  un connecteur mort passe en **Erreur** (jamais en vert fantôme).
- **Trois états + erreurs guidées i18n** : codes stables `auth`, `network`,
  `rate_limit`, `dependency`, `pairing`, `denied`, `api` ; traductions fr/en
  avec action précise (« Jeton expiré ou révoqué — régénérez-le dans Telegram
  puis reconnectez »), détail technique masqué affiché dans la modale, bouton
  **Réessayer** sur Erreur.
- **Boutons par carte** : **Tester** (ping live immédiat + résultat i18n),
  **Déconnecter** (confirmation + suppression du secret au trousseau +
  identité effacée), **Réessayer** sur Erreur ; les mêmes actions restent
  dans la modale, avec Configurer/Connecter.
- **Journal de sync** : chaque cycle écrit une entrée `kind=sync` avec niveau
  (succès/erreur), message, **nombre d'éléments** et horodatage ; la modale
  affiche les **5 dernières synchronisations** (`syncLogs`) et l'activité
  récente, avec compteurs et dernière sync/ping.
- **Reprise automatique** : backoff testé **30 s → 2 min → 5 min** (plafonné)
  stocké dans `connections.retry_count/next_retry_at` ; un connecteur en
  erreur est retenté à échéance par un ping live puis resynchronisé ; journal
  « Reconnexion automatique réussie » ; aucun blocage UI (boucle Tokio
  asynchrone, IMAP déporté en `spawn_blocking`). 401/403 → Erreur `auth`,
  HTTP 429 → `RateLimit` avec `Retry-After` géré, erreurs réseau → `network`.
- **Flux** : véritable onglet « Flux » (`role=tab`) listant les **10 derniers
  événements** des connecteurs actifs (service + icône, type, aperçu,
  horodatage), chaque ligne cliquable ouvre la modale du connecteur.
- **Doctor par connecteur** : `glm doctor` affiche une section Connexions
  pour les 12 rôles : installé ? (intégré / dépendances WhatsApp / curl),
  connecté ?, dernier ping, dernière sync + éléments, dernière erreur, et
  **action corrective** adaptée (jeton à régénérer dans le service, npm
  install Baileys, appairage, réseau, etc.).
- **Sécurité** : lecture seule par défaut (les outils d'envoi ne sont plus
  exposés tant que « permettre l'envoi » est désactivé), approbation
  **obligatoire à chaque envoi** de connecteur — `auto_scope` retourne
  toujours `None` pour un envoi, même en mode confiance, avec approbation
  persistante ou surcharge de liste noire ; aperçu dédié dans la modale
  (destination + message), bouton « Toujours autoriser » absent ; secrets
  sanitisés des erreurs/logs (`••••`) et jamais en base.
- **Badge de source** : icône spécifique par service (`ConnectorIcon`) +
  « Source : <service> » sur les réponses du chat ; conservé et testé.
- **Migration SQLite v21** (idempotente, `PRAGMA table_info`) : colonnes
  `connections.error_code`, `retry_count`, `next_retry_at`,
  `last_sync_items` ; `connection_logs.items`, `kind` ; table
  `connection_conversations` (conversations accumulées). Aucun secret.
- **Sync non bloquante** : première passe ~2 s après démarrage puis intervalle
  configuré ; rate-limit conservateur 2 s/service (testé) ; normalisation
  des alias d'arguments `to`/`channel`/`chat_id` pour tous les envois.

### Jalon 2 — Test réel Telegram de bout en bout

Copie de la base réelle (`glm-before.db`, v20→v21) + jeton réel du trousseau
(jamais journalisé) + modèle `deepseek-flash` réel pour le chat :

1. **Connect / getMe / persistance** — `manual_telegram_connect_real_proof` :
   `PREUVE connexion telegram: status=connected identite=@GLMDeskBot
   dernier_ping=Some(...)` ; réouverture SQLite : `status=connected
   identite=Some("@GLMDeskBot")`. Jeton invalide réel `123:invalid` :
   `PREUVE jeton invalide: status=error error_code=Some("auth")
   message="authentification requise"`.
2. **Lecture réelle + offset** — après message réel de l'utilisateur
   (`salut`) : `PREUVE lecture telegram: nouveaux=1 offset=525303633
   conversations=1 events=6` ; second cycle : `second_sync_nouveaux=0
   offset=525303633 events=6` (aucune relecture) ; conversation
   `Action (8928783942)` accumulée avec le message réel.
3. **Question chat sourcée** — `manual_telegram_chat_tool_real_proof` :
   `PREUVE chat sourcé telegram: outil_appele=true modele=deepseek-flash`
   avec réponse citant les 6 entrées réelles de la conversation ; badge
   source Telegram vérifié par test UI.
4. **Envoi réel avec approbation** —
   `manual_telegram_chat_approval_real_proof` (start_generation réel +
   événement `chat://approval`, handle Tauri mock) :
   - refus : `PREUVE refus approbation: statut=denied
     resultat="Appel refusé par l'utilisateur." apercu_channel=8928783942
     autoApprovable=false alwaysAllow=false` — rien envoyé ;
   - accord explicite de l'utilisateur : `PREUVE accord approbation:
     statut=done ok=true message_id=7 texte="TEST-GLM-REPONSE-2026"` —
     l'utilisateur a confirmé la réception dans Telegram ;
   - sans toggle d'envoi : `PREUVE refus sans autorisation` (`lecture seule`).
5. **Liste des conversations** — table `connection_conversations` et section
   dédiée dans la modale (titre, dernier expéditeur, aperçu, date), testée UI.
6. **Modes d'échec** —
   - `manual_telegram_network_recovery_real_proof` : config coupée
     (`127.0.0.1:9`) → `status=error error_code=Some("network")
     retry_count=1 prochaine_tentative_dans=29s`, journal d'erreur avec jeton
     masqué (`/bot••••/getUpdates`) ; backoff respecté (aucun appel avant
     échéance) ; après attente réelle 30 596 ms et rétablissement :
     `status=connected error_code=None retry_count=0`, journal
     `Reconnexion automatique réussie` + `Sync read_messages : 0 élément(s)` ;
   - rate-limit : `PREUVE rate-limit Telegram: 2 appels réels espacés de
     2.122545908s (limite conservatrice 2 s)` ; HTTP 429 classé
     `rate_limit` en test unitaire.
7. **Secrets** — dump SQLite de la base de preuve : occurrence du jeton
   Telegram complet = 0, secrets de tous les comptes `connection/*` = 0 ;
   seules les données publiques (ex. id numérique du bot dans la réponse
   Telegram) apparaissent.
8. **Base utilisateur** — sauvegarde `glm-before.db` avant tests ; tous les
   tests réels ont tourné sur copies ; base réelle non modifiée (fichier
   principal SHA256 `a049d109…04b2` inchangé) et snapshot final identique à la
   sauvegarde (SHA256 `430b6576…1d70`, 12 connexions, 7 événements, v20).

### Tests et vérifications

- `pnpm check` vert : **244 tests Vitest** (dont `ConnectionsStatus.test.tsx`
  : 3 états + causes i18n, Tester/Réessayer/Déconnecter, journal 5 syncs +
  compteurs + conversations, onglet Flux 10 événements cliquables, badge de
  source avec icône, erreur jeton i18n, OAuth GitHub, aperçu d'approbation
  sans mémorisation), tests Rust workspace (dont `glm-memory` 69 tests avec
  migration v21 idempotente, `glm-desktop` 200 tests + 18 ignorés dont
  connexions : statuts/ping mocké,
  backoff, journal, offset Telegram, rate-limit, 401/429, approbation
  prioritaire, 8 preuves réelles ignorées par défaut), fmt, clippy
  `-D warnings`, 10 tests E2E Playwright (1024→1920).
- Vérification de l'application installée (paquet Arch 2.7.0-1) sur copie
  isolée de la base réelle : Telegram connecté et persistant au redémarrage,
  Flux et journal alimentés par la boucle de sync, Doctor OK.

### Tableau final — 12 connecteurs

| Connecteur | État du système | Statut |
| --- | --- | --- |
| Telegram | getMe, sync offset persisté, conversations, lecture chat, envoi approuvé/refusé, backoff, rate-limit, erreurs 401 | **Testé réel complet (cette mission)** |
| GitHub | PAT réel (liste dépôts), sync uniforme, OAuth + jeton UI | Testé réel antérieur + sync complétée |
| Obsidian | REST local, test réel local antérieur, sync uniforme (Erreur réseau propre si Obsidian fermé) | Validé local, reprise auto testée |
| Slack | API mock historique, OAuth + jeton UI, sync list_channels | Validé mock, auth prête |
| Discord | API mock historique, jeton UI, sync list_channels | Validé mock, auth prête |
| Matrix | API mock historique, jeton UI, sync joined_rooms | Validé mock, auth prête |
| Gmail | OAuth2 mock loopback, API mock historique, sync read_messages | Validé mock, auth prête |
| Google Calendar | OAuth2 mock loopback, API mock historique, sync read_events | Validé mock, auth prête |
| Outlook / M365 | OAuth2 mock loopback, API mock historique, sync read_messages | Validé mock, auth prête |
| Notion | OAuth2 mock loopback, sync search_notes, CRUD page | Validé mock, auth prête |
| IMAP / SMTP | auth mot de passe + configuration UI, test/sync via curl, validation unités/mock | Auth prête (pas de serveur mail réel ici) |
| WhatsApp | Passerelle Baileys + QR UI ; dépendances npm absentes → Erreur `dependency` + action doctor | Auth prête (dépendances à installer) |

### Limites explicites

- WhatsApp réel nécessite `npm install --prefix <data>/gateway
  @whiskeysockets/baileys qrcode` et un téléphone pour scanner le QR ; non
  testé réel ici.
- IMAP/SMTP et les providers OAuth (Gmail, Calendar, Outlook, Notion) ne
  disposent pas de comptes/serveurs réels de test dans cet environnement :
  flux OAuth loopback et APIs validés par mocks/unités, UI complète.
- Le message Telegram réel reçu pendant la preuve était `salut` (l'utilisateur
  a confirmé l'envoi ; le bot n'a pas reçu la chaîne `TEST-...` initialement
  demandée) ; la preuve porte sur ce message réel et l'envoi approuvé
  `TEST-GLM-REPONSE-2026` (message_id 7) a été confirmé reçu par l'utilisateur.
- Obsidian n'était pas lancé au moment de la vérification installée : le
  connecteur passe en Erreur réseau avec reprise planifiée, comportement
  attendu et vérifié par le test de coupure réseau.
- Packaging : paquet local construit/installé pour vérification ; dépôt alternatif non
  soumis, Nix et Flathub non construits (outils absents).

## [2.6.1] — 2026-12-15

### Corrigé

- **HTTP 400 `Invalid Model Name` — couple modèle/provider incohérent.**
  Reproduction réelle : le provider `Deploy Portal` (`/models` =
  `deepseek-ai/deepseek-v4.1-flash-1017`, `...-1214`, `zai-org/glm-5.3-flash`)
  refusait `deepseek-flash` avec
  `{"status_code":400,"message":"Invalid Model Name"}` alors que ce modèle
  appartient au provider `DeepSeek` (dont `/models` le liste et dont l'appel
  réel répond). Cause : `openSession` réappliquait `session.model` (colonne non
  associée au provider) avec le provider courant via `setModel(model)` ;
  `loadAllModels` et `send` ne validaient pas systématiquement le couple avant
  l'appel HTTP, et une liste de modèles encore en cours de chargement laissait
  passer l'ancien modèle.
  - `openSession` ne remplace plus une sélection existante par un
    `session.model` périmé (utilisé seulement si aucun modèle n'est mémorisé) ;
  - `setModel` sans provider explicite retrouve le provider qui expose
    réellement le modèle (et ses prix) ;
  - `loadAllModels` répare un couple invalide : bascule vers le provider qui
    expose le modèle, sinon choisit le premier modèle valide du provider
    courant, et mutualise les appels concurrents ;
  - `ensureSelectionValid` vérifie le couple avant `send`, `regenerate` et
    `edit` (liste du provider chargée directement au besoin) et bloque avec un
    message clair si aucun modèle valide n'existe ;
  - le message d'erreur du provider OpenAI-compatible inclut désormais le
    modèle refusé : `Chat : HTTP 400 — … (modèle deepseek-flash)`.

### Tests et vérifications

- Nouveau fichier Vitest `apps/desktop/src/store/chatSelection.test.ts`
  (6 tests) : bascule provider propriétaire via `setModel`, réparation d'un
  couple invalide par `loadAllModels` (provider propriétaire ou premier modèle
  valide), chargement direct du provider par `ensureSelectionValid`, garde
  `openSession`, et `send` qui envoie `deepseek-flash` à `DeepSeek` après
  réparation.
- `pnpm check` vert : 235 tests Vitest (229 + 6), fmt, clippy `-D warnings`,
  tests Rust du workspace et 10 tests E2E Playwright.
- Vérification réelle du provider : `curl /models` Deploy Portal → 3 modèles
  sans `deepseek-flash` ; chat Deploy avec `deepseek-flash` → HTTP 400
  `Invalid Model Name` ; DeepSeek `/models` → `deepseek-flash` et
  `deepseek-v4-pro` ; chat streaming `deepseek-flash` sur DeepSeek → OK.

### Limites explicites

- Le correctif répare la sélection locale au démarrage/au chargement des
  modèles ; un provider externe peut toujours renvoyer sa propre erreur (par
  exemple le HTTP 500 observé sur `Deploy Portal` avec ses modèles valides au
  moment du diagnostic). Le message affiche désormais le modèle concerné.
- Comme pour les versions précédentes, la preuve repose sur les tests réels
  des providers disponibles sur cette machine ; les tests réseau restent
  ignorés par défaut.

## [2.6.0] — 2026-12-15

### Ajouté — Bibliothèque de sous-agents spécialisés (Jalon 2)

- **10 rôles prédéfinis denses** (`glm_core::SUBAGENT_ROLE_PRESETS`) avec
  prompts systémaux complets, icône, budget d'itérations et allowlist
  d'outils stricte : Développeur senior, Relecteur de code, Ingénieur QA,
  Auditeur sécurité, Refactorisation, DevOps / CI, Documentaliste technique,
  Analyste de données, Chercheur web, Architecte / planificateur.
- **Templates personnalisés** dans `subagent_templates` (table créée par la
  migration unique v20 du Jalon 1, aucune nouvelle migration) : CRUD complet
  (`subagent_templates_list`, `subagent_template_save`,
  `subagent_template_delete`, `subagent_templates_restore`), nom unique sans
  casse, validation du prompt/budget/outils contre le registre Rust, édition
  des prédéfinis conservée et restauration non destructive des manquants.
- **Interface de gestion des rôles** (`SubagentTemplatesDialog`) accessible
  depuis l'onglet Automatisations et depuis le lancement : liste avec badge
  prédéfini, icône, description, budget, outils et modèle ; éditeur complet
  (nom, icône, description, modèle par défaut, prompt, outils, budget, ordre).
  i18n fr/en, Graphite Aurora.
- **Lancement par sélecteur avec recherche** : le dialogue de lancement
  filtre les rôles par nom, description, outil ou modèle, affiche pour chacun
  budget/outils/modèle, propose « Sans rôle » (modèle actif, tous outils) et
  transmet `template_id` au backend (`profile_id` historique conservé).
- **Badge rôle + budget n/N + outils live + coût** : `SubagentView` expose
  `template_id/name/icon`, `budget_used/budget_total`, `budget_exhausted`,
  `tokens_in/out`, `cost_usd` et `active_tool`. La pastille du rail montre
  l'icône du rôle, le popover affiche le badge rôle, le budget consommé
  (`n/N`), le coût estimé et l'outil en cours ou le nombre d'outils utilisés ;
  les logs d'outils continuent d'être poussés en direct.
- **Budget strict** : la boucle s'arrête après exactement `max_iterations`
  appels modèle ; les appels d'outils de la dernière itération sont traités
  sans appel LLM supplémentaire, le budget atteint est marqué
  (`budget_exhausted`) et affiché « Budget atteint ».
- **Parallélisme réglable de 1 à 8** : réglage persistant
  `subagents.maxParallel` (défaut 4, borné 1–8), sélecteur dans le dialogue
  de lancement, commandes `subagent_max_parallel_get/set`, refus explicite
  au-delà de la limite avec le compte réel.
- **Garde-fous Rust prioritaires** : allowlist des outils d'un template
  appliquée à la construction des définitions **et** revérifiée avant chaque
  exécution (`tool_allowed_for_profile`, liste vide ou `__none__` = aucun
  outil) ; un appel hors allowlist est journalisé `blocked` sans exécution.
  Les approbations et la liste noire restent prioritaires (une approbation
  persistante ne contourne pas `write_file` en liste noire : la demande
  d'approbation est affichée et un refus n'exécute rien) ; l'outil en cours
  est exposé en direct. Les automatisations utilisent la même allowlist.

### Preuves réelles et vérifications

- **Preuve réelle Jalon 2** contre une copie de la base v19 migrée en v20 et
  un modèle DeepSeek réel relayé par le provider local de preuve :
  `GLM_PROOF_DB=… GLM_PROOF_PROVIDER=proof-bot-provider GLM_PROOF_MODEL=deepseek/deepseek-chat cargo test -p glm-desktop manual_specialized_subagent_real_proof -- --ignored --nocapture`
  - `version=20`, `templates=10` (10 prédéfinis), liste `dev-senior` →
    `architecte` ;
  - lancement réel du rôle `relecteur-code` via `SubagentManager::spawn` sur
    un dépôt Git temporaire en worktree : sortie
    `role=Some("Relecteur de code") icon=Some("eye") statut=done budget=2/12 cout_usd=0.000547 tokens=1789/58 outils=["read_file:done"] budget_atteint=false`,
    la réponse contient le contenu exact du fichier lu par l'outil
    `read_file` (outil réellement exécuté), coût et budget persistés dans la
    vue ;
  - parallélisme relu à `8` après enregistrement du réglage.
- **Tests Rust ciblés** (`cargo test -p glm-desktop --lib subagents::tests`) :
  8/8 verts (1 preuve réelle ignorée par défaut) — budget strict 3 appels
  pile avec `budget_exhausted`, coût et tokens comptabilisés ; appel
  `write_file` hors allowlist `read_file` bloqué sans création de fichier ;
  `write_file` en liste noire déclenche une approbation malgré une
  approbation persistante et un refus laisse le fichier absent ; rôles
  présents, résolution template, bornes 1–8 et refus au-delà du réglage.
- **Base de données** (`glm-memory`) : 68 tests verts dont presets denses
  (10 rôles, ≥7 lignes de prompt, restauration non destructive), CRUD custom,
  nom unique, validation prompt/budget, persistance des templates.
- **Frontend** : tests Vitest ajoutés pour le dialogue de rôles (création,
  validation, suppression/restauration), le lancement (recherche, sélection,
  parallélisme), le panneau (badge rôle, budget n/N, coût, outil en cours,
  budget atteint) et le store (chargement tolérant, CRUD, borne 1–8).
- **E2E Playwright** `e2e/subagents.spec.ts` étendu (1024 px et 720 px) :
  badge rôle, budget `3/20`, coût `$0.0100`, outils live et état « Budget
  atteint » `12/12` visibles sans débordement horizontal.
- **`pnpm check` vert** : typecheck, 229 tests Vitest, `cargo fmt --check`,
  clippy `-D warnings`, tests Rust du workspace (dont `glm-memory` 68,
  `glm-desktop` 189 + 11 ignorés) et 10 tests E2E Playwright.

### Corrigé

- **Saisie du modèle d'endpoint (Flotte)** : le champ `ModelInput` ne
  resynchronise plus sa valeur locale au montage, ce qui pouvait écraser une
  frappe très précoce sous charge et rendre le test `FleetAgents` instable.
  Seules les vrais changements de la valeur parente mettent à jour le
  brouillon.

### Limites explicites

- Le coût affiché est une **estimation** calculée à partir des prix
  indicatifs du catalogue local (DeepSeek, Claude, Gemini, GPT-4o, etc.) ;
  il vaut `0.0000` pour un modèle local ou inconnu, faute de tarification
  fournie par le provider.
- Un template hérite du **provider** de la session active et ne surcharge que
  le `default_model` ; le sélecteur de provider par rôle n'est pas exposé
  (les profils historiques conservent leur provider propre pour les
  automatisations).
- Les rôles prédéfinis supprimés sont réinsérés au démarrage suivant
  (`INSERT OR IGNORE`) ; la restauration manuelle permet de les récupérer
  immédiatement sans écraser les personnalisations.
- La preuve réelle dépend de la disponibilité du provider DeepSeek et de la
  clé temporaire au trousseau ; elle reste ignorée par défaut dans
  `pnpm check`, comme la preuve Jalon 1.
- Packaging : paquet local reconstruit et installé pour vérification ; dépôt alternatif
  non soumis (pas de compte), Nix et Flathub non construits (outils absents).

## [2.5.0] — 2026-12-15

### Ajouté — Botothèque complète (Jalon 1)

- **12 bots prédéfinis denses et restauration non destructive.** GLM, Coder,
  Researcher, Rédacteur, Traducteur, Analyste de données, Sécurité, Tuteur,
  Coach CV / entretien, Brainstorm, DevOps et Chef de produit ont des personas
  complètes (règles, format, exemples). La suppression d'un prédéfini est
  autorisée (sessions réattribuées) et « Restaurer les prédéfinis » réinsère
  les manquants sans jamais écraser une personnalisation.
- **Provider, modèle, outils, compétences, mémoire et paramètres par bot.**
  `bot_target` fait primer le provider et le modèle du bot sur la sélection
  globale ; les allowlists d'outils et de compétences sont appliquées en Rust
  dans le registre d'outils, le prompt système et le matching automatique
  (convention : `[]` = tout, `["__none__"]` = rien, sinon liste explicite).
  La température, `max_tokens` et `top_p` sont transmis via
  `provider.chat_with_options(SamplingOptions)` pour tous les protocoles.
- **Mémoire par bot séparée.** Table `memories` filtrée par `bot_id`, avec
  activation/désactivation (`memory_enabled`), recherche, ajout, édition,
  épinglage et effacement ; `user_memories` reste totalement distincte et
  n'est jamais fusionnée ni supprimée avec la mémoire d'un bot.
- **Statistiques par bot** (messages, tokens entrée/sortie, coût, providers,
  dernière utilisation) calculées depuis SQLite et affichées sur les cartes et
  dans l'éditeur.
- **Cycle de vie sans secret** : duplication, export JSON `glm-bot` v1 sans
  token ni mémoire, import avec prévisualisation, détection de conflit par id
  ou nom et choix explicite **Écraser** (même id) ou **Dupliquer** (nouveau
  bot renommé).
- **Voix Piper par bot** : `voice_id` optionnel dans l'éditeur (voix installées
  listées par `list_piper_voices`), priorité sur la voix globale pour la
  lecture au fil de l'eau, le mode conversation et le bouton « Lire » d'un
  message. `glm doctor` signale explicitement Piper ou voix `.onnx` manquants.
- **UI Botothèque enrichie** : cartes avec provider · modèle effectif, badges
  prédéfini/mémoire, statistiques, actions voir/effacer la mémoire, duplication,
  export, restauration, import ; éditeur en sections (provider/modèle, outils,
  compétences avec recherche, mémoire, paramètres, voix, stats) et dialogue
  mémoire complet (édition, épinglage). i18n fr/en et CSS Graphite Aurora,
  grille adaptative 1024→1920 px.
- **Migration SQLite unique de la mission : v19 → v20.** Colonnes `bots`
  (`provider_id`, `memory_enabled`, `temperature`, `max_tokens`, `top_p`,
  `voice_id`, `status`), colonnes `memories` (`pinned`, `updated_at`), table
  `subagent_templates` + index (réutilisée par le Jalon 2, sans seconde
  migration). `ALTER` conditionnels par `PRAGMA table_info` et rejeu
  idempotent. Plan initial : `docs/MIGRATION_V20.md`.

### Preuves réelles et vérifications

- **Migration sur copie de la base réelle v19** (`/tmp/opencode/bots-mission/glm-before.db` → copie) :
  `GLM_TEST_DB=… cargo test -p glm-memory manual_migrates_copy -- --ignored --nocapture`
  affiche `version après migration : 20`, `0 document(s) lisible(s)` ; avant
  `providers=5 sessions=0 messages=0 bots=3 settings=23`, après
  `providers=5 sessions=0 messages=0 bots=12 settings=23`,
  `subagent_templates` présente, 12 bots prédéfinis. La base réelle
  `/home/azero/.local/share/glm-desktop/glm.db` n'a pas été modifiée
  (SHA256 identique avant/après : `3a0881cb…f8cd9af`).
- **Preuve réelle Jalon 1 (a→h)** contre une copie de la base v19 et un
  provider OpenAI-compatible local relayé vers un vrai modèle DeepSeek
  (proxy journalisant modèle/outils/paramètres, clé temporaire au trousseau) :
  `GLM_PROOF_DB=… GLM_PROOF_LOG=… cargo test -p glm-desktop manual_bot_library_real_proof -- --ignored --nocapture`
  - (a/g) `model="deepseek/deepseek-chat"`, réponse `"OK"`, requête HTTP
    enregistrée `temperature=0.25 top_p=0.75 max_tokens=64` ;
  - (b) `web_search` activé : outil exposé et exécuté réellement (résultats
    `source deepseek`) ; désactivé : requête modèle avec
    `outils_envoyés=["read_file"]` (aucun `web_search`) ;
  - (c) allowlist compétences : sur une requête « revue de code + revue de
    sécurité + traduction », seuls `["revue-code"]` sont retenus ;
  - (d) mémoire du bot : avant effacement la réponse réelle est `"Pixel"`,
    après `clear_bot_memories` elle est `"je ne sais pas"`, tandis que la
    mémoire utilisateur reste conservée dans le prompt ;
  - (e) export/import : conflit d'id détecté, copie importée avec les mêmes
    réglages et 0 mémoire, écrasement explicite validé, aucune chaîne secrète
    ni mémoire dans le JSON ;
  - (f) presets : 12 bots, suppression de `tuteur`, restauration `1`, persona
    personnalisée de `brainstorm` conservée ;
  - (g) golden tests Rust `cargo test -p glm-llm sampling` : 8/8 verts
    (OpenAI, Anthropic, Google, Ollama, détection des options non supportées) ;
  - (h) redémarrage : fermeture/réouverture SQLite, version 20, bot
    `provider=proof-bot-provider modèle=deepseek/deepseek-chat` persisté,
    mémoire du bot persistée.
- **Tests automatisés** : `pnpm check` vert — 222 tests Vitest (dont
  `BotLibrary.test.tsx` : cartes/stats/mémoire, duplication/export, import en
  conflit, restauration, éditeur complet, CRUD mémoire par bot), clippy
  `-D warnings`, tests Rust du workspace (dont `glm-memory` 66, `glm-desktop`
  181 + 10 ignorés, allowlists outils/skills, `bot_target`, mémoire bot,
  export sans secret, `sampling_for_bot`, voix prioritaire par bot, migration
  v20 idempotente) et 10 tests Playwright E2E (4 résolutions 1024→1920).

### Limites explicites

- La voix par bot nécessite `piper` et une voix `.onnx` installée ; sans
  configuration TTS, le sélecteur reste visible mais la lecture est
  indisponible et `glm doctor` l'indique (pas de voix générée ni téléchargée
  automatiquement).
- L'export/import ne transporte volontairement ni mémoire, ni statistiques,
  ni secret ; un import référençant un provider inconnu est refusé avec un
  message explicite.
- La preuve réelle utilise un proxy local de journalisation devant le modèle
  DeepSeek configuré (le modèle, les paramètres et les outils effectivement
  envoyés sont observés) et SearXNG/DeepSeek pour `web_search` ; les tests
  réseau dépendent de la disponibilité des providers et restent ignorés par
  défaut dans `pnpm check`.
- Packaging : paquet local construit et installé pour vérification ; dépôt alternatif non
  soumis (pas de compte), Nix et Flathub non construits (outils absents).

## [2.4.1] — 2026-12-15

### Corrigé

- **Affichage du témoin (rail) des sous-agents dans le chat.** La capsule
  flottante en haut à droite laissait apparaître le texte de la conversation
  à travers son fond en verre (`background: --glass-bg` + `opacity: 0.86` sur
  la barre, donc aussi sur ses enfants) et coupait la deuxième pastille à
  mi-forme dans un conteneur `overflow-x: auto` borné à 420 px.
  - Fond désormais **opaque** (`--bg-1`, bordure `--border-strong`, ombre
    `--shadow-2`) et suppression de l’opacité atténuée : plus de texte
    « installé » / « non lancé » visible sous les pastilles.
  - Largeur maximale portée à `min(560px, 100% - 2 gouttières)` et pastilles
    `flex: 0 1 auto; min-width: 0` : chaque pastille reste entière (arrondie,
    texte tronqué par ellipse) au lieu d’être coupée par le débordement caché.
  - Témoins de statut colorés de façon cohérente : `done` en vert
    (`--success`), `queued` en ambre (`--warning`), en plus de `running`
    (vert pulsé) et `failed`/`stopped` (rouge).
  - Nouveau test E2E Playwright `e2e/subagents.spec.ts` (1024 px et 720 px) :
    fond opaque, opacité 1, aucune pastille coupée, aucun débordement
    horizontal, couleurs des témoins `failed`/`done` distinctes. Store
    `subagents` exposé uniquement au point d’entrée E2E (`?e2e=1`).

## [2.4.0] — 2026-12-15

### Ajouté

- **Flotte : routage fournisseur/modèle vérifié et étendu à tous les agents
  routables.** Chaque agent routable expose désormais un sélecteur
  **fournisseur** *et* un sélecteur **modèle** (détection
  `list_provider_models`, saisie libre en repli), persistés par identifiant
  d'agent (`fleet.agentEndpoint.<id>`) au redémarrage.
  - **12 builtins routables** sur les 24 du registre : 7 installés et prouvés
    en conditions réelles (`claude-code`, `opencode`, `codex`, `gemini`,
    `aider`, `hermes`, `dsh`) + 5 documentés par les sources officielles mais
    binaires absents localement (`goose`, `qwen`, `copilot`, `iflow`, `kimi`).
  - **Agents personnalisés** : endpoint API optionnel (fournisseur + modèle)
    dans le dialogue d'ajout/édition et dans « Gérer les agents », injecté en
    variables standard OpenAI/Anthropic/Gemini.
  - **12 builtins non routables** classés et documentés (`amp`, `amazon-q`,
    `crush`, `droid`, `plandex`, `pi`, `openclaw`, `antigravity`, `cursor`,
    `kiro`, `vibe`, `cline`) : badge explicite **« Routage non supporté par cet
    agent »** avec infobulle (compte, authentification persistante ou fichier
    de configuration propriétaire requis). Aucun verdict inconnu : chaque
    builtin est prouvé routable, documenté routable ou documenté non routable
    dans `docs/ADAPTERS.md` (sources officielles par agent).

### Corrigé — preuves avant correction

Chaque correction a été reproduite contre le serveur mock observable
`127.0.0.1:8799` (journal des requêtes : méthode, chemin, modèle, en-têtes
d'authentification masqués `sk-xxx…yy#hash`, aperçu du dernier message) avant
d'être validée par une mission réelle via le code de la flotte.

| Agent | État avant correction (prouvé) | Correction | Preuve après correction (mission via l'app) |
| --- | --- | --- | --- |
| `claude-code` 2.1.341 | Les variables d'environnement ne battaient pas `~/.claude/settings.json` (`ANTHROPIC_BASE_URL`/`ANTHROPIC_MODEL` utilisateur) : le run partait vers la passerelle locale de l'utilisateur, modèle `deepseek/deepseek-v4-pro`, sans toucher le serveur mock | `CLAUDE_CONFIG_DIR` isolé généré (0700) avec `settings.json` **0600** (URL + modèle, **aucune clé**) ; `ANTHROPIC_AUTH_TOKEN` par env ; `ANTHROPIC_API_KEY` et `CLAUDE_CODE_OAUTH_TOKEN` vidés | `POST /v1/messages`, modèle `mock-claude`, clé fournisseur B `sk-bra…22#4346287256`, env `/proc` masqué capturé |
| `opencode` v2.5.1 | Ancien schéma singulier `provider`/`npm`/`options` ignoré ; le serveur d'arrière-plan partagé ignorait aussi `OPENCODE_CONFIG_CONTENT` ; aucune requête mock | Configuration V2 `providers` pluriel + `package` (`@opencode/ai/providers/openai-compatible`, `anthropic`, `google`) + `settings.baseURL`/`apiKey: "{env:GLM_FLEET_API_KEY}"` + `models` ; `--standalone` injecté avant `run` | `POST /v1/chat/completions`, modèle `mock-opencode`, clé A `sk-alp…11#227876c1f4`, `--standalone` dans la cmdline, aucun secret dans le JSON |
| `codex` 0.177.3 | `codex exec --json --full-auto` échoue immédiatement (`unexpected argument '--full-auto'`), et `~/.codex/config.toml` imposait `model_provider="gateway"` vers `127.0.0.1:4000` | Template valide `codex exec --json --ignore-user-config --skip-git-repo-check --sandbox workspace-write` ; provider dédié par `-c model_provider="glm-fleet"`, `base_url`, `env_key="GLM_FLEET_API_KEY"`, `wire_api="responses"`, `approval_policy="never"` ; clé uniquement en env | `POST /v1/responses`, modèle `mock-codex`, clé A `sk-alp…11#227876c1f4`, cmdline sans secret ; worktree git et diff vérifiés |
| `gemini` 0.73.0 | Sans `--skip-trust`, sortie 55 (`Gemini CLI is not running in a trusted directory`) hors dossier de confiance | `--skip-trust` ajouté au template ; `GOOGLE_GEMINI_BASE_URL`, `GEMINI_API_KEY`, `GOOGLE_API_KEY` vidé, modèle par `-m` | `POST /v1beta/models/mock-gemini:streamGenerateContent?alt=sse`, clé C `x-goog-api-key: sk-cha…33#30a536ff56`, réponse `OK` |
| `aider` 0.86.2 | Fonctionnait déjà (contrôle positif) ; `OPENAI_API_BASE`/`OPENAI_API_KEY` + `--model openai/…` | Conservé ; sélecteur modèle visible | `POST /v1/chat/completions`, modèle `mock-aider`, clé A `sk-alp…11#227876c1f4`, fichier/diff vérifiés |
| `hermes` 1.0.4 | `OPENAI_BASE_URL`/`OPENAI_API_KEY`/`HERMES_MODEL` seuls échouaient (`ProviderNotConfiguredError: No LLM provider configured`) ; avec `--provider custom`, la configuration utilisateur `model.provider: openrouter` gagnait et le gateway partagé n'avait pas la clé (en-tête envoyé : `Bearer no-key…ed`, clé ignorée) | Template `hermes chat --yolo -q` ; home Hermes isolé persistant (cache app, 0700) avec `config.yaml` **0600** déclarant `providers.glm-fleet` (`base_url`, `key_cmd: secret-tool lookup service glm-desktop account '<id>'`, `models`) et `model.default` ; clé aussi en env pour la preuve ; `gateway.unmanaged_idle_exit_seconds: 2` | `POST /v1/chat/completions`, modèle `mock-hermes`, clé D `sk-del…44#203330d91a`, fichier `mode=600 has_secret=false` ; mise à jour du choix fournisseur/modèle relue au run suivant (config réécrite) |
| `dsh` 0.3.0-rc.2 | Aucun routage fournisseur (auth/credentials propres uniquement) | `DSH_HOME` temporaire isolé + `--patch` vers `patch.yml` **0600** : `providers.glm-fleet` avec `apiKeyEnv: GLM_FLEET_API_KEY`, `api` selon le protocole (`openai-completions`, `anthropic-messages`, `google-generative-ai`), `baseURL`, `models`, `agent-default-model` ; dossier supprimé après le run | `POST /v1/chat/completions`, modèle `mock-dsh`, clé D `sk-del…44#203330d91a`, fichier `mode=600 has_secret=false`, dossier temporaire nettoyé |
| Agent personnalisé | Aucun sélecteur fournisseur/modèle, aucun endpoint injecté | Sélecteurs optionnels (galerie + dialogue), liaison routable `EndpointBinding::custom()`, variables standard OpenAI/Anthropic/Gemini, test du bouton **Tester** avec endpoint | Script custom exécuté via l'app : `POST /v1/chat/completions`, modèle `mock-custom`, clé D `sk-del…44#203330d91a`, `resultat.txt` créé, diff worktree 1 fichier |

### Sécurité et isolation des jetons

- **Une seule clé par run** : la campagne E2E utilise 4 fournisseurs distincts
  A/B/C/D avec 4 clés différentes ; chaque requête mock porte exactement le
  hachage de la clé du fournisseur sélectionné pour cet agent (jamais la clé
  d'un autre fournisseur). Les clés des fournisseurs de test sont supprimées
  du trousseau à la fin.
- **Aucun secret en clair dans les fichiers générés** : `settings.json`
  (Claude), `config.yaml` (Hermes) et `patch.yml` (DSH) sont créés en **0600**
  dans des dossiers **0700** ; ils référencent la clé via
  `{env:GLM_FLEET_API_KEY}`, `key_cmd: secret-tool …` ou `apiKeyEnv`. Aucun
  argument de commande ne contient la clé (vérifié sur les cmdlines
  observées).
- **Preuve `/proc/<pid>/environ`** : pour chacun des 7 builtins installés, les
  préfixes masqués des variables injectées ont été relevés dans
  l'environnement des processus enfants réels (ex. `GLM_FLEET_API_KEY=sk-alp…11`,
  `GEMINI_API_KEY=sk-cha…33`, `OPENAI_API_KEY=sk-alp…11`) sans jamais journaliser
  le secret complet.
- **Contrôle positif/négatif** : sans fournisseur sélectionné, `endpoint_plan`
  et le résumé effectif sont vides (aucune injection) ; un réglage résiduel sur
  un agent non routable est ignoré (test Rust dédié).

### Ajouté — badge de run et persistance

- **Migration SQLite v19** : colonnes `provider_id`, `provider_name`, `model`
  ajoutées à `agent_runs` (nullables, runs et données existants préservés ;
  migration testée depuis une base v18 réelle).
- **Badge kanban** : chaque carte `AgentRun` affiche le fournisseur et le
  modèle effectifs (`Ma passerelle · glm-4.6`) ou « Configuration par défaut de
  l'agent », avec infobulle. Le run enregistre le nom du fournisseur au moment
  du lancement.
- **Redémarrage** : configuration relue par identifiant d'agent ; test E2E avec
  fermeture/réouverture de la base et nouvelle instance `AppState`, puis
  mission Codex toujours routée vers le fournisseur A.

### Couverture réelle et limites

- **7 builtins installés prouvés en réel** : `claude-code`, `opencode`,
  `codex`, `gemini`, `aider`, `hermes`, `dsh` (missions micro réelles via
  `fleet::start_fleet`, sortie `OK`, statut `done`, badge fournisseur/modèle).
- **5 builtins routables documentés** (`goose`, `qwen`, `copilot`, `iflow`,
  `kimi`) : variables officielles injectées et testées par tests Rust
  unitaires ; binaires absents de cette machine, donc **pas de mission réelle
  locale** (limite explicite, pas un verdict inconnu).
- **12 builtins non routables documentés** : badge explicite + sources
  officielles dans `docs/ADAPTERS.md`.
- **Validation réelle** : mission 3 agents (`codex`, `opencode`, agent
  personnalisé) sur dépôt git temporaire en worktrees isolés (diff
  `resultat.txt` pour le custom), non-régression mode direct sur dossier non
  git, puis redémarrage.
- **Base réelle préservée** : sauvegarde antérieure vérifiée identique
  (5 providers, 6 réglages flotte dont 5 endpoints, 0 run) ; migration v19
  testée sur copie (providers et endpoints conservés, colonnes v19 présentes,
  version 19) ; restauration effectuée et vérifiée — la base réelle restaurée
  est identique octet pour octet à la sauvegarde (`sha256 c20cb0e7…`, version
  18, 5 providers, 0 run) ; la restauration sur copie est également identique.
- **Hermes** : le premier run initialise son runtime isolé dans le cache
  applicatif (`~/.cache/glm-desktop/fleet/hermes`, ~20 s) ; les suivants
  réutilisent ce cache et mettent à jour `config.yaml` (0600). Le gateway
  auto-démarré sort après 2 s d'inactivité.
- **Packaging dépôt alternatif** : somme SHA256 de l'archive du tag v2.4.0 non encore
  publiable avant le tag ; `recette de dépôt alternative (retirée)PKGBUILD` utilise `SKIP` en attendant
  `updpkgsums` après publication (le paquet local et l'AppImage sont construits
  depuis le checkout, sans tarball).

### Tests

- **Rust (`glm-agents`)** : tests par adaptateur (`endpoint::tests`) —
  OpenCode V2 + `--standalone` + paquet selon protocole, Codex `-c` sans secret
  dans argv, Claude `CLAUDE_CONFIG_DIR`/`settings.json` 0600, Gemini
  `--skip-trust`/env, Aider préfixe `openai/`, Goose hôte/chemin, Qwen,
  Hermes `config.yaml` 600 `key_cmd`, DSH `patch.yml` 600 `apiKeyEnv` +
  protocoles, agent personnalisé OpenAI/Anthropic/Gemini, normalisation Ollama
  `/v1`, liste des 12 non routables, 12 routables avec capacités.
- **Rust (`glm-memory`)** : migration v19 depuis une base v18 avec run
  existant conservé + colonnes effectives persistées.
- **Rust (`glm-desktop`)** : matérialisation de fichiers 0600/dossier 0700 sans
  secret, contrôle négatif sans endpoint, persistance fournisseur/modèle par
  agent après réouverture de base.
- **Vitest (`FleetProviderRouting.test.tsx`)** : sélecteurs fournisseur +
  modèle présents sur les 12 builtins routables et l'agent personnalisé,
  badge « Routage non supporté par cet agent » + infobulle sur les 12 non
  routables, dialogue personnalisé (sauvegarde `set_agent_endpoint`), badge de
  run fournisseur · modèle et badge par défaut. Tests existants mis à jour.
- **Validation manuelle E2E** : test Rust ignoré
  `manual_fleet_routing_e2e` (serveur mock local + trousseau de test) couvrant
  les 7 builtins installés, le custom, la mission 3 agents en worktree, le
  redémarrage, les fichiers 600, le nettoyage des dossiers temporaires et la
  collecte d'environnements `/proc` masqués.
- `pnpm check` vert complet (typecheck, tests UI, fmt, clippy `-D warnings`,
  tests Rust workspace, E2E Playwright).

## [2.3.10] — 2026-12-15

### Ajouté

- **Flotte : adaptateur intégré DSH (DeepSeek Harness) — détection, headless,
  galerie.** Nouveau builtin `dsh` (« DSH (DeepSeek Harness) », binaire `dsh`,
  avatar procédural bleu seed `deepseek-harness`), 24ᵉ adaptateur du registre
  (le registre réel en comptait 23 avant ce correctif, et non 17 : les ajouts
  2.3.5/2.3.6 sont conservés intacts).
  - **Détection** : binaire `dsh` dans le `PATH` + `dsh --version`
    (`0.3.0-rc.2` installé sur la machine) ; carte Installé ou Disponible avec
    hint copiable `npm install -g @deepseek-ai/dsh` et lien
    `https://github.com/deepseek-ai/deepseek-harness`.
  - **Headless vérifié en réel** : `dsh --profile headless --json "{{mission}}"`
    (mission transmise en un seul argument, sans shell ; cwd = dossier de
    travail/worktree existant). `--json` produit des événements NDJSON réels :
    `session`, `status` (`turn_start`/`step_start`/`step_end` avec usage),
    `thinking`, `tool_call`, `tool_result`, `text`, `final`. Le parsing mappe
    le texte et les appels d'outils vers la sortie lisible, ignore les
    événements structurels et affiche les tokens par étape ; `final` n'est pas
    dupliqué. Le format texte par défaut (`answer` sur stdout, diagnostics sur
    stderr) a aussi été constaté en réel.
  - **Auth** : `dsh` gère sa propre authentification (`DEEPSEEK_API_KEY` dans
    l'environnement ou son service de credentials) ; l'adaptateur ne stocke ni
    ne code aucune clé et n'expose pas d'endpoint fournisseur. Sans clé, le
    message réel `dsh: MISSING_CREDENTIAL: … DEEPSEEK_API_KEY …` est conservé
    dans la sortie du run et le lancement échoue proprement (code 1), sans
    crash. Sans binaire, le lancement renvoie le message existant
    `Lancement impossible (dsh)`.
  - **Galerie** : carte dans Installés/Disponibles (patron existant), version,
    badge, toggle de flotte, documentation et hint copiable.

### Limites

- L'adaptateur n'injecte pas de clé via le mécanisme d'endpoint fournisseur :
  `dsh` lit `DEEPSEEK_API_KEY` dans l'environnement du processus GLM Desktop
  (ou sa configuration/credentials locale), conformément à sa documentation.
- Les événements NDJSON inconnus d'une future version de `dsh` retombent sur
  l'affichage brut de la ligne (pas de perte silencieuse).

### Tests

- Rust (`glm-agents`) : DSH présent dans le registre (24 builtins uniques),
  faits vérifiés (nom, binaire, template, NDJSON, hint, doc, avatar), rendu du
  template avec guillemets/`$`/`;` en un seul argument, détection binaire
  présent (script temporaire `0.3.0-rc.2`) / absent, parsing des lignes NDJSON
  réelles (session/status/thinking/tool_call/tool_result/step_end/text/final),
  conservation de l'erreur réelle d'auth, absence de liaison endpoint.
- Vitest (`FleetAgents.test.tsx`) : carte DSH installée (groupe Installés,
  version, badge, documentation, avatar bleu `#61d7ff`, toggle) et disponible
  (groupe Disponibles + compteur, badge Disponible, hint copiable dans le
  presse-papiers, documentation).
- Validation réelle : mission headless `dsh` sur dossier temporaire (fichier
  `test.txt` créé, réponse `OK`, événements NDJSON complets) ; mission Flotte
  réelle visible dans le kanban (sortie lisible, fichier créé) ; mission
  OpenCode sur dépôt git toujours en worktree (non-régression).

## [2.3.9] — 2026-12-15

### Corrigé

- **Impossible d'ajouter un 5ᵉ provider : un existant disparaissait
  silencieusement.** Aucune limite à 4 n'existait dans SQLite, l'API ou l'UI :
  `list_providers` n'a pas de `LIMIT`, la table `providers` est une simple liste
  de lignes à clé primaire `id` et aucun plafond de providers actifs n'était
  codé. Le blocage venait d'une collision d'identifiant à la création :
  - `apps/desktop/src/components/SettingsView.tsx:234-241` (commit `994b236`)
    transformait le nom du catalogue en slug : « Personnalisé » donnait
    l'identifiant fixe **`personnalise`** ;
  - `SettingsView.tsx:170` envoyait cet identifiant à `save_provider` lors de
    l'ajout (`id: provider?.provider.id ?? catalogId`) ;
  - `crates/glm-memory/src/lib.rs:4212-4219` faisait un
    `INSERT ... ON CONFLICT(id) DO UPDATE`, donc la 5ᵉ création mettait à jour
    la ligne `personnalise` existante (Nvidia) au lieu d'en créer une nouvelle.
  La base restait donc à 4 lignes (`ollama-local`, `deepseek`, `openrouter`,
  `personnalise`), l'ancien provider disparaissait et sa clé de trousseau
  restait rattachée au même identifiant. Reproduction sur copie de la base
  réelle : ajout d'un 5ᵉ personnalisé → `COUNT` avant/après = 4, la ligne
  `personnalise` passe de « Nvidia » à « Cinquieme », les trois autres sont
  inchangées.

### Correction

- **Création pure séparée de la modification** :
  - `Db::create_provider` (`crates/glm-memory/src/lib.rs`) fait un `INSERT`
    simple, sans `ON CONFLICT`. L'identifiant suggéré par le catalogue n'est
    conservé que s'il est libre ; sinon un identifiant unique suffixé est
    généré. Les providers personnalisés n'ont plus d'identifiant fixe : ils
    reçoivent un UUID à la création, stable ensuite, et chaque provider garde
    son propre compte de trousseau (clé par `provider.id`).
  - `Db::update_provider` fait un `UPDATE` ciblé et refuse un identifiant
    inconnu (plus d'upsert caché) ; `created_at` et `id` restent stables.
  - Nouvelle commande Tauri `create_provider` utilisée uniquement par
    « Ajouter un provider » ; `save_provider` est réservée à « Modifier »,
    l'activation/désactivation et l'effacement de clé.
- **Catalogue** : `ProviderCatalogEntry` porte désormais un `id` explicite
  (`deepseek`, `openrouter`, …) et `null` pour « Personnalisé ». Le frontend
  n'invente plus de slug. Ajouter deux fois un même preset crée deux providers
  distincts sans toucher au premier.
- **UI** : compteur « N providers » visible à côté de « Providers configurés »,
  bouton « Ajouter un provider » toujours actif, liste des providers inchangée
  et défilante avec le contenu des réglages. Le `ModelPicker` continue de
  lister tous les groupes de modèles des providers activés, sans troncature.
- **Aucune migration SQLite** : le schéma de stockage (une ligne par provider,
  clé primaire `id`) convenait déjà ; la base réelle et toutes ses données
  restent intactes.

### Récupération des données

- La table `providers` de la base réelle contient **exactement 4 lignes** :
  `ollama-local`, `deepseek`, `openrouter`, `personnalise` (Nvidia). Les
  providers écrasés n'existent plus sous forme de ligne ; aucun fichier de
  sauvegarde `glm.db` n'a été trouvé. L'analyse `.recover` et les chaînes du
  WAL ne montrent que ces 4 lignes ; les lignes écrasées ne sont pas
  récupérables techniquement. Aucune donnée de la base réelle n'a été modifiée
  pendant le diagnostic (sauvegarde préalable dans `/tmp/opencode/providers-diag/`).
- **Ollama** : `main` et l'application installée (2.3.8) incluent bien le
  provider intégré `ollama-local`. La suppression d'Ollama (2.4.0, commit
  `47e40e1`) a été annulée par le revert `4a43ed5` qui a restauré la v2.2.0
  avec Ollama ; le CHANGELOG le reflète. La ligne `ollama-local` réelle
  (`is_builtin=1`, activée) a été laissée intacte.

### Tests anti-régression

- **Rust** (`crates/glm-memory`) :
  `provider_integrity_creation_illimitee_et_persistante` crée 6 providers avec
  des identifiants suggérés en collision, vérifie à chaque étape que les
  providers existants sont identiques (snapshot avant/après), recharge la base
  depuis le disque et retrouve les 6, vérifie l'unicité des identifiants
  (slots de trousseau distincts), la stabilité `id`/`created_at` à la
  modification, l'isolation des autres lignes et le refus d'un id inconnu.
  `catalog_uses_stable_ids_and_no_fixed_id_for_custom` verrouille le catalogue.
- **Vitest** : `ProvidersIntegrity.test.tsx` reproduit l'ajout d'un 5ᵉ puis d'un
  6ᵉ provider via l'UI ; il **échouait sur l'ancien code** (`length 4` au lieu
  de `5`, Nvidia écrasé) et passe après correction, avec vérification du
  compteur « 6 providers », de l'activation et de la présence des 6 modèles dans
  le `ModelPicker`. Les 210 tests UI passent.

## [2.3.8] — 2026-12-15

### Corrigé

- **Colonnes des tableaux Markdown écrasées dans une conversation étroite.**
  Deux règles de `chat.css` se combinaient : `.markdown { overflow-wrap:
  anywhere }`, hérité par les cellules, ramenait le min-content de chaque mot à
  un caractère, et `.markdown table { width: 100% }` forçait le tableau dans la
  largeur du panneau en distribuant tout l'espace aux colonnes de détail. Le
  résultat était une première colonne réduite à un caractère par ligne
  (« Éta/pe », « Pa/qu/et », « SH/A2/56/SU/MS »).
  Le tableau s'ajuste désormais à son contenu (`width: auto; min-width: 100%`),
  les cellules coupent sur les seules bornes de mots (`overflow-wrap:
  break-word`, les jetons trop longs comme les empreintes SHA256 restant
  coupés et confinés dans leur cellule), en-têtes et cellules sont alignés en
  haut, et la contrainte de largeur ne retombe plus que sur les colonnes
  au-delà de la première.
- **Test de non-régression** (`apps/desktop/e2e/tables.spec.ts`) : deux tests
  dans Chrome réel mesurent le nombre de lignes occupées par cellule et
  l'absence de débordement. Ils échouent sur l'ancien CSS (« Étape » sur deux
  lignes) et passent avec le correctif.

## [2.3.7] — 2026-12-14

### Corrigé

- **Gel « L'application ne répond plus » pendant le travail d'un agent.** En
  Tauri 2, une commande déclarée synchrone s'exécute sur le thread principal,
  c'est-à-dire sur la boucle GTK qui redessine la fenêtre : celles qui font de
  l'E/S bloquante (base SQLite, disque, sous-processus) figeaient l'interface
  pendant toute l'opération, d'autant plus longtemps que la machine était
  chargée par l'agent. Ces commandes passent en `#[tauri::command(async)]`
  (pool tokio). Seules quatre commandes restent sur le thread principal, comme
  l'exige leur implémentation : `open_browser_preview`, `browser_current_url`,
  `app_info` et `restart_app`.
- **Sous-processus sur le pool bloquant dédié** : `hardware_info`
  (`nvidia-smi`), `run_doctor` et `run_benchmark` (CLI `glm doctor`),
  `detect_agents` (détection des CLI, un processus par outil) et `start_fleet`
  (`git worktree add`) passent par `spawn_blocking` et ne consomment plus un
  worker du pool asynchrone.
- **Clôture de run hors du worker tokio** : le diff Git et l'écriture en base
  de la sortie complète (`finish_agent_run`) sont déplacés sur le pool bloquant.
- **Troncature des sorties de run en temps linéaire** — nouveau module
  `output.rs`. Les quatre boucles de lecture (`fleet`, `subagents`,
  `background`, `automations`) tronquaient le tampon en comptant les caractères
  avec `chars().count()` à chaque ligne ou jeton reçu : sur un tampon pouvant
  atteindre 150 000 caractères, le coût devenait quadratique et saturait le
  worker de lecture. `trim_tail` raisonne en octets sans parcours du tampon
  (coût amorti constant par octet écrit, coupe sur frontière de caractère) ;
  `keep_last` conserve un comptage exact en caractères pour les résumés courts.
- **SQLite : attente de 5 s au lieu d'un échec immédiat.** `busy_timeout` est
  fixé à 5 s à l'ouverture de la base (`glm_memory::Db::prepare`), ce qui
  absorbe la contention entre l'écriture périodique de la sortie d'un run et
  les lectures concurrentes, là où l'application renvoyait `SQLITE_BUSY`.

### Tests

- `output.rs` : 6 tests unitaires (troncature, frontières UTF-8, sorties plus
  courtes que la borne, absence de parcours dans le cas courant).
- `glm-memory` : test de non-régression
  `attend_au_lieu_d_echouer_sur_base_verrouillee`.

## [2.3.6] — 2026-12-14

### Modifié

- **Retrait de l'adaptateur `auggie`** : l'Augment Code CLI ne fait plus partie
  du registre, qui compte désormais **23 adaptateurs** intégrés. L'outil
  s'authentifie uniquement par compte (`~/.augment/auth.json` +
  `~/.augment/models.json`) et n'expose aucune variable d'environnement d'URL
  de base : il ne pouvait pas être lié à un fournisseur arbitraire. Le reste
  du registre est inchangé.

### Corrigé

- Documentation (`docs/ADAPTERS.md`, README) alignée sur 23 adaptateurs et sur
  la liste des agents liés à leur propre compte.

## [2.3.5] — 2026-12-14

### Ajouté

- **Flotte de 24 adaptateurs** : dix CLI rejoignent le registre —
  `hermes` (Hermes Agent), `pi` (Pi Coding Agent), `openclaw`,
  `antigravity` (binaire `agy`), `kimi`, `cursor` (binaire `cursor-agent`),
  `kiro` (binaire `kiro-cli`), `vibe`, `auggie` et `cline`. Chaque commande
  headless, chaque commande d'installation et chaque URL de documentation
  provient de la documentation officielle de l'outil ; les dix sont marqués
  « Validé en conditions réelles : Non » dans `docs/ADAPTERS.md`.
- **Hermes relié à un fournisseur arbitraire** : `OPENAI_BASE_URL`,
  `OPENAI_API_KEY` et `HERMES_MODEL` (référence CLI officielle). Les neuf
  autres restent liés à leur propre compte, faute de variable d'environnement
  d'URL de base documentée (Pi n'accepte un fournisseur personnalisé que via
  `models.json`).
- **Détection automatique des modèles dans la galerie d'agents** : dès qu'un
  fournisseur est choisi pour un agent, la commande Tauri
  `list_provider_models` est appelée et un sélecteur liste les modèles
  détectés (défaut du fournisseur inclus). Une valeur enregistrée hors liste
  reste sélectionnable ; en cas d'échec ou de liste vide, le champ repasse en
  saisie libre avec mention explicite.

### Tests

- `glm-agents` : 24 builtins uniques, 24 entrées de détection, injection
  d'endpoint Hermes, et les 15 agents liés à leur compte (dont les 9 nouveaux)
  sans liaison d'endpoint.
- `FleetAgents.test.tsx` : détection + choix dans la liste, valeur hors liste
  conservée, échec de détection → saisie libre.

## [2.3.4] — 2026-12-14

### Corrigé

- **Témoin de budget intégré au composer** : la pilule « Continuer l'exécution
  (Réinitialiser le budget) » rendue en bouton pleine largeur sous le
  formulaire disparaît. Le compteur d'itérations de la ligne méta devient
  l'action quand le budget est épuisé avec un bilan disponible : même gabarit
  que le badge de checkpoint (20 px, pill), aucune hauteur ajoutée. Le libellé
  complet reste en `title` et `aria-label`, le compteur est masqué en conteneur
  étroit (< 520 px) et l'icône seule est conservée sous 400 px.

### Tests

- `ComposerBudget.test.tsx` (5 tests) : absence de `.budget-resume` et
  `.cta-button`, bouton dans `.composer-meta`, clic → `resume_generation`, chip
  simple si budget non épuisé ou sans bilan, aucune action pendant le streaming.
- `e2e/budget.spec.ts` (2 tests, Chrome réel) : hauteur du composer inchangée,
  bouton ≤ 20,5 px contenu dans la ligne méta, aucun débordement en 1024 et
  720 px.

## [2.3.3] — 2026-12-14

### Ajouté

- **Endpoints API par agent** : les CLI qui acceptent un fournisseur arbitraire
  (`claude-code`, `opencode`, `codex`, `gemini`, `aider`, `goose`, `qwen`)
  reçoivent l'URL, le protocole et la clé du **fournisseur choisi dans
  l'application**, plus un modèle optionnel. La clé reste dans le trousseau
  système (`secrets::load`), jamais en base ; l'injection se fait par variables
  d'environnement (ou `OPENCODE_CONFIG_CONTENT` fusionné avec le pont MCP).
- **Activation individuelle dans la flotte** : interrupteur par agent,
  compteur « N activé(s) dans la flotte », badge « Dans la flotte » /
  « Hors flotte », carte grisée quand l'agent est désactivé, et la mission ne
  propose plus que les agents activés.
- Sélecteur de fournisseur par agent et champ modèle (engagé au blur ou à
  Entrée) dans « Gérer les agents » ; mention « Compte / configuration
  locale » et badge de protocole.
- Nouvelles commandes Tauri `set_agent_enabled` et `set_agent_endpoint`,
  réglages persistés `fleet.disabledAgents` et `fleet.agentEndpoint.<id>`.

### Conservé

- Les agents liés à leur compte (`amp`, `copilot`, `droid`, `iflow`, `crush`,
  `plandex`) ne sont pas supprimés : ils n'acceptent simplement aucune liaison
  d'endpoint.

### Tests

- `cargo test -p glm-agents` : module `endpoint` (6 tests : Qwen, passerelle
  Claude, hôte/chemin Goose, préfixe modèle Aider, fusion OpenCode, agents à
  compte) — 23 tests au total.
- `useFleetStore` : 6 tests (optimisme, restauration sur erreur, endpoint).
- UI : interrupteur, compteur, sélecteur de fournisseur, champ modèle et
  filtrage des agents désactivés en mission.

## [2.3.2] — 2026-12-14

### Modifié

- **Barre de checkpoint compactée** : la bande pleine largeur affichée
  au-dessus du composer (~30 px en permanence, capture à l'appui) devient un
  **badge discret** intégré à la ligne méta déjà présente du composer : icône,
  hash court en monospace et bouton « Restaurer » (icône seule sous 460 px de
  conteneur). Le texte long « Restaurer l'état avant l'exécution » reste en
  infobulle et `aria-label`. **Aucune hauteur ajoutée**, comportement
  d'annulation (`checkpoint_rollback`) inchangé.
- **Rail des sous-agents flottant** : le rail quitte le flux et devient une
  **capsule en verre** ancrée en haut à droite de la zone de chat
  (`.chat-stage`), opaque à 86 % et pleinement visible au survol/focus. Le
  popover de détail s'ouvre désormais **vers le bas** (420 px max, 78 vw).
  Aucune hauteur consommée ; rien n'est rendu sans sous-agent.

### Ajouté

- Clé i18n `composer.restoreCheckpointShort` (FR « Restaurer » / EN « Restore »).
- Test `ComposerCheckpoint.test.tsx` (badge dans la ligne méta, absence de
  l'ancienne barre, annulation, masquage après restauration).

## [2.3.1] — 2026-12-14

### Modifié

- **Bandeau des sous-agents repensé** : l'empilement de cartes au-dessus du
  composer (jusqu'à ~170 px permanents) devient un **rail d'une seule ligne**
  collé au composer et aligné sur `--chat-max` : une pastille par mission
  (point de statut + titre tronqué, 200 px max), compteur global et indicateur
  `n en cours` clignotant, bouton **Lancer** compact (icône seule sous 720 px
  de conteneur). Le détail complet (statut, branche, bouton Arrêter, tâche,
  fichiers/insertions/suppressions, raisonnement, logs d'outils, rapport,
  diff Git et ouverture dans le Studio) s'ouvre dans un **popover flottant**
  ancré au-dessus du rail, sans jamais pousser le chat. Fermeture par clic
  extérieur, `Échap`, bouton `×` ou second clic sur la pastille ; fermeture
  automatique si le sous-agent disparaît du store. Le panneau rend désormais
  `null` quand aucun sous-agent n'est lancé (0 px occupé).

## [2.3.0] — 2026-12-14

### Ajouté

- **Recherche web DeepSeek Harness (`web_search` / `web_fetch`)** :
  - `crates/glm-tools/src/web.rs` centralise la logique : API DeepSeek
    `POST /v1/tools/search` (titre, URL, date, extrait, résumé, score de
    rerank, autorité) et `POST /v1/tools/fetch` (Markdown), avec repli
    SearXNG, Tavily puis Brave et extraction HTML → Markdown locale.
  - Clé DeepSeek lue dans le Secret Service (`deepseek`), jamais en SQLite ni
    dans les logs ; les erreurs amont sont tronquées et expurgées.
  - `web_search` est classé **SAFE** (lecture seule, sans approbation).
    `web_fetch` exige une **approbation réseau** (`outbound` dans la liste
    noire par défaut) et applique une protection **anti-SSRF** : schémas
    http(s) uniquement, refus des identifiants intégrés, de localhost/`.local`/
    `.internal`, des IP privées/loopback/link-local/réservées et des noms qui
    résolvent vers ces plages (chaque redirection est revalidée, HTTPS → HTTP
    refusé). Limite de caractères réglable (`integrations.webFetchMaxChars`,
    20 000 par défaut, 500–200 000).
  - `fetch_url` est conservé comme **alias déprécié** de `web_fetch`.
  - `glm-server` reste pass-through : `web_search` et `web_fetch` sont
    éligibles à `server.toolAllowlist` mais le serveur HTTP ne les exécute
    jamais.
  - Pont OpenCode : `crates/glm-agents` génère `OPENCODE_CONFIG_CONTENT` pour
    déclarer le serveur MCP local `glm-desktop --mcp`, qui expose désormais
    `web_search` et `web_fetch` sans dupliquer la logique. Désactivable via
    `integrations.opencodeWebBridge`.
  - Dialogue de recherche : date, score, site et source affichés ; résumé
    inclus dans les résultats insérés.

## [2.2.2] — 2026-12-14

### Corrigé

- **Barre Effort retirée** du dessus du composer : la zone de saisie retrouve
  sa hauteur et ses espacements d’origine. Le niveau courant reste visible
  discrètement dans le pied du composer (`modèle · Moyen`).
- **Réglage Effort déplacé dans le sélecteur de modèles** : chaque ligne
  (locale et cloud) affiche une petite icône jauge à côté de l’épingle, avec
  une couleur subtile selon le niveau (gris/bleu/violet) et une infobulle.
  Un clic cycle Faible → Moyen → Max sans sélectionner le modèle ; le niveau
  est persisté dans `agent.effort` (SQLite) et appliqué au budget d’itération.
- Le niveau Effort est chargé au démarrage dans l’état global de l’application
  (partagé entre le sélecteur et le pied du composer).

### Vérifié

- Tests UI : absence de la barre et du slider dans le composer, mention
  discrète, icône Effort sur chaque ligne locale/cloud, cycle des 3 niveaux,
  persistance `set_setting`, clic sur l’icône sans sélection du modèle.
- `pnpm check` vert (typecheck, vitest, fmt, clippy, cargo test, 4 E2E).

## [2.2.1] — 2026-12-14

### Ajouté

- **Curseur Effort** dans le composer, avec trois crans persistés
  (`agent.effort`, défaut `medium`) :
  - **Faible** : budget de 5 itérations, `spawn_subagent` retiré des outils
    exposés au modèle ;
  - **Moyen** : budget de 15 itérations, comportement standard ;
  - **Max** : budget de 50 itérations, mémoire persistante injectée même si
    le réglage global est désactivé, checkpoint Git forcé au début de la
    génération, sous-agents autorisés.
- Le libellé et la piste du curseur suivent le thème Graphite Aurora ; le
  budget courant est affiché dans la ligne `Itérations : used/total`.
- Réglages → Général : le budget n'est plus saisi par mode, la section décrit
  les trois niveaux d'effort.

### Vérifié

- Tests Rust : lecture/persistance de `agent.effort`, budgets 5/15/50,
  désactivation de `spawn_subagent` en Faible, mémoire/checkpoint forcés en
  Max.
- Tests UI : niveau persistant affiché, changement enregistré via
  `set_setting`, défaut Moyen.
- Vérification réelle : `EFFORT_DEBUG Low total=5` et
  `Max total=50` dans les logs backend ; capture UI « Effort Faible » /
  « Effort Max » et budget `Itérations : 0/5`.
- `pnpm check` : typecheck, vitest, fmt, clippy, tests Rust et 4 E2E verts.

### Limites

- Le « thinking budget » n'est pas exposé par l'interface `Provider` ; Effort
  Max agit sur le budget, la mémoire, les checkpoints et les sous-agents, pas
  sur un paramètre de raisonnement natif.
- Le budget s'applique à la boucle de chat principale ; les automatisations et
  les sous-agents conservent leurs budgets de profil.

## [2.2.0] — 2026-12-13

### Ajouté

- **Function calling OpenAI relayé, sans exécution serveur** :
  `POST /v1/chat/completions` accepte le tableau `tools`
  (`{"type":"function","function":{name,description,parameters}}`). Le serveur
  valide les définitions, les transmet au provider via
  `Backend::chat(model, messages, tools, options, cancel)`, puis renvoie les
  appels au client. Il **ne possède ni sandbox ni registre d'outils** et ne peut
  donc rien exécuter : l'exécution et les approbations restent côté client.
  - JSON : `choices[0].message.tool_calls[]` avec `id`, `type: "function"`,
    `function.name`, `function.arguments` (chaîne JSON), `content: null` si
    vide, et `finish_reason: "tool_calls"`.
  - SSE : chunks `delta.tool_calls[]` (`index`, `id`, `type`,
    `function.name`, `function.arguments`), puis chunk final
    `finish_reason: "tool_calls"` avec `usage`, puis `[DONE]`.
  - Tour suivant : `role: "tool"` avec `tool_call_id` et `name` devient
    `Message::tool_result` ; un assistant avec `tool_calls` devient
    `Message::assistant_tool_calls`. Un `role: "tool"` sans `tool_call_id` est
    refusé en 400 `invalid_parameter_value`.
- **Validation stricte des outils** : `type: "function"` uniquement, noms
  uniques conformes à `[a-zA-Z0-9_-]{1,64}`, `parameters` JSON Schema **objet**
  (défaut `{"type":"object","properties":{}}`), description ≤ 4 096 caractères,
  **32 outils** et **64 Kio** maximum. Tout champ inconnu dans un outil ou dans
  `tool_choice` renvoie 400 : rien n'est ignoré silencieusement.
- **`tool_choice`** : `auto` et `none` supportés (`none` retire les définitions
  du corps provider) ; `required` et l'objet forçant une fonction précise
  renvoient **400 `unsupported_parameter`** avec un message explicite.
- **Allowlist persistée** : `Réglages → Serveur local → Outils exposés à
  l'API`, stockée dans la table `settings` existante sous
  `server.toolAllowlist` (tableau JSON), **sans nouvelle table ni migration**
  (schéma SQLite toujours v18). Le serveur la lit **au démarrage** ; l'UI
  affiche qu'un redémarrage est nécessaire. Nouveaux commandes Tauri :
  `server_tools_catalog`, `server_tool_allowlist_get`,
  `server_tool_allowlist_set`.
- **Liste noire prioritaire et non contournable** : `run_shell`,
  `run_command`, `run_in_background`, `write_file`, `edit_file`,
  `remove_worktree`, `rollback_to_checkpoint`, `merge_worktree`,
  `create_worktree`, `spawn_subagent`, `browser_evaluate`, `screenshot`,
  `generate_image`, `save_memory`, `browser_click`, plus tout préfixe
  `connection_` (envoi/connecteurs) et `mcp__`. Ces noms sont retirés à trois niveaux : `parse_tool_allowlist`
  (lecture SQLite), `router` (construction de l'état) et `parse_tools` (chaque
  requête). Une requête qui les demande renvoie **400 `tool_blocked`**, même si
  la base a été modifiée à la main.
- **Défaut sûr** : sans allowlist, toute requête contenant `tools` renvoie
  **400 `tools_not_enabled`** (`param: "tools"`). Un outil absent de
  l'allowlist renvoie **400 `tool_not_allowed`**.
- **UI SettingsServer** : section « Outils exposés à l'API », cases à cocher
  des seuls outils éligibles, avertissement sécurité (exécution côté client,
  liste noire serveur), compteur, bouton d'enregistrement et rappel de
  redémarrage. i18n fr/en, styles Graphite Aurora (8/16 px, repli responsive
  sous 640 px).
- **Correction Ollama** : le message final `done: true` peut aussi contenir
  `tool_calls` ; le parseur traitait `done` avant le message et perdait l'appel.
  Le message est désormais traité d'abord, l'`id` Ollama est conservé (repli
  `name-index` s'il manque). Sans ce correctif, le round-trip réel avec
  MiniCPM5 renvoyait un contenu vide et `finish_reason: "stop"`.

### Décisions

- **Refus explicite plutôt que retrait silencieux** d'un outil inconnu ou non
  autorisé : un client qui demande `run_shell` doit comprendre pourquoi il est
  refusé, et le serveur ne doit jamais « corriger » discrètement une requête.
  Les codes `tools_not_enabled`, `tool_not_allowed` et `tool_blocked` sont
  distincts et documentés.
- **Aucun contrôle du registre dans `glm-server`** : le crate ne dépend pas de
  l'application. L'UI construit l'allowlist à partir de `tools_catalog` et
  refuse les outils inconnus, mais le serveur applique surtout la liste noire et
  l'allowlist. Un nom inventé qui serait ajouté à la main dans `settings` ne
  serait donc relayé que s'il est valide et non bloqué ; il n'a pas d'exécution
  côté serveur de toute façon.
- **`tool_choice: "required"` non supporté** : la couche provider
  (`Provider::chat_with_options`) ne transporte pas encore ce champ. Plutôt que
  de l'ignorer, le serveur renvoie 400. `auto`/`none` couvrent les usages
  courants.
- **Le serveur ne vérifie pas la capacité `tools` du modèle** : `/v1/models`
  l'expose, mais un modèle sans support peut simplement répondre sans appel.
  Un refus 400 serait plus strict mais casserait les modèles Ollama dont la
  détection de capacité est heuristique.
- **Allowlist lue au démarrage** : choix assumé pour ne pas reconfigurer un
  serveur en cours d'exécution ; l'UI l'indique clairement.

### Vérifié

- **Tests Rust** : `cargo test --workspace` — **382 tests, 0 échec**
  (dont 35 `glm-server`, +12 nouveaux : tools désactivés, `tool_calls` JSON et
  SSE golden, round-trip `role=tool`, outil inconnu, liste noire, contournement
  de configuration, 15 cas malformés, `tool_choice`, `tool_call_id` manquant,
  politique d'allowlist et parsing Ollama du chunk final).
- **Tests UI** : `pnpm --filter @glm/desktop test` — **176 tests / 44 fichiers
  verts**, dont 3 nouveaux sur la section outils (liste filtrée, enregistrement,
  refus par défaut et redémarrage).
- **`pnpm check` entièrement vert** : typecheck, vitest (176),
  `cargo fmt --all -- --check`, clippy `--workspace --all-targets -D warnings`,
  `cargo test --workspace` (382) puis `pnpm e2e` (4/4).
- **`pnpm build` vert**.
- **Round-trip réel curl** sur une **copie** de la base
  (`sqlite3 "file:…/glm.db?mode=ro" ".backup /tmp/opencode/glm22/glm.db"`),
  allowlist `["read_file"]`, serveur
  `target/debug/glm --db /tmp/…/glm.db serve --port 9138 --token secret`,
  modèle Ollama tool-capable
  `ollama-local/hf.co/openbmb/MiniCPM5-15B-A2.5B-GGUF:Q4_K_M` :

  ```text
  Outils exposés : 1 (allowlist lue au démarrage)
  GET /health → {"bind":"127.0.0.1:9138","service":"glm-desktop","status":"ok","version":"2.2.0"}

  POST /v1/chat/completions (tools: read_file) → HTTP 200 en 162,5 s
  (chargement du modèle ; 41 tokens de complétion)
  "finish_reason":"tool_calls"
  "tool_calls":[{"id":"MPLGyl2GslgFt3VjO1PI8txhtjckoPtU","type":"function",
    "function":{"name":"read_file","arguments":"{\"path\":\"notes.txt\"}"}}]
  "content":null, usage {"completion_tokens":41,"prompt_tokens":238}

  POST même conversation + assistant tool_calls + role=tool
  (tool_call_id identique, content « Le marsupial bondit. ») → HTTP 200 en 4,6 s
  "finish_reason":"stop"
  "content":"Le fichier `notes.txt` contient le texte suivant :\n\n> **Le
  marsupial bondit.**\n\nC'est tout le contenu du fichier."
  usage {"completion_tokens":86,"prompt_tokens":277,"total_tokens":363}

  POST stream:true + tools → SSE
  data: {…"delta":{"tool_calls":[{"index":0,"id":"DQTA8SmofGSVQFWvEPbnBm1zRcB1NsAL",
    "type":"function","function":{"name":"read_file",
    "arguments":"{\"path\":\"notes.txt\"}"}}]},"finish_reason":null}…}
  data: {…"delta":{},"finish_reason":"tool_calls"}…"usage":{…}}
  data: [DONE]
  ```

  Erreurs réelles sur le même serveur :

  ```text
  tools: [run_shell] → HTTP 400
  {"code":"tool_blocked","message":"L'outil « run_shell » est bloqué par la
   politique de sécurité du serveur et ne peut jamais être exposé.",
   "param":"tools","type":"invalid_request_error"}

  tools: [list_files] (hors allowlist) → HTTP 400
  {"code":"tool_not_allowed","message":"L'outil « list_files » n'est pas
   autorisé par l'allowlist du serveur.","param":"tools",
   "type":"invalid_request_error"}

  copie sans allowlist, tools: [read_file] → HTTP 400
  {"code":"tools_not_enabled","message":"Aucun outil n'est autorisé par le
   serveur : activez une allowlist dans Réglages → Serveur local, puis
   redémarrez le serveur.","param":"tools","type":"invalid_request_error"}
  ```

  Vérification J1 sur le même serveur : `GET /v1/models` liste
  `ollama-local/…` avec `capabilities.tools: true`, `glm-local/embedding` avec
  `embedding_dimensions: 256` ; `POST /v1/embeddings` avec `dimensions: 64`
  renvoie un vecteur de 64 valeurs (`usage.prompt_tokens: 5`).

### Publication écosystème (J3)

- **dépôt alternatif** : recette `recette de dépôt alternative (retirée)` mise à jour en 2.2.0 avec la somme SHA256
  réelle de l'archive du tag (`f8a98696…`), mais **aucune publication** : pas
  de compte dépôt alternatif/clé SSH configurée sur cette machine et l'utilisateur a
  explicitement demandé de ne pas publier. Les commandes exactes sont dans
  `recette de dépôt alternative (retirée)README.md`.
- **Nix** : le flake et la dérivation sont en 2.2.0, mais `nix` n'est pas
  installé et l'installation a été refusée ; `nix build` n'a donc **pas** été
  exécuté, les hachages restent `lib.fakeHash`. Procédure dans
  `packaging/nix/README.md`.
- **Flathub** : manifeste/metainfo/desktop/icônes en 2.2.0, **non soumis**
  (compte Flathub requis, `flatpak-builder` absent, sources hors ligne
  Cargo/pnpm non générées). Procédure dans `packaging/flathub/README.md`.
- **J4 (import multimédia)** : non commencé, la condition « J1–J3 livrés et
  validés » n'étant pas remplie (publication écosystème non effectuée).

### Limites

- L'exécution d'un outil reste **entièrement côté client**. Un client qui
  reçoit `tool_calls` mais ne renvoie pas `role: "tool"` n'obtient pas de
  réponse finale : c'est le contrat OpenAI, pas un bug du serveur.
- `tool_choice: "required"` et le forçage d'une fonction précise ne sont pas
  transmis (400 explicite). `parallel_tool_calls` n'est pas interprété : les
  appels multiples éventuels sont relayés avec un `index` croissant.
- Les définitions sont relayées telles quelles au provider ; le serveur ne
  vérifie pas que le modèle choisi déclare la capacité `tools`.
- Un argument d'outil non analysable par le provider est renvoyé tel quel
  (chaîne JSON brute) dans `function.arguments`, sans correction.
- L'allowlist ne peut pas être modifiée à chaud : elle est lue au démarrage du
  serveur (application ou `glm serve`).
- Aucune exécution réelle d'outil n'a été faite par GLM Desktop pendant la
  recette : le client curl a simulé `read_file` en renvoyant un contenu fixe.

## [2.1.0] — 2026-12-13

### Ajouté

- **Paramètres d'échantillonnage réellement transmis** : `temperature`,
  `top_p`, `max_tokens`, `stop`, `seed`, `presence_penalty` et
  `frequency_penalty` traversent désormais `glm-server` → backend desktop/CLI →
  corps HTTP du provider. `SamplingOptions` et `SamplingCapabilities` vivent
  dans `glm-llm` ; `chat()` sans options conserve exactement le comportement
  historique (aucun changement pour le chat desktop).
  - OpenAI-compatible : tout est transmis.
  - Ollama : `temperature`, `top_p`, `num_predict` (`max_tokens`), `stop`,
    `seed`, `presence_penalty`, `frequency_penalty` (options natives).
  - Anthropic : `temperature`, `top_p`, `max_tokens`, `stop_sequences` ;
    `seed` et pénalités **refusés**.
  - Gemini : `temperature`, `topP`, `maxOutputTokens`, `stopSequences`,
    `seed`, `presencePenalty`, `frequencyPenalty`.
- **Validation stricte** : bornes 0–2 (température), 0–1 (`top_p`), > 0
  (`max_tokens`), −2–2 (pénalités), `seed` entier, `stop` chaîne ou tableau
  (≤ 4 séquences de ≤ 256 caractères). Réponses 400
  `invalid_parameter_value` avec le paramètre fautif ; un paramètre non
  supporté renvoie 400 `unsupported_parameter` — aucune ignorance silencieuse.
- **Variante 429** : `ChatError::RateLimited` → HTTP 429
  `{"type":"rate_limit_error","code":"rate_limit_exceeded"}`, testée.
- **`/v1/models` enrichi** : `context_length` (Ollama lit désormais
  `details.context_length`), capacités `vision`/`tools`/`embeddings` issues
  des `ModelInfo` réels, et entrée virtuelle `glm-local/embedding`
  (`embedding_dimensions: 256`, `embeddings: true`). Le backend desktop
  transmet enfin `ModelInfo.tools`/`vision` au lieu de forcer `tools: false`.
- **`POST /v1/embeddings`** adossé au RAG M9 (`local_embedding`,
  `LOCAL_EMBEDDING_MODEL`) : `input` chaîne ou tableau, `model` requis,
  `dimensions` 1–256 avec troncature + renormalisation L2, réponse
  `object: "list"` (`data[].embedding`, `index`, `usage.prompt_tokens`
  estimé, `model`), auth identique, 400/404 conformes, entrées bornées
  (64 × 8 192 caractères, 65 536 au total), `encoding_format` limité à
  `float`.
- **SSE golden** : premier chunk avec `delta.role = "assistant"`, `id` et
  `created` stables sur tous les chunks, `finish_reason` final, objet
  `usage` dans le dernier chunk, puis `[DONE]`.
- **Suite E2E Playwright** (`apps/desktop/e2e/layout.spec.ts`) sur Chrome
  système réel, jamais jsdom : 1024×680, 1024×768, 1366×768 et 1920×1080.
  Vérifie `.sidebar-sessions` ≥ 96 px, les 13 vues présentes et atteignables
  sans rognage, l'ouverture du panneau et la largeur > 0 des quatre onglets,
  `scrollWidth ≤ clientWidth`, et la pill modèle complète. Captures d'échec
  dans `apps/desktop/e2e-artifacts/`. `pnpm e2e` est la dernière étape de
  `pnpm check`. Point d'entrée de test `?e2e=1` (les stores ne sont jamais
  exposés hors de ce mode).

### Vérifié

- **Tests Rust** : `cargo test --workspace` — 365 tests, 0 échec
  (dont 23 tests `glm-server` sur sockets réels : SSE golden, JSON,
  401/404/400/429, format d'erreur exact, embeddings et troncature).
- **Requêtes provider** : tests unitaires sur le corps construit, pas
  seulement l'acceptation — OpenAI (`temperature`/`top_p`/`max_tokens`/`stop`/
  `seed`/pénalités), Ollama (corps natif via serveur mock), Anthropic
  (`max_tokens`/`stop_sequences`) et Gemini (`generationConfig`).
- **Tests UI** : typecheck + **173 tests / 44 fichiers** verts ; `pnpm build`
  vert.
- **`pnpm check` entièrement vert** : typecheck, vitest (173), `cargo fmt
  --check`, clippy `-D warnings`, `cargo test --workspace` (365) puis
  `pnpm e2e` (4/4).
- **Isolation des tests `glm-agents`** : les identifiants de worktrees de test
  sont désormais préfixés (`wt-`, `merge-`) pour éviter une collision de noms
  entre les modules `worktree` et `merge` exécutés en parallèle dans le même
  processus. Un échec intermittent (`fatal: … existe déjà`) a été reproduit,
  corrigé et la suite complète rejouée verte.
- **Preuve E2E d'échec sur 24037df** (code 2.0.0), dans un worktree scratch
  supprimé après usage :

  ```bash
  git worktree add --detach /tmp/opencode/glm-e2e-proof 24037df
  cp -r apps/desktop/e2e apps/desktop/playwright.config.ts \
        apps/desktop/package.json /tmp/opencode/glm-e2e-proof/apps/desktop/
  cp apps/desktop/src/lib/e2e.ts /tmp/opencode/glm-e2e-proof/apps/desktop/src/lib/
  # + import installE2E() dans main.tsx (seam de test uniquement)
  cd /tmp/opencode/glm-e2e-proof && pnpm install --no-frozen-lockfile
  pnpm --filter @glm/desktop e2e
  # → 4 failed / 4
  #   1024×680, 1024×768, 1366×768 :
  #   Expected: >= 96 — Received: 16   (.sidebar-sessions écrasée)
  #   1920×1080 : locator('.sidebar-nav') not found (nav inaccessible)
  #   captures : e2e-artifacts/layout-layout-1366×768/test-failed-1.png
  #              e2e-artifacts/layout-layout-1920×1080/test-failed-1.png
  ```

  Les deux captures sont conservées dans le dépôt :
  `docs/screenshots/e2e-proof-24037df-1366x768.png` (sessions disparues) et
  `docs/screenshots/e2e-proof-24037df-1920x1080.png` (liste recouverte par la
  nav). Sur le code corrigé : `pnpm e2e` → **4 passed (~40 s)**.
- **Vérification réelle curl** sur le binaire `glm` 2.1.0 et une **copie**
  de la base (`sqlite3 … ".backup /tmp/opencode/glm-verify.db"`,
  `providers.cloudEnabled=false`), serveur `glm serve --port 9137 --token
  secret`, modèle Ollama réel
  `ollama-local/hf.co/openbmb/MiniCPM5-15B-A2.5B-GGUF:Q4_K_M` :

  ```text
  GET /health → {"bind":"127.0.0.1:9137","object":"health","service":"glm-desktop","status":"ok","version":"2.1.0"}
  GET /v1/models sans jeton → HTTP 401
  {"error":{"code":"invalid_api_key","message":"Jeton Bearer absent ou invalide.","param":null,"type":"invalid_request_error"}}
  GET /v1/models avec jeton →
  "context_length":524288,"capabilities":{"embeddings":false,"tools":true,"vision":false}
  puis {"id":"glm-local/embedding","capabilities":{"embeddings":true,...},"embedding_dimensions":256}

  POST /v1/chat/completions {temperature:0, top_p:0.9, max_tokens:8,
    stop:["quatre"], seed:42} → HTTP 200
  usage {"completion_tokens":8,"prompt_tokens":23,"total_tokens":31}
  (le raisonnement du modèle consomme les 8 tokens : preuve que max_tokens arrive)

  POST sans max_tokens, stop:["quatre"], seed:7 → HTTP 200
  "content":"un deux trois", finish_reason "stop"

  POST stream:true {temperature:0.2, top_p:0.8, seed:7} →
  data: {"choices":[{"delta":{"content":"","role":"assistant"},"finish_reason":null,...}],"created":1797194743,...}
  data: {"choices":[{"delta":{"content":"Bon"},...}],...}
  data: {"choices":[{"delta":{},"finish_reason":"stop",...}],"usage":{"completion_tokens":73,"prompt_tokens":17,"total_tokens":90}}
  data: [DONE]

  POST {temperature:3} → HTTP 400
  {"error":{"code":"invalid_parameter_value","message":"`temperature` doit être compris entre 0 et 2.","param":"temperature","type":"invalid_request_error"}}
  POST /v1/embeddings {encoding_format:"base64"} → HTTP 400
  {"error":{"code":"unsupported_parameter","message":"Seul `encoding_format: \"float\"` est pris en charge.","param":"encoding_format","type":"invalid_request_error"}}

  POST /v1/embeddings {input:["Le marsupial bondit.","Un deuxième texte."]} →
  object "list", 2 vecteurs de 256, usage.prompt_tokens 10, index [0,1]
  POST dimensions:64 → longueur 64, norme L2 1.0
  ```

  Le journal du provider confirme quatre appels `OLLAMA_CHAT … num_ctx=32768`
  pendant ces requêtes.

### Limites

- Les capacités d'échantillonnage sont **par protocole**, pas par modèle
  individuel ; `vision`/`tools` viennent des métadonnées du provider quand
  elles existent (Ollama `capabilities`, OpenRouter `architecture`/
  `supported_parameters`), sinon `false`.
- L'embedding `glm-local/embedding` est lexical et déterministe (mots +
  trigrammes hachés), pas un modèle neuronal ; la troncature à `dimensions`
  perd de l'information et n'est pas équivalente à un modèle natif 64D.
- Anthropic n'accepte pas `temperature` et `top_p` ensemble ; la combinaison
  est transmise et l'erreur amont apparaît en 502.
- Les deltas de raisonnement (`thinking`) ne sont pas exposés dans les chunks
  OpenAI ; seuls les tokens de contenu le sont.
- La suite E2E couvre le layout dans Chrome système, pas les interactions
  Tauri natives ; elle exige un Chrome/Chromium système (aucun téléchargement
  Playwright).

## [2.0.1] — 2026-12-13

### Corrigé

- **Sessions de chat invisibles** : la liste et ses groupes (Aujourd'hui, Hier,
  **7 derniers jours**, Plus ancien) reviennent dans la sidebar, filtrables par
  « Rechercher », avec session active surlignée, heure et suppression au
  survol. La zone `.sidebar-sessions` est désormais `flex: 1` avec
  `min-height: 96px` : elle ne peut plus être écrasée à zéro par la
  navigation. **Cause racine** : les 13 entrées de nav étaient empilées dans
  `.sidebar-footer` sans scroll ; à moins de ~950 px de haut, leur hauteur
  minimale dépassait la fenêtre, `flex: 1` réduisait `.sidebar-sessions` à 0 et
  `overflow: hidden` coupait le footer. Les données n'ont jamais été perdues :
  la base réelle contenait bien ses sessions (vérifié avant correction).
  Commits ayant accumulé les entrées fautives : `a295851` (Documents),
  `54dab72` (Galerie), `9b5c343` (Conversation), `5918b65` (Studio),
  `5643eb6` (Automatisations) ; le CSS de `b37e968` fixait déjà
  `min-height: 0` et une pill à 240 px. M14 (`057e0ae`) n'a pas touché la
  sidebar.
- **Navigation inaccessible** : la nav est désormais organisée en **5 sections**
  (Assistant, Outils, Travail, Données, Système), dans une zone défilante
  propre plafonnée à ~40 % de la sidebar (scrollbar fine, fondu en bas si
  débordement). Doctor et Réglages restent atteignables à 680 px de haut
  (deux PageDown/molette) ; à partir de 900 px tout tient sans scroll.
  Densité compacte de 32 px par entrée.
- **Onglets du panneau** : les onglets Artifacts / Flotte / Tâches / Aperçu
  restent dans l'en-tête du panneau, comme au jalon UI précédent ; leurs
  libellés ne sont plus masqués quand le panneau est étroit (`≤ 360 px`) :
  les icônes sont masquées à leur place. Le panneau s'ouvre/ferme depuis la
  topbar et le menu ⋯ ; aucune vue n'est orpheline.
- **Pill modèle tronquée** : largeur maximale portée à 360 px (300 px en mode
  compact), nom complet dans l'infobulle, seuil du mode compact abaissé à
  560 px pour afficher `deepseek-ai/deepseek-v4.1-flash-1017` sans ellipse
  aux largeurs usuelles. En mode étroit, l'icône garde l'infobulle complète.
- **Échec silencieux** : si `list_sessions` échoue, la sidebar affiche une
  **ErrorBanner** « Impossible de charger les conversations : <cause> » avec
  un bouton **Ouvrir Doctor** ; la cause est aussi remontée par le bandeau
  global. Plus de disparition muette.

### Décidé

- **Sessions prioritaires** : la liste des conversations est le contenu
  principal de la sidebar. Elle garde toujours au moins 96 px, même quand la
  nav déborde ; la nav défile dans son propre conteneur, sans entraîner les
  sessions.
- **Pas de nouvel onglet topbar** : les onglets du panneau restent dans son
  en-tête (jamais à cheval sur la couture), conformément au jalon UI. La
  correction porte sur leur lisibilité et sur l'accès à toutes les vues depuis
  la sidebar.
- **Aucun nouveau réglage** : sections et compteurs restent statiques ; les
  compteurs optionnels n'ont pas été ajoutés faute d'information existante
  fiable sur Flotte/Connexions.

### Vérifié

- **Preuve du bug** : le test `ShellIntegrity.test.tsx` a été écrit avant la
  correction et échouait sur le code 2.0.0 (3/3 tests : aucune zone
  `.sidebar-nav`, sessions écrasées, bannière absente) ; il passe après.
- **Test shell** : rendu de `Sidebar` + `Topbar` + `SidePanel` avec une
  session, assertions sur la zone sessions, les 5 sections, les 13 vues dans
  `.sidebar-nav` (aucune dans le footer), les 4 onglets du panneau, le titre
  complet de la pill, la bannière d'erreur et le contrat CSS (sessions
  `flex: 1`/`min-height`, nav `overflow-y: auto`/`max-height: 40%`, exception
  `min-height: 900px`, pill ≥ 320 px, libellés d'onglets non masqués).
- **Non-régression base** : nouveau test Rust
  `migration_v18_preserves_existing_sessions_and_messages` — base v17 avec
  1 session et 1 message, réouverture (migration v18) → `(18, 1, 1)`, session
  et message relus.
- **Réel sous Hyprland** (écran headless 1920×1080, fenêtre 1024×680/768/900
  et plein écran 1920×1080) : sessions visibles et défilantes aux 4 hauteurs ;
  nav scrollée jusqu'à Doctor/Réglages à 680 px (2 PageDown) ; **1920×1080**
  affiche les 13 vues et la pill complète ; onglets du panneau lisibles avec
  leurs libellés ; bannière réelle avec une base temporaire dont la table
  `sessions` a été supprimée, puis ouverture de Doctor depuis le bouton.
- **Parcours réel** : ouverture des sessions existantes, nouvelle session,
  envoi réel à Ollama (`qwen2.5:1.5b`), réponse « OK » affichée, redémarrage
  complet de l'application → session et messages toujours présents et
  lisibles. Les 13 vues ont été ouvertes une à une (captures en contact
  sheet) : Botothèque, Conversation, MCP, Compétences, Connexions, Studio,
  Flotte, Automatisations, Documents, Galerie, Réglages, Mémoire, Doctor.
- `pnpm check` : typecheck, **173 tests UI / 44 fichiers**, fmt, clippy
  `-D warnings`, **341 tests Rust**, build — verts.

### Limites

- jsdom ne calcule pas la mise en page flex : le test shell vérifie la
  structure DOM et le contrat CSS, tandis que les débordements réels sont
  contrôlés par les captures aux 4 hauteurs et le test manuel de scroll.
- La pill reste iconique sous ~560 px de topbar (fenêtre très étroite ou
  panneau ouvert) ; l'infobulle donne toujours le nom complet. Ce choix évite
  d'écraser le titre et les actions.
- Les captures 1024×1080 et 1920×1080 utilisent une sortie Hyprland headless
  à l'échelle 1 ; l'écran physique est 1920×1080 à l'échelle 1,5.

## [2.0.0] — 2026-12-13

### Ajouté

- **Serveur local compatible OpenAI (M14)** : nouveau crate `glm-server`
  (axum) partagé par l'application et la CLI. Écoute **127.0.0.1 uniquement**,
  port configurable (défaut 8765, réglage `server.port`), refus explicite d'un
  port occupé, arrêt propre (bouton, fermeture de fenêtre, `Ctrl+C`).
  Endpoints réels : `GET /health`, `GET /v1/models` (providers actifs,
  identifiants `provider/modèle`, `owned_by`, `context_length`, `local`),
  `POST /v1/chat/completions` (JSON et SSE `data:` + `[DONE]`) et
  `POST /v1/completions` (pont texte). Erreurs au format OpenAI
  (`{"error":{message,type,param,code}}`) avec 400, 401, 403, 404 et 502.
- **Authentification du serveur** : jeton Bearer optionnel généré par
  `glm_server::generate_token()`, stocké dans le trousseau (`server-token`),
  jamais en SQLite ni dans les logs ; comparaison octet par octet à temps
  constant. Sans jeton, `authorize` refuse toute adresse non locale, en plus de
  l'écoute sur la boucle locale.
- **Réglages → Serveur local** : état temps réel (en écoute/arrêté, URL),
  démarrage/arrêt, port, génération/rotation/suppression du jeton (affiché une
  seule fois avec copie), exemples `curl`, rappel de confidentialité.
  Commandes : `server_status`, `server_start`, `server_stop`,
  `server_set_port`, `server_generate_token`, `server_clear_token`.
- **CLI `glm` étendue** : `glm serve [--port] [--token]` (headless, SIGINT),
  `glm models [--json]`, `glm chat "prompt" [--model] [--provider] [--json]`,
  `glm conversations import <fichier> [--format] [--dry-run] [--json]`,
  `glm conversations list [--json]`, `glm automations list|run <id>`,
  `glm prompts list|export [--output]`, option globale `--db <chemin>`, aide
  `glm help` à jour, codes de sortie 0/1/2. `glm automations run` exécute le
  prompt avec le modèle du profil (sans outils) et journalise le résultat.
- **Import de conversations (M14)** : parseurs ChatGPT (arbre `mapping`,
  `current_node`, branche courante, ignore `system`/`tool` et le non-texte),
  Claude (`chat_messages`, `sender`, `text`/`content[]`, dates ISO) et GLM
  Desktop (`conversations[].session/messages`), détection automatique,
  normalisation `user`/`assistant`, ordre chronologique, insertion
  transactionnelle et **dédoublonnage** par `(source, source_id)` ou empreinte
  FNV-1a du contenu. Métadonnées de source uniquement, aucun secret.
- **Migration SQLite v18** idempotente : table `imported_conversations` et
  index (`source,source_id` unique, empreinte, session) ; suppression en
  cascade avec la session.
- **UI d'import** dans Réglages : choix du format, sélection de fichier JSON,
  aperçu (titre, nombre de messages, date, extrait, badge « déjà importée »),
  confirmation via `ConfirmDialog`, résultat et parité fr/en. Commandes :
  `conversations_preview`, `conversations_import`.
- **Packaging** : `recette de dépôt alternative (retirée)` (PKGBUILD source tarball, `.SRCINFO`, notes
  de soumission), `packaging/nix` (flake + dérivation `glm-desktop.nix`,
  overlay, devShell), `packaging/flathub` (manifeste
  le manifeste Flathub (ancien identifiant), metainfo AppStream, desktop, icônes 128 et
  256 px, notes) et `packaging/README.md` qui documente la relation avec le
  `PKGBUILD` racine (build local/AppImage).
- **Documentation** : README réécrit pour la 2.0 (serveur avec exemples
  `curl`, CLI, import, packaging, sécurité, installation, limites connues) et
  section M14 dans `docs/ARCHITECTURE.md`.

### Décidé

- **Un crate serveur sans Tauri** : `glm-server` définit un trait `Backend` ;
  l'application l'implémente avec sa base et le trousseau, la CLI avec les
  mêmes mécanismes (`glm_core::secrets`, déplacé depuis l'app pour être
  partagé). Les tests du serveur utilisent un backend mock, pas de provider
  réseau.
- **Aucun outil via l'API** : le serveur appelle `Provider::chat` avec une
  liste d'outils vide. `tools`/`tool_choice` sont acceptés puis ignorés ; les
  garde-fous shell/fichier/MCP restent hors de portée de l'API.
- **Paramètres d'échantillonnage non transmis** : `temperature` et
  `max_tokens` sont parsés pour la compatibilité mais le trait `Provider`
  n'expose pas encore ces réglages ; c'est documenté dans le README et l'aide.
- **Jeton dans le trousseau uniquement** : l'UI ne peut l'afficher qu'au
  moment de sa génération ; ensuite seul un aperçu masqué (`sk-…abcd`) est
  exposé. Aucune copie en base.
- **Dédoublonnage par empreinte de contenu** en plus de l'identifiant de
  source : deux exports différents de la même conversation ne créent pas deux
  sessions.
- **Import headless explicite** : `--dry-run` n'écrit rien ; sans lui, la CLI
  importe et affiche le rapport. L'UI, elle, impose une confirmation via
  `ConfirmDialog`.
- **dépôt alternatif/Nix/Flathub séparés** : le `PKGBUILD` racine reste la source du build
  local et de l'AppImage ; `recette de dépôt alternative (retirée)` cible l'archive du tag. Le manifeste
  Flathub utilisait l'ancien identifiant, aligné sur Tauri ; la
  propriété du domaine inverse reste à prouver pour Flathub, avec le repli
  `io.github.actionazero.GlmDesktop` documenté.
- **Migration v18 séparée** : une seule table et ses index, tous en
  `IF NOT EXISTS`, rejouable sans perte.

### Vérifié

- `export PATH="$HOME/.cargo/bin:$PATH" && pnpm check` : **typecheck** OK,
  **170 tests UI** (43 fichiers) OK, `cargo fmt --all -- --check` OK,
  `cargo clippy --workspace --all-targets -- -D warnings` OK,
  `cargo test --workspace` : **340 tests Rust OK**, 12 ignorés. Détail :
  glm-desktop 156, glm-memory 60, glm-cli 24, glm-llm 18, glm-voice 17,
  glm-tools 15, glm-agents 13, glm-core 13, glm-server 11, glm-mcp 7,
  glm-connect 6.
- `pnpm build` OK (tsc + Vite).
- **Serveur HTTP réel** (sockets locaux, backend mock) : 11 tests dans
  `glm-server` — `/health` public, `/v1/models` avec jeton absent/faux/bon,
  accès local sans jeton, refus d'un client non local sans jeton, chat JSON
  (usage 7/3/10), SSE (contenu reconstruit, `[DONE]`), erreurs JSON (JSON
  invalide, modèle absent, modèle inconnu 404, messages vides, erreur streamée),
  pont `/v1/completions`, port occupé, arrêt effectif (connexion refusée après
  arrêt), validation de port et génération de jeton.
- **Import Rust** : 9 tests de parsing (détection des trois formats et des
  exports enveloppés, branche
  ChatGPT `current_node` avec branche abandonnée, repli sur la feuille la plus
  récente sans `current_node`, messages système/tool ignorés, dates Claude avec
  fraction/décalage, chronologie GLM, format explicite incompatible, empreinte
  stable) et 4 tests base (aperçu sans
  écriture, ordre/seq, doublons par identifiant et par empreinte, cascade de
  suppression), fixture ChatGPT réaliste avec arbre et branches.
- **CLI** : 24 tests (parsing de chaque commande, option `--db`, aide, codes
  de sortie, import réel dans une base temporaire avec aperçu puis doublon,
  exécution d'automatisation avec provider mock et historique `done`).
  Vérification manuelle avec un faux provider OpenAI local (Python) et deux
  bases temporaires : `glm models`, `glm chat` (texte et JSON), `glm serve`
  (santé, auth 401/200, chat JSON, SSE, port occupé, SIGINT), imports
  ChatGPT/Claude/GLM (3 sessions, 7 messages, réimport ignoré), `glm prompts
  list/export`, `glm automations list/run` (historique réel).
- **Migration v18** : ouverture d'une base v17 puis v18, rejeu de
  `MIGRATION_V18`, `PRAGMA user_version = 18` après réouverture.
- **UI** : 6 nouveaux tests (serveur : état/démarrage/arrêt, port verrouillé,
  jeton affiché une fois puis supprimé ; import : aperçu + confirmation +
  appel réel, format transmis et import bloqué si aucun nouveau, erreur
  affichée) ; parité i18n fr/en.
- **Packaging** : `.SRCINFO` dépôt alternatif généré avec `makepkg --printsrcinfo`, somme
  SHA256 de l'archive du tag calculée (`0b47d97c…beb0c`) ; manifeste Flathub
  validé en YAML, metainfo parsé en XML, ancien identifiant aligné
  sur Tauri. Aucun build Nix, Flatpak ni publication dépôt alternatif n'a été exécuté.
- **Application installée (2.0.0)** : `pacman -U`, `glm --version` → 2.0.0,
  `glm doctor` réel sur la machine (Ollama, 7 modèles, agents, sandbox, OCR,
  TTS), `glm conversations list --json` sur la base réelle (migrée en **v18**,
  table `imported_conversations` présente). `glm serve --port 9198` avec jeton
  : `/health` 200, `/v1/models` 401 sans jeton puis 200 avec, arrêt SIGINT et
  connexion refusée ensuite. Depuis l'application installée : `Ctrl+,` ouvre
  Réglages, l'onglet **Serveur local** démarre réellement le serveur sur
  `127.0.0.1:8765` (health 200, arrêt effectif vérifié), et l'onglet
  **Importer des conversations** affiche format, sélecteur de fichier et zone
  d'aperçu.

### Limites

- Aucune publication dépôt alternatif ni Flathub : la somme SHA256 dépôt alternatif est calculée pour
  l'archive du tag v2.0.0, mais la PR dépôt alternatif/Flathub n'est pas ouverte et les
  sources hors ligne Cargo/pnpm Flathub ne sont pas générées.
- `nix`, `flatpak` et `flatpak-builder` absents : builds Nix et Flatpak non
  exécutés ; hachages Nix volontairement `lib.fakeHash`.
- Le manifeste Flathub ne construit pas tel quel sans les listes de sources
  générées (documenté).
- `temperature`, `max_tokens` et `tools` de l'API OpenAI locale sont acceptés
  puis ignorés ; aucun outil n'est exposé.
- L'import ne reprend ni pièces jointes, ni images, ni tool calls des exports ;
  les conversations sans message texte sont ignorées. Dans l'application
  installée, le sélecteur de fichier et l'import réel n'ont pas été pilotés
  (vérifiés par tests UI et CLI sur bases temporaires).
- Aucune génération `/v1/chat/completions` réelle avec un provider cloud n'a
  été effectuée pendant la vérification finale (pour éviter une consommation
  de tokens) ; les chemins JSON/SSE sont couverts par les tests serveur et un
  faux provider local.
- Flathub exige la preuve de propriété du domaine `glm.com` pour
  l’ancien identifiant ; à défaut, adopter `io.github.actionazero.GlmDesktop` et
  changer l'identifiant Tauri en même temps.

## [1.23.0] — 2026-12-13

### Ajouté

- **Sous-agents configurables (M13)** : profils persistés en SQLite (v17) avec
  nom unique, description, avatar, provider/modèle (ou héritage du modèle
  actif), prompt système, sous-ensemble du registre d'outils, budget
  d'itérations borné (1–50), température optionnelle (0–2), activation et
  ordre. CRUD complet (`subagent_profiles_list`, `subagent_profile_save`,
  `subagent_profile_delete`, `tools_catalog`) et éditeur dans la vue
  **Automatisations**, avec un sélecteur de profil au lancement depuis
  **Flotte** et le panneau **Sous-agents** (`subagent_start`). Le prompt
  système, le modèle/provider et la liste d'outils du profil sont réellement
  appliqués à la boucle du sous-agent ; le worktree isolé, les approbations et
  le diff filtré restent inchangés.
- **Automatisations** : nouveau modèle persisté (nom, description, prompt,
  profil optionnel, déclencheur typé, activation, curseur, prochaine
  exécution) et vue dédiée dans la barre latérale (`Ctrl+Shift+A`).
  Déclencheurs :
  - **cron** 5 ou 6 champs (secondes optionnelles), heure locale, validation
    stricte et calcul de la prochaine occurrence ;
  - **intervalle** en minutes (1–10 080) ;
  - **connecteur** : événements du connecteur choisi (type d'événement
    optionnel), lus depuis `connection_events` ;
  - **fichier** : veille d'un chemin relatif au dossier de travail
    (création/modification/suppression), debounce de 2 s et exclusions
    `.git`, `node_modules`, `target`, `dist`, `.venv`, `__pycache__`, `.next`,
    `.turbo`, `secrets`, ainsi que les fichiers de secrets.
- **File d'attente et démon** : file persistée (`automation_queue`),
  rechargée au démarrage, limite de **2 exécutions simultanées**, annulation
  par jeton, historique (`automation_runs` : statut, durée, résumé tronqué,
  erreur) et récupération au démarrage (les exécutions `running`/`queued`
  sont marquées interrompues). Démon tokio démarré avec l'application, un tour
  toutes les 15 s, tolérant aux erreurs (une automatisation en échec
  n'arrête pas la boucle). Événements `automation://run` et
  `automation://update`.
- **Exécution réelle** : l'automatisation passe par le pipeline LLM + outils
  existant, avec le profil éventuel. Les outils `Blocked`/`Privileged` sont
  refusés, les écritures (`Write` ou `requires_approval`) et les actions
  destructives demandent une approbation via le même dialogue que le chat ;
  aucun shell arbitraire non approuvé n'est exécuté.
- **Bibliothèque de prompts** : CRUD (titre, contenu, tags, catégorie,
  favori), recherche, duplication, insertion dans le composer
  (`glm:composer-draft`) et import/export JSON
  (`prompts_list`, `prompt_save`, `prompt_delete`, `prompt_duplicate`,
  `prompts_export`, `prompts_import`). Les identifiants sont régénérés à
  l'import pour ne rien écraser ; la taille est bornée (2 Mio par fichier,
  20 000 caractères par prompt).
- **Import de compétences par URL** : depuis `SkillsView`, champ URL, aperçu
  avant import et confirmation. Téléchargement contrôlé : schémas `http(s)`
  uniquement, délai 10 s, 512 Kio maximum, 3 redirections maximum, refus du
  binaire/non-UTF-8 et des URL avec identifiants intégrés. Formats acceptés :
  `SKILL.md` (frontmatter ou titre Markdown) et manifeste JSON mono-fichier
  (`name` + `content` inline). Écriture dans `skills/<id>/SKILL.md` avec
  identifiant unique (`-2`, `-3`… en cas de collision).
- **Types IPC** ajoutés dans `packages/shared` : `SubagentProfile`,
  `PromptItem`, `AutomationRecord`, `AutomationRun`, `SkillDraft`,
  `ToolCatalogEntry`, `automation://run`, `automation://update` ;
  `SubagentView` expose `profileId`/`profileName`.

### Décidé

- **Profils ≠ agents CLI** : un profil ne lance aucun binaire ; il configure
  uniquement la boucle LLM interne. Les agents CLI de la Flotte restent
  inchangés.
- **Veille fichier par scrutation plutôt qu'inotify** : la dépendance
  `notify` n'a pas été ajoutée. Le démon compare une photo
  `chemin → mtime:taille` toutes les 15 s, avec debounce de 2 s et curseur
  JSON `{at, files}` persisté. C'est simple, testable et suffisant pour des
  automatisations, au prix d'une latence de l'ordre du tour de boucle.
- **Pas de rattrapage en rafale** : quand une échéance cron est dépassée, une
  seule exécution est mise en file puis la prochaine occurrence est calculée
  depuis l'heure courante.
- **Connecteurs par interrogation** : le déclencheur connecteur lit les
  événements persistés depuis un curseur `{at}`, pas via un abonnement push.
- **Aucun secret en base** : profils, prompts, automatisations et historique
  ne stockent ni clé ni token ; les providers restent dans le trousseau.
- **Approbations des automatisations** : seules les approbations
  **persistantes** (« Toujours autoriser ») ou le mode confiance
  auto-approuvent un outil ; une approbation « Cette session » obtenue dans le
  chat ne s'applique jamais à une automatisation. Les écritures et actions
  destructives restent donc confirmées explicitement.

### Vérifié

- `export PATH="$HOME/.cargo/bin:$PATH" && pnpm check` : **typecheck** OK,
  **164 tests UI** (41 fichiers) OK, `cargo fmt --all -- --check` OK,
  `cargo clippy --workspace --all-targets -- -D warnings` OK,
  `cargo test --workspace` : **288 tests Rust OK**, 12 ignorés (tests
  matériels voix et migration manuelle). Détail : glm-desktop 151,
  glm-memory 47, glm-llm 18, glm-voice 17, glm-tools 15, glm-agents 13,
  glm-core 12, glm-mcp 7, glm-connect 6, glm 2.
- `pnpm build` OK (tsc + Vite).
- **Cron** : 7 tests (`*/15`, secondes, plages/listes, OR jour-du-mois /
  jour-de-semaine, 29 février, refus des expressions invalides), sur des
  dates locales fixes.
- **Déclencheurs** : parsing cron/intervalle/connecteur/fichier, matching
  connecteur (connexion + type), refus des chemins absolus, `..` et `.env`,
  photo de dossier réelle avec exclusions, diff création/modification/
  suppression, curseurs JSON.
- **File persistée** : base SQLite temporaire rouverte entre deux instances :
  file, prochaine exécution, curseur et historique conservés ; une
  automatisation désactivée ne livre rien ; reprise des exécutions
  interrompues testée.
- **Profils/prompts** : CRUD, nom unique insensible à la casse, bornes
  d'itérations et de prompt, outils dédupliqués, duplication, import/export
  JSON, validation du profil référencé par une automatisation.
- **Import URL** : petit serveur HTTP **local** (pas d'appel externe) pour le
  succès, 404, contenu trop volumineux, format invalide, refus `file://` et
  boucle de redirections ; écriture réelle dans un `XDG_DATA_HOME`
  temporaire et refus d'écraser une compétence existante.
- **UI** : listes/états, exécution manuelle, historique et annulation,
  création cron avec aperçu, insertion d'un prompt, création de prompt,
  création de profil avec outils, préremplissage et lancement d'un
  sous-agent, aperçu + confirmation d'import de compétence ; parité i18n
  fr/en.

### Limites connues

- **Exécution LLM non validée en conditions réelles dans la suite de tests** :
  les tests couvrent la planification, la persistance et les déclencheurs,
  mais pas un appel Ollama/cloud complet depuis le démon (aucun provider
  n'est disponible dans l'environnement de test). Le chemin d'exécution
  réutilise la boucle et les approbations du chat, déjà testées séparément.
- **Température** : la valeur est persistée et validée (0–2) mais **n'est pas
  transmise** aux providers, car le trait `Provider` n'expose aucun paramètre
  d'échantillonnage. Aucune promesse trompeuse : le champ est informatif
  pour l'instant.
- **Veille fichier** : par scrutation (15 s), pas par événements inotify ;
  les changements survenus et annulés entre deux photos peuvent être
  manqués, et la photo est plafonnée à 4 000 entrées.
- **Cron** : recherche minute par minute limitée à cinq ans ; les transitions
  DST ne sont pas modélisées finement (heure locale inexistante sautée,
  heure ambiguë résolue sur la première occurrence). Aucun nom de mois/jour.
- **Connecteurs** : pas d'abonnement push ; latence d'un tour de boucle et
  historique `connection_events` limité aux 200 derniers événements.
- **Manifeste de compétence** : seuls les manifestes mono-fichier avec
  `content` inline sont acceptés. Les manifestes multi-fichiers (`files`) sont
  refusés explicitement.
- **Annulation** : elle est coopérative (jeton vérifié entre les itérations et
  pendant le stream). Une approbation d'outil déjà affichée n'est pas annulée
  par le jeton ; elle se résout par la réponse de l'utilisateur ou expire au
  bout de 300 s, puis l'exécution s'arrête au prochain point de contrôle.
- Le démon et les notifications d'échec ne sont pas testés dans une instance
  Tauri réelle ; ils sont couverts par des tests unitaires de leurs
  composants.
- **Application installée (1.23.0)** : paquet `pacman -U`, lancement du
  binaire `/usr/bin/glm-desktop` sur la session Wayland réelle (448 ms),
  `Ctrl+Shift+A` ouvre la vue **Automatisations**, la base réelle est migrée
  en **v17** (`automations`, `automation_queue`, `automation_runs`, `prompts`,
  `subagent_profiles`), l’état vide et les boutons « Profils de sous-agents »
  et « Nouvelle automatisation » s’affichent. En plein écran (1280 px
  logiques, 1920 physiques à l’échelle 1,5), l’en-tête, les onglets et les
  boutons restent alignés.
- **Non manipulé dans la fenêtre installée** : création/édition réelle via
  les formulaires, dialogue d’approbation hors chat et exécution LLM
  complète du démon (pas de provider sollicité pendant la vérification).
  Ces parcours sont couverts par les tests UI et Rust ; le redimensionnement
  manuel à 1024/1920 px n’a pas pu être piloté sous Hyprland 0.57
  (dispatcheur Lua), seule la taille plein écran a été contrôlée.

## [1.22.0] — 2026-12-13

### Ajouté

- **Studio Git & fichiers (M12)** : nouvelle vue **Studio** dans la barre
  latérale (`Ctrl+Shift+G`), organisée en trois onglets :
  - **Fichiers** : arborescence paresseuse du dossier de travail
    (`studio_list_dir`), recherche par nom (`studio_search_files`),
    navigation clavier (`↑`/`↓`, `←`/`→`, `Entrée`, `Début`/`Fin`). Les
    dossiers de build (`.git`, `node_modules`, `target`, `dist`, `.venv`,
    `__pycache__`, `.next`, `.turbo`) ne sont pas listés et les secrets
    (`.env`, `.ssh`, `*.pem`, clés privées) ne quittent jamais le backend.
  - **Aperçu** : image (data URL, PNG/JPEG/GIF/WebP/SVG/BMP/ICO/AVIF),
    fichier binaire détecté par octet NUL et contrôles C0, texte tronqué à
    2 Mio, images à 8 Mio.
  - **Éditeur CodeMirror 6** : coloration syntaxique (Rust, TypeScript/TSX,
    JavaScript/JSX, Python, JSON, Markdown, HTML, CSS, YAML, SQL, C/C++,
    Java, TOML, Shell), pliage, historique, `Ctrl+S`, indicateur « Modifié »
    et « Enregistré ». La sauvegarde passe par `studio_save_file` puis le
    bac à sable `glm-tools` (`Sandbox::write_text`), avec approbation
    explicite et détection de fichier modifié depuis l'ouverture (mtime).
  - **Viewer de diff** : unifié et côte à côte, compteur et navigation par
    hunk, application ou rejet d'un hunk avec confirmation puis écriture
    contrôlée (`studio_apply_hunk`). Les diffs de la flotte et des
    sous-agents s'ouvrent dans ce viewer (boutons « Diff » du kanban et
    « Ouvrir dans le Studio » du panneau).
  - **Git** : statut porcelain (branche, avance/retard, fichiers suivis,
    indexés, conflits, non suivis), graphe `git log --all --graph`, branches
    locales et distantes avec suivi, stash (liste, push, pop) et blame par
    fichier. Lecture seule par défaut ; stash et application de hunk
    exigent une approbation.
- **« Ouvrir dans le Studio »** depuis un bloc de code du chat : l'extrait
  devient un tampon éditable avec un nom proposé selon le langage
  (`extrait.ts`, `extrait.rs`…), à enregistrer sous un chemin relatif au
  dossier de travail.
- **Backend** : module `studio.rs` (logique testable) et commandes
  `studio_list_dir`, `studio_search_files`, `studio_read_file`,
  `studio_save_file`, `studio_apply_hunk`, `studio_git_available`,
  `studio_git_status`,
  `studio_git_log`, `studio_git_branches`, `studio_git_blame`,
  `studio_git_stash_list`, `studio_git_stash_push`, `studio_git_stash_pop`,
  `studio_git_diff`. Types IPC ajoutés dans `packages/shared`.
- **Tests** : arborescence, refus des secrets et des échappements, lecture
  texte/image/binaire, recherche, sauvegarde approuvée et mtime périmé,
  application/rejet de hunk et détection de dérive, parsing statut / graphe /
  branches / blame / stash / diff, **dépôt Git réel temporaire** (statut,
  log, branches, blame, diff, stash push/pop), tests UI (explorateur,
  recherche, clavier, éditeur, diff viewer, ouverture d'un diff de flotte et
  de sous-agent), tests de store (sauvegarde, hunk, stash) et i18n fr/en.

### Décidé

- **Une seule source de vérité pour les chemins** : `studio::Workspace`
  valide tout chemin relatif (refus de `..`, des chemins absolus, de `.git`,
  des secrets et des liens symboliques hors racine) avant lecture, écriture
  ou appel Git. Les commandes Git passent le chemin en argument séparé
  (`-C <dir>`, `-- <path>`), sans shell, avec `GIT_TERMINAL_PROMPT=0`,
  `GIT_OPTIONAL_LOCKS=0`, un environnement minimal et un timeout de 15 s.
- **Application de hunk côté Rust plutôt que `git apply`** : le hunk est
  appliqué au fichier par correspondance exacte des lignes attendues
  (position du hunk puis fenêtre de ±200 lignes, refus si ambigu). Cela
  couvre les fichiers non suivis par Git et rend le rejet réversible sans
  toucher à l'index.
- **Écritures Git limitées** : seuls `stash push`, `stash pop` et
  l'application/rejet de hunk écrivent. Aucun `reset --hard`, aucun force
  push, aucun commit ni merge n'est exposé par le Studio.
- **Double barrière secrets** : le backend retire les sections sensibles du
  `git diff`, et le viewer ainsi que les panneaux de flotte/sous-agents
  réappliquent `filterSensitiveDiff` sur les diffs venus d'agents. Un secret
  ne peut donc pas apparaître dans le Studio même si un agent l'a modifié.
- **Aperçu ≠ éditeur** : les fichiers texte s'ouvrent directement dans
  l'éditeur (avec coloration), les images et binaires dans un aperçu dédié.
  Un fichier tronqué s'ouvre en lecture seule.
- **CodeMirror chargé en dynamic import** : chaque langage est un chunk
  séparé ; l'éditeur n'est chargé que lorsque la vue Studio est ouverte.

### Limites connues

- **CodeMirror en jsdom** : les tests UI remplacent `lib/codemirror` par un
  faux éditeur (création, `onChange`, destruction) ; le rendu réel n'est pas
  exercé dans jsdom, qui n'implémente pas `Range.getClientRects`. La
  coloration et la saisie sont vérifiées par la compilation TypeScript et le
  build, pas par un test DOM réel.
- **Application de hunk et contexte** : Git répète trois lignes de contexte
  autour de chaque hunk. Après l'application d'un hunk, le diff est rechargé
  avant d'en appliquer un autre ; appliquer plusieurs hunks « en aveugle »
  sur un fichier déjà modifié est refusé par la vérification de contenu.
- **Diff binaire** : le contenu n'est pas affiché (Git ne le fournit pas) ;
  le viewer indique « fichier binaire ».
- **Racine du dépôt obligatoire** : Git n'est activé que si le dossier de
  travail est la racine du dépôt. Un sous-dossier est refusé, car Git
  renverrait des chemins relatifs à la racine, hors du périmètre validé par
  le Studio.
- **Diff indexé** : `studio_git_diff` accepte `staged`, mais l'UI n'expose
  pour l'instant que le diff non indexé (`git diff`) ; `git diff --cached`
  reste disponible côté commande pour un usage futur.
- **Blame sur fichier supprimé** : refusé (le fichier doit exister) ; le
  statut le signale comme supprimé et le diff reste consultable.
- **Graphe** : limité aux 80 derniers commits (`-n 80`) avec décorations
  courtes ; les très gros dépôts demandent une pagination qui n'est pas
  encore exposée.
- **Stash** : push/pop du stash le plus récent ou d'un index précis ; pas de
  `apply`, pas de `drop` séparé, pas de message éditable après création.
- **Brouillons** : changer de fichier avec des modifications non enregistrées
  les abandonne (l'indicateur « Modifié » est visible, mais aucune boîte de
  dialogue ne bloque le changement). Appliquer ou rejeter un hunk sur le
  fichier ouvert exige qu'il soit enregistré : sinon l'opération est refusée
  avec un message explicite.
- **Secrets** : les fichiers sensibles sont exclus de l'arbre, de la
  recherche et des sections de diff (filtrage des blocs `diff --git`) ; un
  secret déjà présent dans un commit reste visible via `git log` (sujet et
  métadonnées uniquement, jamais le contenu).

### Vérifié

- **Dépôt Git réel temporaire** : `git init`, commit, modification, puis
  `studio_git_status` (branche `main`, fichier modifié), `studio_git_log`
  (commit et graphe), `studio_git_branches` (branche courante),
  `studio_git_blame` (auteur et lignes), `studio_git_diff` (+ligne), et
  `stash push` / `pop` réels avec retour du contenu d'origine. Un
  sous-dossier du dépôt est bien refusé (`studio_git_available` → faux).
- **Lecture réelle sur ce dépôt** : `git status --porcelain=v1 --branch`
  renvoie `## main...origin/main` et la liste des fichiers modifiés de la
  version 1.22.0 ; `git log --graph -n 6` affiche les six derniers commits
  (dont « mode conversation avec VAD, barge-in et TTS streaming ») ;
  `git blame --line-porcelain` sur `store/workspace.ts` attribue les lignes à
  « Action Azero » avec leur SHA.
- **Application de hunk réelle** : remplacement `deux` → `DEUX`/`deux-bis`
  puis rejet, contenu restauré à l'identique sur un fichier temporaire.
- **Refus vérifiés** : `.env`, `.ssh/config`, `.git/config`, `../secret`,
  chemins absolus, dépôt hors racine, hunk sans approbation, fichier modifié
  depuis l'ouverture, hunk dont le contenu ne correspond plus.
- **Tests** : 130 tests Rust `glm-desktop` passants (8 ignorés audio/Chrome),
  261 tests Rust dans le workspace (12 ignorés), 154 tests UI passants sur
  38 fichiers. `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `pnpm typecheck`, `pnpm --filter @glm/desktop test`, `cargo test
  --workspace` et `pnpm build` verts.
- **Application installée (1.22.0)** : paquet `pacman -U` puis lancement du
  binaire `/usr/bin/glm-desktop` sur la session Wayland réelle — fenêtre
  « GLM Desktop » ouverte en 526 ms, `Ctrl+Shift+G` affiche le Studio, l’onglet
  **Fichiers** liste le dossier de travail réel (`glm-desktop`, `tries`).
  Les interactions internes (recherche, clavier, éditeur, diff) restent
  vérifiées en jsdom et par les tests Rust sur dépôt Git réel, pas par clic
  manuel dans la fenêtre installée.

## [1.21.0] — 2026-12-13

### Ajouté

- **Mode Conversation (M11)** : nouvelle vue **Conversation** (barre latérale,
  `Ctrl+Shift+V`, badge permanent dans la topbar) qui enchaîne :
  - capture micro continue avec `pw-record` (`--raw`, s16, 16 kHz, mono),
    trame par trame (20 ms), sur le micro sélectionné dans Superwhisper ;
  - **VAD énergétique réglable** (seuil RMS logarithmique, attaque de 3 trames,
    pré-roll de 300 ms) qui clôt un segment après 300–2000 ms de silence ;
  - transcription du segment par le moteur existant (Superwhisper prioritaire,
    repli whisper-cli / commande), dans un fil dédié pour ne pas bloquer la
    capture ;
  - envoi automatique de la transcription au chat actif, puis lecture de la
    réponse par Piper ;
  - états visibles **Écoute / Réflexion / Parole**, niveau micro normalisé,
    transcription en direct, historique court des segments, bouton d'arrêt.
- **Barge-in** : quand l'utilisateur reprend la parole pendant la lecture, le
  backend tue le processus Piper/aplay courant (`SIGTERM` puis `SIGKILL`),
  vide la file de phrases, repasse en écoute et émet `voice://state` avec
  `barge_in: true`. Côté UI, la fin du message interrompu n'est pas relue.
  Le VAD de barge-in est plus strict (seuil × 2,5, attaque ~480 ms) pour
  limiter les déclenchements sur l'écho des haut-parleurs.
- **TTS streaming** : `SentenceStream` découpe les tokens au fil de l'eau sur
  la ponctuation (`. ! ? …`, sauts de ligne, `;`/`:` au-delà de 60 caractères)
  en préservant les décimaux (`1.21.0`), les abréviations (`M.`, `Dr`) et les
  guillemets fermants. Chaque phrase est synthétisée puis jouée dès qu'elle
  est complète ; un seul fil de lecture dépile la file, sans chevauchement.
- **Réglages Voix** : sensibilité du VAD, silence de fin de parole (300–2000 ms),
  vitesse Piper (`--length-scale`), volume Piper (`--volume`), barge-in,
  lecture auto, démarrage automatique du mode conversation. Toutes les valeurs
  sont bornées côté Rust (`glm_voice::VoiceSettings`). La vitesse et le volume
  Piper s'appliquent à la phrase suivante ; le VAD et le silence au prochain
  démarrage de l'écoute.
- **Backend** : `VoiceEngine` (`conversation.rs`) avec file de lecture
  annulable et PID publié. Nouvelles commandes Tauri :
  `voice_conversation_start`, `voice_conversation_stop`,
  `voice_conversation_status`, `voice_interrupt`, `voice_push_transcript`,
  `voice_speak_text`, `voice_speak_push`, `voice_speak_flush`.
  Nouveaux événements : `voice://state`, `voice://transcript`, `voice://level`.
- **Crate `glm-voice`** : logique pure testable sans matériel — VAD énergétique,
  découpage en phrases, accumulateur de streaming, lecture/écriture WAV PCM 16
  bits, réglages bornés.
- **Tests** : unitaires Rust (phrases, VAD, annulation, réglages, WAV),
  pipeline réel Piper → WAV → VAD → Superwhisper, démarrage/arrêt réel de la
  capture, annulation réelle d'une lecture Piper ; tests UI (vue Conversation,
  store voix, réglages Voix).

### Décidé

- **VAD énergétique plutôt que Silero** : un VAD neuronal exigerait `ort` /
  `onnxruntime` et un modèle ONNX supplémentaire (plusieurs Mo), pour un gain
  incertain dans une pièce calme. Le VAD RMS est déterministe, testable avec
  des échantillons générés, réglable et documenté. Silero pourra être proposé
  plus tard comme option si le bruit de fond devient un problème réel.
- **Capture par trames plutôt que segments `pw-record` successifs** : un seul
  processus `pw-record` tourne pendant le mode ; les segments sont assemblés
  en mémoire (pré-roll inclus), ce qui évite de perdre l'attaque des mots et
  les allers-retours de démarrage du micro.
- **Transcription détachée** : pendant la transcription, la boucle continue de
  lire le micro et jette les trames, sinon le tampon PipeWire se remplit et le
  prochain segment serait décalé.
- **Annulation par PID + génération** : chaque lecture possède une génération ;
  l'interruption incrémente la génération, vide la file, puis tue le PID publié.
  Le fil de lecture vérifie sa génération avant chaque phrase et pendant
  `aplay` (sondage 30 ms).
- **Aucun secret en base** : les réglages voix sont de simples nombres/booléens
  dans la table `settings` (préfixe `voice.`). Les chemins de voix et de modèle
  sont des chemins locaux, pas des secrets.

### Limites connues

- **Barge-in non validé au micro réel** pendant ce jalon : l'annulation du
  processus de lecture (Piper/aplay) est testée réellement, la détection de
  parole sur échantillons est testée, mais le couple « haut-parleurs + micro »
  n'a pas été instrumenté. Avec des enceintes, l'écho de Piper peut déclencher
  un barge-in involontaire ; un casque est recommandé (et affiché dans l'UI).
- La transcription Superwhisper prend typiquement 0,5–1,5 s par segment sur la
  machine de test (cloud/offline selon la configuration). Aucun chevauchement
  n'est possible : pendant « Réflexion », l'audio est ignoré et jeté.
- Le VAD énergétique ne distingue pas parole et bruit large bande (musique,
  ventilateur fort) : baisser la sensibilité ou utiliser un casque.
- Un segment raté (Superwhisper indisponible, silence) revient en écoute avec
  un message ; il n'est pas réessayé automatiquement.
- `pw-record` doit exposer le micro sélectionné dans Superwhisper ; sinon
  PipeWire choisit la source par défaut. Le mode est Linux/Wayland uniquement.
- Le découpage en phrases reste heuristique : une abréviation inconnue suivie
  d'une minuscule peut retarder la lecture jusqu'à la phrase suivante.

### Vérifié

- **Pipeline réel sans microphone** : phrase générée par Piper
  (`fr_FR-siwis-medium`), découpée par le VAD sur le WAV (trames de 20 ms à la
  fréquence réelle), transcrite par Superwhisper →
  « Bonjour, ceci est un test du mode conversation. ».
- **Annulation réelle de lecture** : `speak_text` lance Piper + `aplay`, puis
  `interrupt` tue le processus et vide la file (statut `idle`, `pending: 0`).
- **Capture réelle** : `pw-record` démarre et s'arrête proprement via
  `voice_conversation_start` / `voice_conversation_stop` sur la machine de
  test (micro webcam C270).
- **Tests** : 112 tests Rust `glm-desktop` + 17 `glm-voice` passants,
  8 tests ignorés (audio/micro/Chrome), 122 tests UI passants.
  `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `pnpm typecheck`, `pnpm --filter @glm/desktop test`,
  `cargo test --workspace` et `pnpm build` verts.
- **Fenêtre Tauri** : non lancée dans une session graphique réelle ; la vue
  Conversation est vérifiée en jsdom (états, transcription, arrêt, réglages) et
  la compilation Tauri est verte.

## [1.20.0] — 2026-12-13

### Ajouté

- **Génération d'images (M10)** : nouveau module `images.rs` et commandes
  `commands_images.rs`. Quatre providers :
  - **ComfyUI** local : workflow txt2img minimal au format API
    (`CheckpointLoaderSimple`, `CLIPTextEncode`, `EmptyLatentImage`,
    `KSampler`, `VAEDecode`, `SaveImage`), `POST /prompt`, polling
    `/history/<prompt_id>` puis récupération du PNG via `/view`, délai
    configurable et erreurs détaillées (`status_str`, `exception_message`).
  - **Automatic1111** local : `POST /sdapi/v1/txt2img` (prompt, dimensions,
    étapes, prompt négatif), décodage base64.
  - **OpenAI** (cloud, opt-in) : `POST /v1/images/generations`, clé lue dans le
    Secret Service du provider sélectionné, réponses `b64_json` ou URL
    temporaire, tailles ramenées au format accepté par l'API.
  - **Gemini / Imagen** (cloud, opt-in) : `POST /v1beta/models/<modèle>:predict`
    (Imagen), `predictions[].bytesBase64Encoded`. Aucun faux succès : une
    réponse sans image produit une erreur explicite.
- **Réglages Images** : provider, URL de base, modèle/checkpoint, taille par
  défaut (256–2048, pas de 64), étapes, prompt négatif, délai maximal, provider
  cloud et clé associée, **activation cloud explicite** (désactivée par
  défaut). Bloc « Vision des pièces jointes » pour `vision.provider` /
  `vision.model`.
- **Outil agent `generate_image(prompt, size)`** : local (ComfyUI/A1111)
  direct, cloud soumis à **approbation explicite par appel** ; taille bornée et
  arrondie. L'image est enregistrée dans la galerie, l'outil renvoie le chemin,
  le provider et le modèle.
- **Outil agent `ocr(image_path, lang)`** classé **SAFE** : OCR tesseract avec
  langues paramétrables (`fra+eng` par défaut), repli automatique sur les
  langues réellement installées, erreurs claires si l'image ou tesseract manque.
- **OCR des PDF scannés** : quand un PDF n'a aucune couche texte,
  `documents::ingest_path` rend les pages avec `pdftoppm`/`pdftocairo` (200 dpi)
  puis les OCRise une par une avant l'ingestion M9. Message explicite si
  poppler est absent.
- **Galerie locale** : nouvelle vue **Galerie** dans la barre latérale,
  responsive 1024→1920 px, grille de cartes, affichage du prompt, provider,
  dimensions, taille et date, filtre par provider, favoris, export PNG,
  suppression confirmée, ouverture dans la visionneuse et **envoi dans le
  chat** (pièce jointe du composer). Les PNG vivent dans
  `~/.local/share/glm-desktop/images/` (nom horodaté + empreinte SHA-256) ;
  les fichiers déposés manuellement dans ce dossier sont importés
  automatiquement. Miniatures servies par le protocole `asset:` (Tauri) avec
  portée limitée au dossier de la galerie.
- **Migration SQLite v16 idempotente** : table `images` (id, path, prompt,
  provider, model, width, height, bytes, favorite, created_at) et index
  (`created_at`, `provider`). Aucun secret en base.
- **Vision des pièces jointes** : une conversation contenant des images jointes
  est routée vers le modèle multimodal actif, ou vers le couple
  `vision.provider`/`vision.model` configuré si le modèle sélectionné ne lit
  pas les images. Le provider/modèle réellement utilisés sont inscrits sur le
  message assistant ; un secours indisponible est ignoré sans casser l'envoi.
- **Commandes Tauri** : `images_generate`, `images_list`, `images_providers`,
  `images_delete`, `images_favorite`, `images_export`, `images_open` et
  événement `images://generated`.
- Chaînes fr/en pour la galerie, les réglages Images et les erreurs OCR.

### Décidé

- **Gemini images = Imagen `:predict`** : l'API Generative Language actuelle
  expose la génération d'images via les modèles Imagen. Le modèle par défaut est
  `imagen-3.0-generate-002` ; il reste modifiable. Aucun emplacement factice
  n'est exposé : sans clé Google valide, l'outil échoue avec un message clair.
- **Format PNG uniquement** : tous les providers retenus renvoient du PNG.
  Une réponse JPEG/WebP est refusée plutôt que renommée en `.png`.
- **Pas d'auto-attachement du résultat `generate_image` au composer** : l'image
  est enregistrée dans la galerie et le chemin est renvoyé, pour éviter de
  ré-envoyer un PNG généré à chaque message suivant (le composer joignant déjà
  les images de la session). L'envoi explicite se fait depuis la Galerie.
- **Protocole `asset:`** (feature `protocol-asset`) plutôt que des data URLs :
  les miniatures sont chargées à la demande par la webview, sans saturer la
  mémoire JavaScript. La portée est limitée à
  `$APPDATA/glm-desktop/images/**`.

### Limites connues

- **ComfyUI, Automatic1111, OpenAI et Gemini n'étaient pas disponibles sur la
  machine de test** (ports 8188/7860 fermés, aucune clé). Les quatre providers
  sont vérifiés par des **serveurs TCP locaux simulés** (succès et erreur) et
  par les parseurs unitaires, pas par un appel réel. Un test manuel réel reste
  nécessaire avec un ComfyUI/A1111 lancé ou une clé cloud.
- Les tests OCR réels utilisent `pango-view` + tesseract 5.5.5. Seule la langue
  `eng` est installée ici : `fra+eng` se replie silencieusement sur `eng`
  (comportement voulu et testé). Pour l'OCR français, installer
  `tesseract-data-fra`.
- `generate_image` produit une **image carrée** (`size` unique) ; la vue
  Galerie permet aussi de générer en carré. Les réglages largeur/hauteur
  servent à l'outil quand `size` est absent. OpenAI/Imagen imposent des formats
  voisins (1024×1024, 1792×1024, 1024×1792, ratios 16:9/9:16).
- Les miniatures passent par le protocole `asset:` ; si le dossier de données
  est déplacé hors de `$APPDATA` (XDG personnalisé non standard), elles peuvent
  ne pas s'afficher (l'export et l'envoi au chat continuent de fonctionner).
- Aucun redimensionnement d'image n'est fait côté Rust : la galerie affiche le
  PNG complet avec `object-fit: cover`.
- La fenêtre Tauri n'a pas été lancée dans une session graphique réelle pendant
  ce jalon : la compilation, la configuration `protocol-asset` et les tests UI
  (jsdom) sont verts, mais l'affichage effectif des miniatures `asset:` en
  webview reste à confirmer visuellement.

### Vérifié

- **Mocks HTTP réels** : mini-serveur TCP local pour ComfyUI (prompt →
  historique vide → historique terminé → `/view`), erreur ComfyUI
  (`execution_error`), A1111 (succès base64 et HTTP 500), OpenAI (`b64_json`)
  et Gemini (`predictions[].bytesBase64Encoded`).
- **OCR réel** : PNG 900×240 généré avec `pango-view` contenant
  « OCR GLM 2026 », relu par tesseract (`eng`) → texte retrouvé. PDF scanné
  généré avec ImageMagick (aucune couche texte), rendu `pdftoppm` puis OCR
  page par page → « DOCUMENT SCANNE » retrouvé.
- **Migration réelle** : copie de la base applicative en v15 migrée vers v16
  (15 → 16), table `images` créée, réouverture idempotente.
- **Tests** : 218 tests Rust passants (9 ignorés : manuels/audio/Chrome),
  105 tests UI passants. `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm typecheck`,
  `pnpm --filter @glm/desktop test`, `cargo test --workspace` et `pnpm build`
  verts.

## [1.19.0] — 2026-12-13

### Ajouté

- **Bibliothèque de documents (M9)** : nouvelle vue **Documents** dans la
  barre latérale (ajout par dialogue ou glisser-déposer, liste avec statut et
  nombre d'extraits, réindexation, suppression, recherche hybride avec sources
  cliquables, corpus et quota). Interface responsive 1024→1920 px, design
  Graphite Aurora, chaînes fr/en.
- **Migration SQLite v15 idempotente** : tables `documents`, `document_chunks`,
  FTS5 `document_chunks_fts` avec triggers, table `embedding_cache` et index.
  Toutes les créations utilisent `IF NOT EXISTS`.
- **Ingestion** : PDF (nombre de pages réel), DOCX, PPTX (diapositives), XLSX /
  XLS / ODS, EPUB (ordre du spine OPF), HTML nettoyé (scripts/styles retirés),
  TXT, Markdown, CSV et code. Métadonnées : nom, type, taille, pages et titre
  détecté. Taille maximale de 8 Mo par fichier, quota de corpus réglable
  (512 Mo par défaut).
- **Découpage RAG** dans `glm-memory` : titres et paragraphes, cible d'environ
  3 200 caractères (~800 tokens), chevauchement de 15 %, métadonnées page et
  section. Fonctions publiques et tests unitaires dédiés.
- **Embeddings configurables** : Ollama local par défaut (`nomic-embed-text`,
  `/api/embed` avec repli `/api/embeddings`), OpenAI-compatible
  (`/v1/embeddings`, `text-embedding-3-small`, clé lue dans le Secret Service),
  et repli local déterministe (`local-hash-256`, mots et trigrammes hachés,
  normalisés L2). Lots de 32 et cache par couple hash d'extrait + modèle.
- **Recherche hybride** : BM25 FTS5 + cosinus calculé en Rust, fusion
  Reciprocal Rank Fusion (`k = 60`), top-k réglable (défaut 8). Nouvelle
  commande `search_messages_hybrid` (rerank cosinus local des candidats BM25)
  sans modifier `search_messages`.
- **Outil agent `rag_search(query, top_k)`** classé **SAFE**, résultats avec
  fichier, page/section, score et chemin. Les sources apparaissent dans le
  journal d'outils et en puces cliquables sous le message assistant.
- **Injection optionnelle** des meilleurs passages (BM25, 4 extraits) dans le
  prompt système via `documents.inject`, désactivée par défaut.
- **Commandes Tauri** : `documents_list`, `documents_ingest`,
  `documents_reindex`, `documents_delete`, `documents_search`,
  `documents_stats`, `documents_open_path`. File d'indexation sérialisée avec
  un événement `documents://progress` par document (`indexing`, `ready`,
  `failed`).
- **Réglages Documents & RAG** : moteur d'embeddings, modèle, URL de base,
  provider OpenAI-compatible, top-k, quota et injection.

### Décidé

- **Vecteurs en BLOB SQLite, sans sqlite-vec** : l'extension n'est pas
  disponible dans l'environnement de build. Les vecteurs `f32` little-endian
  sont stockés dans `document_chunks.embedding`, le cache dans
  `embedding_cache`, et le cosinus est calculé en Rust. Cette décision ne
  bloque pas la livraison et reste compatible avec une future extension.

### Limites connues

- Le repli local est lexical (hash de tokens/trigrammes), pas un vrai modèle
  sémantique : il garantit un fonctionnement hors ligne, avec une qualité
  inférieure à `nomic-embed-text`.
- L'injection dans le prompt utilise BM25 uniquement (pas d'appel réseau
  pendant l'envoi du message) ; `rag_search` et la vue Documents utilisent la
  recherche hybride complète.
- Les images ne sont pas ingérées dans la bibliothèque (l'OCR reste réservé
  aux pièces jointes de conversation).
- Si le provider d'embeddings échoue, les extraits sont réindexés avec le
  modèle local ; les vecteurs d'un autre modèle ne sont pas comparés entre eux.

### Vérifié

- **PDF réel** : PDF d'une page généré avec Chrome headless, indexé dans une
  base mémoire (1 extrait, 1 page, titre « Oiseaux de Nouvelle-Zélande »),
  recherche « kiwi oiseau nocturne » → bon extrait en mode hybride avec page 1
  et source `essai.pdf`.
- **Migration réelle** : copie de la base applicative réelle en v14 migrée vers
  v15 (14 → 15), réouverture idempotente, tables documents lisibles.
- **Tests** : 194 tests Rust passants (9 ignorés : manuels/audio/Chrome),
  97 tests UI passants. `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm typecheck`,
  `pnpm --filter @glm/desktop test`, `cargo test --workspace` et `pnpm build`
  verts.

## [1.18.2] — 2026-12-13

### Corrigé

- **« No speech detected » à chaque dictée** : `pw-record` était arrêté par
  SIGKILL, ce qui laissait l'en-tête WAV avec une taille de données à zéro.
  Superwhisper ne lisait alors aucun échantillon. L'enregistreur reçoit
  maintenant **SIGINT** et finalise proprement le WAV avant transcription.
- Le micro sélectionné dans Superwhisper reste utilisé.
- Message d'absence de parole traduit et indicateur d'enregistrement conservés.

### Vérifié

- Test réel : enregistrement par l'application + lecture d'une phrase →
  transcription correcte (« Bonjour, ceci est un test de dictée… »).
- 93 tests UI et 172 tests Rust ; fmt, clippy, tsc et build verts.

## [1.18.1] — 2026-12-13

### Corrigé

- **Dictée Superwhisper** : l'enregistrement utilise désormais le **microphone
  sélectionné dans Superwhisper** (`superwhisper audio show`), et non plus
  seulement la source par défaut de PipeWire. Évite les « No speech detected »
  quand le micro choisi diffère de la source système.
- Message traduit et actionnable : « Aucune parole détectée. Parlez pendant
  l'enregistrement… » au lieu de l'erreur brute anglaise.
- Indicateur **« Dictée en cours — parlez maintenant (8 s)… »** sous le
  composer, et notice « Enregistrement 5 s — parlez maintenant… » pour le test.

### Vérifié

- Enregistrement via le micro sélectionné + lecture d'une phrase réelle :
  transcription correcte par Superwhisper.
- 93 tests UI et 172 tests Rust ; fmt, clippy, tsc et build verts.

## [1.18.0] — 2026-12-13

### Ajouté

- **Synthèse vocale Piper complète** : détection de `piper` dans le PATH,
  `~/.local/bin` ou l'outil `uv`, et détection automatique de la première voix
  `.onnx` installée dans `~/.local/share/glm-desktop/tts/voices/`.
- Bouton **« Tester la synthèse »** dans Réglages → Voix, en plus du test de
  dictée.
- La lecture d'un message et la lecture automatique des réponses utilisent la
  voix Piper détectée, sans chemin à saisir.
- Voix française `fr_FR-siwis-medium` installée et configurée sur la machine.

### Vérifié

- `piper` réel avec la voix française : WAV généré et joué via `aplay`.
- Test backend `speaks_with_installed_piper` réussi.
- 93 tests UI et 171 tests Rust ; fmt, clippy, tsc et build verts.

## [1.17.1] — 2026-12-13

### Modifié

- **Mises à jour** : retour à la vérification publique simple des releases
  GitHub, le dépôt étant redevenu public. Le champ « Jeton GitHub », les
  commandes associées et l'authentification des téléchargements ont été retirés.
- Le jeton précédemment enregistré dans le trousseau a été supprimé.

## [1.17.0] — 2026-12-13

### Ajouté

- **Dictée Superwhisper (Omarchy)** : l'application utilise le service
  Superwhisper configuré sur la machine (`superwhisper transcribe` + `read`)
  pour la dictée, avec repli automatique sur whisper-cli ou une commande
  personnalisée.
- Nouveau sélecteur **Moteur de dictée** dans Réglages → Voix : Automatique,
  Superwhisper, Whisper local ou commande personnalisée.
- Les réglages Voix (modèle Whisper, commande STT, voix Piper) sont désormais
  lus depuis la base et réellement appliqués — auparavant seules les variables
  d'environnement étaient prises en compte.
- La synthèse Piper utilise la voix .onnx choisie dans les réglages.

### Vérifié

- Échantillon audio réel transcrit via `superwhisper transcribe` et le service
  Superwhisper : « My fellow Americans, ask not what your country can do for
  you… ».
- Statut `STT : superwhisper` affiché dans l'app installée.
- 94 tests UI et 171 tests Rust ; fmt, clippy, tsc et build verts.

## [1.16.2] — 2026-12-13

### Corrigé

- **Mises à jour d'un dépôt privé** : l'updater peut s'authentifier auprès de
  l'API GitHub et des URLs de téléchargement avec un **jeton fine-grained en
  lecture seule**, stocké dans le trousseau système. Nouveau champ « Jeton
  GitHub (dépôt privé) » dans Réglages → Mises à jour.
- Le jeton peut aussi venir des variables `GH_TOKEN` / `GITHUB_TOKEN`.
- Sans jeton, l'erreur brute « 404 Not Found » est remplacée par un message
  actionnable indiquant d'ajouter un jeton ; un jeton refusé est signalé
  explicitement.

### Vérifié

- `check_update` réel avec `GH_TOKEN` : release `v1.16.1`, paquet et
  `SHA256SUMS` récupérés. 93 tests UI et 169 tests Rust ; fmt, clippy, tsc et
  build verts.

## [1.16.1] — 2026-12-13

### Corrigé

- **UI** : topbar groupée avec séparateurs et menu ⋯, espacements systématisés
  (8 px entre contrôles, 16 px entre groupes, 12 px de marge de fenêtre),
  exports regroupés en un menu, apparence regroupée, hauteur de topbar unifiée.
- **Panneau droit** : en-tête autonome avec onglets et fermeture, largeur
  réductible (`clamp(300px, 30vw, 420px)`), info-bulle « Fermer le panneau »
  clampée dans le viewport.
- **Accueil** : CTA en ligne ou en colonne selon la largeur, sans wrap 2+1.
- **Composer** : footer espacé, indices sur une seule ligne tronquée.
- **Artifacts/Tâches** : cadre pointillé avec marges internes, sans débordement.
- **Robustesse** : minWidth/minHeight 1024×680, vues compactées sous 760 px
  (Réglages), captures 1920 → 1024 sans chevauchement ni scroll horizontal.

### Vérifié

- Captures AVANT/APRÈS aux tailles 1920×1040, 1440×900, 1280×800, 1100×700,
  1024×680 sous Hyprland (échelle 1).
- 92 tests UI et 169 tests Rust ; fmt, clippy, tsc et build verts.

## [1.16.0] — 2026-12-13

### Ajouté

- **Contexte Ollama configurable** : le fournisseur Ollama utilise l'API native
  `/api/chat` avec `options.num_ctx`. La valeur par défaut passe de 8 192 à
  **32 768 tokens**, et un champ « Taille du contexte (tokens) » apparaît dans
  l'éditeur du fournisseur (Réglages → Modèles). Le libellé « Type de
  fournisseur » remplace « Protocole » et propose « Ollama (natif) ».
- **Agrandissement automatique** : si Ollama répond 400 avec une erreur de
  contexte (`exceeds the available context size`, `context length exceeded`…),
  la requête est réessayée en doublant `num_ctx` (jusqu'à 262 144, 4 essais)
  sans interrompre la génération.
- **Erreur actionnable** : si la fenêtre reste insuffisante, le message indique
  le modèle, la valeur utilisée, le plafond et le chemin pour l'augmenter
  (Réglages → Modèles).

### Vérifié

- Ollama réel (`qwen2.5:1.5b`) : message simple avec `num_ctx=8192` puis défaut
  `num_ctx=32768` ; `ollama ps` confirme `CONTEXT 32768`.
- Corps HTTP natif capturé par un serveur de test : `options.num_ctx` présent,
  doublement 1024 → 2048 après une erreur de contexte.
- 83 tests UI et 169 tests Rust ; fmt, clippy, tsc et build verts.

## [1.15.2] — 2026-12-12

### Corrigé

- **Liste des raccourcis complète** dans Réglages : terminal (``Ctrl + ` ``),
  sélecteur de modèle, connexions, Mission Control, aperçu navigateur et reprise
  d'exécution (`Ctrl + Shift + Entrée`) y figurent désormais, avec la
  description exacte de `Ctrl + Shift + N` (nouvelle conversation ou mission).

## [1.15.1] — 2026-12-12

### Corrigé

- **« Toujours autoriser » pour les outils MCP** : le bouton n'est plus
  désactivé. Les outils MCP restent soumis à approbation, mais l'utilisateur
  peut choisir de les mémoriser pour la session ou de façon persistante, comme
  les autres outils. Le blocage des arguments référençant un secret reste actif.

## [1.15.0] — 2026-12-12

### Ajouté

- **Computer Use** : serveur MCP Playwright pré-configuré et activé par défaut ;
  outils `browser_navigate`, `browser_click`, `browser_screenshot`,
  `browser_evaluate` (approbation requise) et `browser_get_console_logs`.
- **Multimodal** : les images renvoyées par MCP sont conservées ; les captures
  sont enregistrées et décrites par le modèle actif s'il est multimodal, ou par
  le modèle de secours `vision.provider` / `vision.model`.
- **Boucle de vérification UI** : le prompt système impose de lancer le serveur,
  naviguer sur localhost, capturer l'écran et lire la console après toute
  modification front-end.
- **Tâches asynchrones** : `run_in_background(command, task_name)` dans un
  sous-processus sandboxé, `check_background_task(task_name)` pour les logs et
  le code de sortie ; limite de 8 tâches simultanées.
- **Mission Control** : panneau latéral (Ctrl+Maj+T) listant les tâches avec
  statut, durée, logs et arrêt individuel ; toasts de fin ou d'échec.
- **Aperçu navigateur** : onglet latéral (Ctrl+Maj+R) affichant l'URL suivie par
  l'agent, avec saisie d'URL et rechargement.
- **Fermeture** : si des tâches tournent, choix entre les laisser continuer en
  daemon (processus orphelin) ou les annuler avant de quitter.

### Vérifié

- Page HTML locale servie sur `localhost:8765`, navigation Playwright, capture
  d'écran et titre `Mission Control Test` confirmé.
- Erreur JS injectée (`notDefinedFunction is not defined`) retrouvée via
  `browser_get_console_logs`, fichier corrigé par l'agent, console vérifiée.
- `sleep 10 && echo Done` lancé en arrière-plan : chat immédiatement utilisable,
  carte Mission Control « Terminée, 10 s, code 0 » et toast affiché.
- 81 tests UI et 164 tests Rust ; fmt, clippy, tsc et build verts.

## [1.14.0] — 2026-12-12

### Ajouté

- **MCP étendu** : transports stdio, HTTP streamable et SSE, connexion
  automatique des serveurs activés au démarrage, découverte dynamique des
  outils dans le registre agent, panneau MCP existant (statut + outils).
- **Sécurité MCP** : les outils MCP restent soumis à approbation et à la liste
  noire ; toute référence à un secret (`.env`, `.ssh`, `*.pem`, `*.key`) dans
  les arguments est bloquée.
- **Sous-agents** : outil `spawn_subagent(task_description, worktree_path)`,
  jusqu'à 3 en parallèle, budget isolé de 20 itérations, contexte propre,
  rapports finaux avec diff Git, outils `wait_subagent`, `subagent_status` et
  `cancel_subagent`.
- **Vue sous-agents** sous le chat : cartes empilées en temps réel (statut,
  branche, worktree, tâche), arrêt individuel, panneau dépliable avec
  raisonnement, logs d'outils, rapport et diff.
- Les commandes d'arrêt d'un sous-agent sont indépendantes de l'orchestrateur.

### Vérifié

- MCP local réel : outil `mcp__glm-builtin__current_time` découvert, approuvé,
  exécuté (`2026-12-12 20:15`).
- Orchestration réelle : deux worktrees, deux sous-agents lancés en parallèle,
  rapports récupérés via `wait_subagent`, cartes UI affichées.
- 78 tests UI et 161 tests Rust ; fmt, clippy, tsc, vitest et build verts.

## [1.13.0] — 2026-12-12

### Ajouté

- **Mémoire persistante inter-sessions** : mémoire projet (conventions),
  mémoire utilisateur (préférences) et leçons apprises, injectées dans le
  prompt système de chaque session. Outil `save_memory` pour que l'agent
  enregistre lui-même une note durable.
- **Réglages → Mémoire** : accès direct au panneau de gestion (lire, modifier,
  supprimer), avec les types Projet / Utilisateur / Leçon.
- **Checkpoints Git automatiques** avant `edit_file`, `write_file` et commandes
  WRITE/DESTRUCTIVE, uniquement si le dépôt est propre. Bandeau
  « Checkpoint créé : a1b2c3d » avec bouton
  « Restaurer l'état avant l'exécution ».
- **Outil `rollback_to_checkpoint`** (approbation requise) pour restaurer le
  dernier checkpoint de la session ; UI synchronisée après rollback.
- **Exploration Git isolée** : outils `create_worktree`, `merge_worktree`
  (approbation) et `remove_worktree` (approbation).
- Migration SQLite **v14** : table `agent_checkpoints`.

### Vérifié

- `edit_file` réel : checkpoint créé (`dcab139`), fichier modifié.
- `rollback_to_checkpoint` réel : fichier restauré, dépôt propre, checkpoint
  marqué restauré.
- `save_memory` réel : mémoire projet enregistrée et injectable.
- `create_worktree` réel : worktree et branche `glm/…` créés.
- 74 tests UI et 161 tests Rust ; fmt, clippy, tsc, vitest et build verts.

## [1.12.0] — 2026-12-12

### Ajouté

- **Classification de sécurité des commandes** : SAFE (lecture), WRITE
  (modification projet), DESTRUCTIVE (suppression/reset), PRIVILEGED
  (sudo/su). SAFE/WRITE s'exécutent directement, DESTRUCTIVE demande une
  confirmation explicite avec avertissement, PRIVILEGED est bloqué.
- **Garde-fou secrets** : toute commande ou lecture visant `.env`, `*.pem`,
  `*.key`, `.ssh/*`, `id_rsa`, etc. est bloquée et l'erreur est renvoyée à
  l'agent. `grep_search` et `list_files` ignorent ces fichiers.
- **Badges de sécurité** dans « Outils utilisés » (SAFE, WRITE, DESTRUCTIVE,
  PRIVILEGED, BLOQUÉ) et bandeau d'avertissement dans le terminal lorsqu'une
  commande destructrice attend une confirmation.
- **Nouveaux outils d'édition atomique** : `edit_file` (remplacement exact et
  unique), `read_file_range` (plage de lignes), `grep_search` (regex avec
  numéros de ligne), `list_files` (récursif, ignore `.git` et
  `node_modules`).
- **Environnement assaini** : `run_command` repart d'un environnement vidé
  (PATH/HOME/TERM uniquement), sans variables sensibles ni accès
  presse-papiers ; `run_shell` reste sandboxé via bubblewrap sans réseau.
- Migration SQLite **v13** : colonne `security` sur `tool_calls`.

### Vérifié

- Commande `rm` réelle : avertissement destructif, confirmation, exécution et
  badge DESTRUCTIVE enregistré.
- Tests unitaires : classification, secrets, retry, édition atomique, plages,
  grep/list, environnement nettoyé, timeout.
- 73 tests UI et 158 tests Rust ; fmt, clippy, tsc, vitest et build verts.

## [1.11.0] — 2026-12-12

### Ajouté

- **Budget d'itérations dynamique** : 10 (chat), 30 (recherche / web /
  analyse) et 50 (exécution / code), configurables dans Réglages → Général →
  Boucle d'agent. Le mode s'élargit automatiquement dès qu'un outil web ou
  terminal/code est utilisé.
- **Badge d'itérations** dans le composer (« Itérations : 12/30 ») avec code
  couleur par mode.
- **Checkpoint automatique** à l'épuisement du budget : le modèle résume
  l'accompli, les résultats et la prochaine étape, puis l'agent se met en
  pause au lieu d'échouer.
- **Reprise** : bouton « Continuer l'exécution (Réinitialiser le budget) » qui
  réinjecte le checkpoint et relance la boucle avec un nouveau budget.
- **Gestion des échecs d'outils** : retry silencieux une fois, message d'erreur
  explicite (« utilise un plan B »), et échec technique qui **ne consomme pas**
  d'itération.
- **Compression de contexte** : à partir de 15 itérations, puis tous les 10
  tours, les anciennes observations d'outils sont tronquées et les résultats
  récents conservés.
- Garde-fou anti-boucle infinie (plafond d'attempts) et tests unitaires
  (modes, budgets, compaction, reprise UI).

### Vérifié

- Budget réduit à 2 : badge `2/2`, checkpoint généré, bouton de reprise visible.
- Reprise du checkpoint testée côté store/backend.
- 72 tests UI et 151 tests Rust ; fmt, clippy, tsc, vitest et build verts.

## [1.10.0] — 2026-12-12

### Ajouté

- **Panneau terminal intégré** ancré sous le chat, redimensionnable à la
  souris, repliable, avec onglets multiples (création/fermeture), buffer
  effaçable et indicateur en cours/terminé avec code de sortie.
- **PTY réel** (`portable-pty`) : shell système persistant par onglet, couleurs
  ANSI, redimensionnement du PTY, `Ctrl+C` (SIGINT), `Ctrl+D` (EOF),
  `Ctrl+L` (effacement).
- Titre d'onglet synchronisé avec le répertoire courant (`zsh — ~/projet`).
- **Outil agent `run_command`** : commande shell, `cwd`, timeout configurable
  (120 s par défaut, 600 s max), sortie stdout/stderr et code de sortie
  renvoyés au modèle. Toujours soumis à approbation et **jamais
  auto-approuvable** (liste noire « shell »).
- Raccourci **Ctrl+`** pour afficher/masquer le terminal et rendre le focus au
  terminal ou au composer.
- Tests UI (onglets, envoi, sortie, code de sortie, fermeture) et Rust
  (`run_command` succès/échec/timeout, registre d'outils).

### Vérifié

- Shell réel : `ls`, `pwd`, `cd /tmp` (titre mis à jour), `echo $?`, `false`
  (code 1), commande longue interrompue par Ctrl+C.
- Appel agent réel `run_command` : approbation, sortie `TEST_RUN_COMMAND`,
  code 0.
- 69 tests UI et 148 tests Rust ; fmt, clippy, tsc, vitest et build verts.

## [1.9.0] — 2026-12-12

### Ajouté

- **Registre d'agents extensible** : `AgentSpec` unifié (détection, template
  headless, format de sortie, hint d'installation, documentation, avatar),
  détection au démarrage et bouton « Réévaluer ».
- **14 adaptateurs intégrés** : Claude Code, OpenCode, Codex CLI, Gemini CLI,
  Aider, Goose, Crush, Amp, Qwen Code, GitHub Copilot CLI, Amazon Q Developer
  CLI, Droid, iFlow CLI et Plandex. Chaque fiche indique la version détectée ou
  une commande d'installation copiable ; le statut de validation réelle est
  documenté dans `docs/ADAPTERS.md`.
- **Galerie groupée** dans « Nouvelle mission » : Installés / Disponibles /
  Personnalisés, recherche instantanée, badges, documentation et hints.
- **Agents personnalisés** (table `custom_agents`, migration v12) : nom, avatar
  procédural, commande de détection, template `{{mission}}` / `{{cwd}}` /
  `{{timeout}}`, format `plain`/`ndjson`/`json`, variables d'environnement.
  Création, édition, suppression et **testeur intégré** dans un dossier
  temporaire.
- **Rendu de template sans shell** : la mission reste un seul argument, même
  avec guillemets, `$` ou `;`.
- Compteur dans la Flotte : « X installés · Y disponibles · Z personnalisés ».

### Vérifié

- Non-régression OpenCode : mission git réelle, worktree, diff `+1`, kanban et
  stats.
- Aider 0.86.2 installé via `uv` puis mission réelle : fichier créé et diff
  vérifiés.
- Agent personnalisé créé et testé via l'UI (wrapper local), mission exécutée
  en worktree avec carte, sortie et diff.
- Les cartes « Disponibles » affichent leur hint sans erreur.
- 66 tests UI et 146 tests Rust ; fmt, clippy, tsc, vitest et build verts.

## [1.8.1] — 2026-12-12

### Corrigé

- **Suppression des souvenirs** : la boîte de confirmation « Vider toute la
  mémoire ? » et « Effacer ce souvenir ? » passait sous le panneau Mémoire
  (z-index), ce qui masquait et rendait inutilisable le bouton de confirmation.
  Les modales passent désormais au-dessus des panneaux latéraux ; la
  suppression unitaire et la purge complète sont de nouveau opérationnelles.
- Tests de régression ajoutés pour la suppression unitaire et le vidage complet.

## [1.8.0] — 2026-12-12

### Ajouté

- **Bouton « Toujours autoriser »** dans la modale d'approbation d'outil, avec
  deux portées : **Cette session** (mémoire, jusqu'au redémarrage) et
  **Pour toujours** (SQLite). Clic simple = persistant, `Maj+Entrée` =
  persistant, `Entrée` = une fois, `Échap` = refuser.
- **Liste révocable dans Réglages → Confidentialité → Outils & approbations** :
  outil, portée, nombre d'utilisations, dernier usage, révocation unitaire et
  globale.
- **Liste noire de sécurité** : shell, écriture/suppression de fichiers,
  envois via connecteurs, requêtes web sortantes et outils MCP externes ne
  sont jamais auto-approuvables par défaut ; le bouton est grisé avec une
  explication. Surcharge explicite possible en mode avancé.
- **Mode confiance opt-in** (désactivé par défaut) pour zéro confirmation,
  avec avertissement de sécurité visible.
- **Badge « auto »** dans l'accordéon « Outils utilisés » pour chaque outil
  exécuté sans modale, et compteurs d'usage en temps réel.
- Migration SQLite **v11** : `tool_approvals`, `tool_approval_blacklist`,
  colonne `auto_approved` sur `tool_calls`. Aucune donnée secrète.

### Vérifié

- Cycle réel complet : modale → « Toujours autoriser » → second appel sans
  modale et badge « auto » ; persistance après redémarrage ; révocation
  unitaire et globale ; portée session effacée au redémarrage ; outil sensible
  (`fetch_url`) toujours confirmé avec bouton grisé.
- 58 tests UI et 142 tests Rust ; fmt, clippy, tsc, vitest et build verts.

## [1.7.0] — 2026-12-12

### Ajouté

- **Système de Connexions** (`glm-connect`) : trait de connecteur, capacités
  (`read_messages`, `send_message`, `list_channels`, `read_events`,
  `create_event`, `search_notes`, `read_note`, `append_note`, `list_repos`,
  `read_issues`, `create_issue`, `create_page`), statuts temps réel, OAuth2
  loopback avec PKCE, jetons/mots de passe dans le **Secret Service**
  uniquement, lecture seule par défaut, approbation avant chaque envoi.
- **12 connecteurs** : Telegram, WhatsApp (passerelle locale Baileys, QR code
  dans la modale), Discord, Matrix, Gmail, Google Calendar, IMAP/SMTP,
  Outlook/M365, Obsidian (Local REST API), Notion, GitHub et Slack.
- **Panneau Connexions** : 12 cartes groupées (Messageries, Email & Calendrier,
  Productivité & Forge), recherche, statuts vert/orange/rouge/gris, compteur
  d'actifs, « Tout réévaluer », modale de détail (capacités, étapes d'auth,
  configuration, test, déconnexion, purge, journal des 5 dernières syncs),
  flux unifié des 10 derniers événements.
- **Réglages → Connexions** : activation par connecteur, autorisation d'envoi,
  purge des données, intervalle de synchronisation (30 s à 15 min).
- **Boucle de fond** non bloquante avec rate-limit (1 appel / 2 s / service),
  événements `connections://update`, journal et flux.
- **Tool-calling** : chaque capacité devient `connection_<id>_<capability>`,
  avec approbation pour les envois/créations et respect du mode lecture seule.
- **Barre de source** sur les réponses ayant utilisé un connecteur.

### Vérifié

- OAuth2 loopback complet contre un serveur mock local (PKCE, state, callback,
  échange du code) en test Rust.
- Tool-calling réel : **GitHub** avec PAT du compte (liste des dépôts réelle),
  **Telegram** et **Slack** via APIs mock, source affichée sur la réponse.
- Sync automatique réelle sur les connecteurs mock (journal et événements).
- Aucun jeton dans SQLite : seuls les états/configurations non secrètes sont
  stockés.
- 48 tests UI (+4 connexions, source message) et 135 tests Rust ; fmt, clippy,
  tsc et vitest verts.

### Limites

- Telegram réel et WhatsApp réel nécessitent un bot @BotFather / un compte
  WhatsApp à appairer, non disponibles dans cet environnement ; validation par
  mocks locaux. IMAP/SMTP est vérifié par configuration et code, sans serveur
  de messagerie réel ici.
- Les dépendances Node Baileys doivent être installées pour la passerelle
  WhatsApp réelle.

## [1.6.0] — 2026-12-12

### Ajouté

- **Bibliothèque intégrée de 24 compétences** embarquées dans le binaire
  (`include_str!`), toutes rédigées en français avec frontmatter canonique
  (`name`, `description`, `keywords` FR/EN, `category`, `version`,
  `requires`) et une méthodologie dense de 61 à 71 lignes (objectif, quand,
  étapes, format de sortie, checklist). Catégories : développement (6),
  rédaction (4), analyse (5), productivité (5), apprentissage (3), système (1).
- **Seed au démarrage** : chaque intégrée absente est copiée ; aucun fichier
  existant (même modifié ou supprimé puis recréé) n'est jamais écrasé.
  Bouton « Restaurer les intégrées » pour recopier les manquantes.
- **Moteur de correspondance** : score normalisé calculé uniquement sur le
  nom, la description et les keywords (jamais le corps), insensible aux
  accents et à la casse, bilingue, seuil de déclenchement, top-1 avec
  désambiguïsation top-2 en cas de quasi-égalité. Le corps n'est injecté que
  pour les compétences retenues (budget et métadonnées par message).
- **Transparence** : pill « Compétence : X » sur le message utilisateur,
  score de pertinence et accordéon « Méthodologie injectée ».
- **Invocation explicite** : `/skill <nom ou id>` avec autocomplétion
  (noms multi-mots acceptés), bouton « Utiliser » sur chaque carte et dans
  le détail (squelette pré-rempli dans le composer).
- **Vue Compétences** : recherche instantanée, filtres par catégorie avec
  compteurs, cartes (badge Intégrée/Personnelle, version, ressources
  web/vision/outils/artifacts), modale de détail, création/édition complète
  (keywords, catégorie, requires), duplication, suppression, restauration.
- **Réglages → Intégrations** : auto-chargement des compétences (ON par
  défaut).

### Vérifié

- Installation fraîche simulée : **24 compétences** seedées, contenu dense ;
  suppression d'une intégrée puis « Restaurer » → retour à 24, toast « 1
  compétence restaurée ».
- « fais une revue de sécurité de ce fichier » + code : pill Revue de sécurité
  (100 %), méthodologie suivie (synthèse, tableau par sévérité, OWASP).
- Recherche profonde avec `web_search` réel (SearXNG local) et `fetch_url`,
  sources citées.
- Rapport HTML rendu dans Artifacts ; diagramme Mermaid valide rendu dans
  Artifacts.
- `/skill resume` → autocomplétion puis message « Applique la compétence
  Résumé structuré » avec métadonnées de compétence.
- Injection vérifiée : seules les compétences retenues sont stockées et
  injectées ; désactivation auto respectée.
- 125 tests Rust (+4 live ignorés), 43 tests UI ; fmt, clippy, tsc et vitest
  verts.

## [1.5.0] — 2026-12-12

### Ajouté

- **Widget de navigation entre messages** : pilule flottante en bas à droite
  de la zone de chat (au-dessus du composer, jamais par-dessus), avec boutons
  circulaires ↑ / ↓ et indicateur de position `n / total`. Les ancres sont les
  messages de l'utilisateur ; le widget apparaît dès 2 messages lorsqu'on
  remonte dans la conversation et disparaît en bas. ↑ est désactivé sur la
  première ancre, ↓ devient « aller au message le plus récent » sur la
  dernière. Clic/shortcut → défilement doux et surbrillance ~1,5 s de la cible.
- **Raccourcis Ctrl+↑ / Ctrl+↓** (hors champs de saisie), navigation via
  `scrollToIndex` du virtualiseur TanStack (fonctionne sur les conversations
  virtualisées de 500+ messages, sans `scrollIntoView`).

### Vérifié

- Conversation réelle de 500 messages (250 ancres) : navigation jusqu'à la
  première ancre, saut à la 250ᵉ, « plus récent » depuis la dernière, retour
  par Ctrl+↑ depuis le bas ; indicateur et surbrillance corrects.
- 34 tests UI (dont widget, visibilité, bornes, callbacks, position, reset),
  118 tests Rust, fmt, clippy, tsc et vitest verts.

## [1.4.1] — 2026-12-12

### Corrigé

- Détection de l'agent polkit fourni par le shell Omarchy (Quickshell) pour
  l'installation des mises à jour ; en cas d'échec de `pkexec`, la commande
  `pacman -U` est proposée à la copie.

### Vérifié

- Cycle de mise à jour in-app réel : app 1.4.0 → détection de 1.4.1 →
  téléchargement vérifié SHA256 → installation `pkexec pacman -U` → relance
  en 1.4.1.

## [1.4.0] — 2026-12-12

### Ajouté

- **Mémoire persistante utilisateur** (`user_memories`), distincte de la
  mémoire FTS5 des Dots : catégorie (préférence, fait, projet, correction),
  importance 1–5, épinglage, source auto/manuel, dates de création, mise à
  jour et dernière utilisation.
- **Extraction automatique** après chaque échange : appel léger au modèle
  actif en arrière-plan, JSON strict, dédoublonnage par contenu normalisé,
  fusion des entrées quasi identiques (Jaccard ≥ 0,8), refus au-delà de
  300 caractères, désactivable dans les réglages.
- **Injection dans le prompt système** pour tous les providers : épinglés
  d'abord, puis importance × récence, budget ~1 000 tokens, mise à jour de
  `last_used_at`.
- **Panneau Mémoire** (drawer latéral) : recherche, ajout manuel, édition en
  ligne, épinglage, suppression, vidage complet, compteur. Réglages → Mémoire :
  auto-mémorisation et injection (ON par défaut), accès séparé à la mémoire
  des Dots.
- **Flotte en mode direct** sur dossier non-git : détection
  `git rev-parse --is-inside-work-tree`, exécution avec `cwd` = dossier (aucun
  worktree), file d'attente séquentielle par dossier pour plusieurs agents,
  badge et indications « mode direct », rapport et sortie identiques. Le mode
  worktree des dépôts git reste strictement inchangé.
- **Mises à jour in-app** : `check_update` (API GitHub, User-Agent, cache 1 h,
  comparaison semver stricte), vérification automatique 1×/24 h désactivable,
  téléchargement du `.pkg.tar.zst` avec barre de progression et vérification
  SHA256 depuis `SHA256SUMS`, installation `pkexec pacman -U`, commande de
  secours copiable si aucun agent polkit, redémarrage proposé.

### Vérifié

- Extraction réelle avec `qwen3:8b` : deux souvenirs en base (préférence
  français, projet Aurora), puis nouvelle conversation après redémarrage :
  le modèle répond en s'appuyant sur la mémoire injectée (`last_used_at` mis à
  jour).
- Mission réelle OpenCode sur un dossier non-git en mode direct : fichier
  `preuve-direct.txt` créé, statut `done`, code 0.
- 118 tests Rust (+4 live ignorés), 26 tests UI ; fmt, clippy `-D warnings`,
  tsc et vitest verts.

## [1.3.0] — 2026-12-12

### Ajouté

- **Dossier de travail** : bouton dossier dans la barre supérieure (nom du
  dossier courant, chemin complet en infobulle), menu « Parcourir… » avec la
  boîte de dialogue native, les cinq derniers dossiers et « Retirer le
  dossier ». Choix persisté en SQLite et validé côté Rust (chemin existant,
  répertoire, chemin canonique, récents sans doublon, cinq maximum).
- Le trombone du composer ouvre le sélecteur de fichiers dans le dossier de
  travail ; « Nouvelle mission » de la flotte le pré-remplit comme dépôt avec
  un badge « non-git » non bloquant ; `glm-tools` l'ajoute comme racine
  autorisée sans affaiblir le confinement (refus de `..` et des liens
  symboliques sortants inchangé).

### Vérifié

- Boîte de dialogue GTK native ouverte et dossier choisi sous
  Hyprland/Wayland ; libellé, toast et persistance après redémarrage complet ;
  trombone ouvert dans le dossier ; flotte pré-remplie avec le badge
  « non-git ».
- 103 tests Rust (+4 live ignorés), 22 tests UI, fmt et clippy verts.

## [1.2.0] — M8 : puissance

### Ajouté

- **Tool-calling automatique** en pleine génération : registre commun (outils
  intégrés, outils MCP, compétences), boucle bornée à 8 itérations, approbations
  UI pour shell/web/écriture/MCP, événements `chat://tool` et `chat://approval`,
  accordéon « Outils utilisés » par message, tokens et coût cumulés.
- **Supervision de flotte** : proposition de merge sur branche d'intégration,
  application `--3way` des diffs, détection des conflits, tests automatisés
  (`fleet.testCommand`), application après confirmation explicite et rapport de
  mission.
- **Virtualisation** de la liste des messages (`@tanstack/react-virtual`) :
  500 messages sans monter tout le DOM, ouverture au dernier message.
- **MCP transport HTTP streamable** (JSON-RPC, sessions, SSE) avec délai
  d'attente réglable.
- **Notifications** système opt-in à la fin d'une réponse et d'une mission.
- **Exports** : artifacts en PNG, conversation en PDF via Chrome headless.
- **Composer** : commandes `/web`, `/image`, `/fleet`, `/skill`, mentions `@bot`
  et `@fichier` (résolution et pièce jointe).
- Nouveaux réglages : notifications, délai MCP, commande de test de flotte.

### Corrigé

- Restauration du modèle/provider d'une session : le dernier message réussi fait
  foi, et un modèle invalide pour le provider courant est remplacé au chargement.
- Les erreurs de provider ne laissent plus une sélection incohérente entre le
  modèle affiché et le provider utilisé.
- Avatar Dot : les yeux « wide » ne se chevauchent plus et les lunettes ont une
  vraie monture (verres distincts, pont et branches) au lieu d'un 8. Écart des
  yeux adapté au style et à l'accessoire.

### Vérifié

- Tool-call réel : `list_directory` (Ollama `qwen2.5:1.5b`) et
  `write_file` + `read_file` (DeepSeek `deepseek-flash`) avec approbation.
- Serveur MCP HTTP local connecté, outil `ping_http` appelé (`pong HTTP`).
- Notification `notify-send` reçue (Quickshell), PNG/PDF produits par Chrome.
- 500 messages : 13–16 lignes montées, ouverture au dernier message.
- GPU activé (accord utilisateur) : `qwen2.5:1.5b` 16,8 → 139,3 tok/s,
  `qwen2.5vl:3b` 8,7 → 85,5 tok/s, `qwen3:8b` 15,7 tok/s (79 % GPU).
- Tool-calling local `qwen3:8b` (`list_directory`, 2 itérations).
- 94 tests Rust (+4 tests live ignorés), 17 tests UI, clippy et fmt verts.
- Publication GitHub : dépôt public `actionazero/glm-desktop`, CI, 8 captures
  réelles et release v1.2.0 (paquet pacman + AppImage + SHA256SUMS).
- Paquet final installé nativement sur Omarchy : 24,4 MiB, démarrage 462–479 ms,
  RAM idle 343–352 Mo PSS, `glm doctor` et benchmark GPU OK.

### Limites

- `qwen3:8b` ne tient pas à 100 % dans 6 Go de VRAM (contexte 8192 → 73 % GPU).
- Anthropic/Google toujours non testés avec de vraies clés.
- Le défilement virtualisé est validé par test DOM et vérification visuelle, sans
  trace de profiling frame par frame.

## [1.1.0] — M7 : providers & réglages

### Ajouté

- Abstraction `Provider` avec 4 protocoles (Ollama, OpenAI-compatible,
  Anthropic, Google) et événements normalisés.
- Catalogue de providers (OpenAI, Anthropic, Google, Mistral, xAI, Groq,
  DeepSeek, OpenRouter, Together, LM Studio, vLLM, Ollama compat, Personnalisé).
- Clés API dans le Secret Service (`secret-tool`), affichage masqué, test de
  connexion, suppression ; aucune clé en clair sur disque.
- Sélecteur de modèles groupé par provider (badges Local/Cloud/Perso), recherche,
  épingles, contexte, vision/tools, prix.
- Coût réel par message (`cost_usd`) et budget quotidien bloquant.
- Réglages complets : 10 sections avec persistance SQLite et application live
  (langue, Entrée, apparence, providers, voix, mémoire/données, confidentialité,
  intégrations, flotte, raccourcis, à propos).
- Export JSON des données, purge des pièces jointes, nettoyage des worktrees,
  doctor/benchmark depuis l'UI.
- Raccourci Ctrl+, et Ctrl+Shift+P (sélecteur de modèles).

### Vérifié

- Streaming réel DeepSeek (`deepseek-flash`) et OpenRouter
  (`qwen/qwen4-35b-a3b`), coût affiché.
- Endpoint personnalisé (mock OpenAI local) en streaming.
- Régression Ollama local.
- 92 tests Rust (+3 live ignorés), 16 tests UI.

### Limites

- Anthropic/Google non testés avec de vraies clés.
- Personnalisation des raccourcis, import JSON, audit des outils et vérification
  de mise à jour restent partiels (documentés dans Réglages).

## [1.0.0] — M6 : durcissement

### Ajouté

- CLI `glm` : `glm doctor` (système, GPU/CUDA, RAM, zram, Ollama, modèles,
  agents, outils, données) et `glm doctor benchmark` (premier token, tok/s,
  chargement, RAM/VRAM, JSON optionnel).
- PKGBUILD complet (application + CLI + desktop + icônes + licence + docs),
  AppImage via la configuration Tauri.
- Mesure de démarrage (`GLM_STARTUP_MS`) et chargement paresseux des vues
  (Botothèque, MCP, Compétences, Flotte) pour réduire le temps de démarrage.
- `hardware_info` chargé à l'ouverture du sélecteur de modèle, plus au démarrage.
- Documentation d'installation et de performance.

### Vérifié

- `makepkg` puis installation pacman, lancement de l'application installée.
- `glm doctor` vert, benchmark réel sur la GTX 1660 Ti.
- Budgets de performance mesurés (voir `docs/PERFORMANCE.md`).

## [0.6.0] — M5 : multimodal

### Ajouté

- Vision locale : images jointes envoyées à Ollama (`images` base64) ;
  bascule automatique vers un modèle vision à l'ajout d'une image.
- Capture collée : `wl-paste` → fichier local → pièce jointe (bouton ou Ctrl+V),
  OCR `tesseract` en secours.
- Artifacts : extraction des blocs html/svg/mermaid/chart, panneau latéral
  sandboxé (`iframe srcdoc`, scripts autorisés, réseau coupé), rendu Chart.js
  paresseux, copie et export HTML/Markdown.
- Panneau artifact ouvert automatiquement à la fin d'une réponse contenant un
  artifact.
- Voix : détection whisper/piper/pw-record, dictée 8 s et lecture à voix haute
  via adaptateurs locaux (aucun modèle embarqué).
- Voix : boutons micro et « lire » dans l'interface.
- CSP adaptée aux artifacts (scripts inline dans l'iframe sandboxée uniquement).
- Tests : 82 tests Rust (+2 live ignorés), 16 tests UI.

### Vérifié

- Capture d'écran collée → description visuelle correcte par `qwen2.5vl:3b`.
- Rapport HTML généré par GLM → rendu dans le panneau Artifacts.

## [0.5.0] — M4 : flotte d'agents

### Ajouté

- Adaptateurs OpenCode, Claude Code, Codex CLI, Gemini CLI : détection,
  version, commande headless.
- Worktrees git isolés par agent (`glm/<id>`) sous le répertoire de données ;
  calcul du diff stagé et des statistiques.
- Vue Flotte : carte par exécution, kanban en cours / terminées / échecs,
  statut temps réel, branche, fichiers modifiés, `+n/−n`, sortie et diff
  complets, arrêt et suppression (avec nettoyage du worktree).
- Événements `fleet://update`, persistance SQLite (`agent_runs`, migration v4).
- Raccourcis Ctrl+Shift+F et Ctrl+Shift+N.
- Tests : worktrees isolés en parallèle, parsing des événements OpenCode,
  création/fin d'exécutions.

### Notes

- Vérifié de bout en bout avec **OpenCode 2.5.1** (quatre exécutions, deux en
  parallèle, quatre worktrees, diffs visibles). Les flags des autres CLIs sont
  documentés mais non testés sur cette machine (non installés).
- Le tool-calling automatique de GLM pendant la génération reste à brancher ;
  la flotte exécute la mission fournie par l'utilisateur, chaque agent étant
  autonome.

## [0.4.0] — M3 : écosystème

### Ajouté

- Client MCP stdio (JSON-RPC 2.0) : connexion, `tools/list`, `tools/call`,
  fermeture propre, délai de 30 s, corrélation des réponses.
- Serveur MCP intégré (`glm-desktop --mcp`) exposant date, sessions, bots et
  recherche mémoire ; deux serveurs seedés (GLM intégré + Filesystem npx).
- Vue MCP : connexion/déconnexion, « Tout connecter », inventaire des outils,
  appel avec **confirmation explicite** et affichage du résultat.
- Compétences locales (`SKILL.md`) : deux exemples seedés, chargement à la
  demande par correspondance, création et suppression dans l'interface.
- Recherche web (SearXNG local, Tavily/Brave en opt-in), lecture de page
  (extraction lisible) et insertion des résultats dans le composer.
- Pièces jointes : extraction texte/code/PDF/DOCX/XLSX/PPTX, découpage,
  index FTS5 et extraits cités dans le prompt.
- Migration SQLite v3 (serveurs MCP, pièces jointes, index FTS5 dédié).
- Raccourcis Ctrl+Shift+M / K / W.
- Tests : 72 tests Rust (+1 live ignoré), 16 tests UI.

### Notes

- Le tool-calling automatique (le modèle décide d'appeler un outil MCP) sera
  branché avec la flotte d'agents (M4) ; en M3, l'appel est explicite depuis la
  vue MCP, avec confirmation.
- Transport MCP HTTP non implémenté (stdio uniquement) ; voir D023.
- Les images jointes sont acceptées mais non analysées (vision en M5).

## [0.3.0] — M2 : Dots & bots

### Ajouté

- Table `bots` + trois présets (GLM, Coder, Researcher) avec personas propres ;
  CRUD des bots personnalisés, avatar procédural régénérable depuis un seed.
- Sessions liées à un bot (`bot_id`) : persona utilisée comme system prompt,
  avatar et nom du bot dans les messages, la barre latérale et le streaming.
- Botothèque : grille de cartes, création/édition (nom, modèle, persona, avatar),
  suppression confirmée (les conversations sont réattribuées à GLM).
- Mémoire FTS5 (`memories` + index plein texte, recherche insensible aux accents),
  périmètre global ou par bot, ajout/consultation/suppression confirmée.
- RAG local : les faits pertinents sont injectés dans le system prompt.
- Index FTS5 de l'historique des messages avec backfill à la migration.
- Budget VRAM dans le sélecteur de modèle (`nvidia-smi`, RAM en repli),
  avertissement au-delà de la mémoire libre, modèles recommandés.
- `glm-tools` : confinement de chemins, lecture/écriture/liste, shell `bwrap`
  (réseau coupé, approbation), capture `grim` — primitives prêtes pour le
  registre d'outils du M3.
- Raccourcis Ctrl+B, Ctrl+M, Ctrl+Shift+N.
- Tests : 55 tests Rust (+1 live ignoré), 16 tests UI.

### Notes

- Le tool-calling du modèle (le LLM décide d'appeler un outil) n'est pas encore
  branché : il partage le registre d'outils avec MCP au jalon M3 (décision D020).
- La migration v2 transforme `sessions.dot_id` en `bot_id` et indexe l'historique
  existant.

## [0.2.0] — M1 : chat local

### Ajouté

- Streaming Ollama token par token (`/api/chat` en NDJSON), annulation propre,
  persistance du texte partiel toutes les 900 ms et à l'arrêt.
- Rendu markdown complet : GFM (tableaux, listes, citations), KaTeX, blocs de
  code **shiki** chargés à la demande, copier + retour à la ligne, Mermaid.
- Sessions et messages en SQLite (WAL, clés étrangères, migrations versionnées)
  dans `~/.local/share/glm-desktop/glm.db` — la conversation survit au redémarrage.
- Barre latérale réelle : sessions groupées (aujourd'hui / hier / plus tôt),
  filtre, suppression avec confirmation.
- Actions message : copier, régénérer, éditer et renvoyer, brancher.
- Raisonnement affiché dans un accordéon pendant la génération.
- Sélecteur de modèles locaux (`/api/tags`), modèle mémorisé, rafraîchissement.
- Export Markdown et HTML via la boîte de dialogue système.
- Raccourci Ctrl+L (focus composer).
- Tests : 12 tests `glm-core`, 10 `glm-llm` (dont un test live Ollama ignoré par
  défaut), 8 `glm-memory`, 2 `glm-desktop` ; 16 tests UI.

### Notes

- La liste des messages n'est pas encore virtualisée (M2) : le rendu reste fluide
  grâce au buffer de tokens à une frame et aux composants mémoïsés.
- Fichiers joints, voix, MCP et flotte d'agents : jalons M3–M5.

## [0.1.0] — M0 : socle

### Ajouté

- Monorepo pnpm + workspace Cargo (8 crates, application Tauri 2).
- Shell UI React 19 : barre latérale repliable (272/64 px), topbar verre 48 px,
  colonne de chat 760 px, composer auto-size 56→240 px, panneau droit 420 px.
- Design system « Graphite Aurora » : tokens CSS complets, thèmes dark / light /
  OLED, typographie Inter + JetBrains Mono embarquées.
- Avatars **Dots** procéduraux (SVG + CSS) : génération déterministe depuis un
  seed, états `idle` / `thinking` / `speaking` / `happy` / `error`.
- i18n fr (défaut) / en, bascule instantanée.
- Commande Tauri `app_info` + panneau « Doctor » (version, Tauri, données,
  plateforme, mode).
- Sélection Wayland native sans écraser `GDK_BACKEND`.
- Tests : vitest (16 tests UI), tests unitaires Rust (`glm-core`).
- CI GitHub Actions : typecheck, tests, build UI, fmt, clippy, tests Rust.
- Documentation : README, ARCHITECTURE, DESIGN, ADAPTERS, OMARCHY, DECISIONS.
- PKGBUILD (base) + fichier `.desktop`.

### Notes

- Le composer n'envoie rien : le streaming local arrive au jalon M1.
- Voir `docs/DECISIONS.md` pour les choix non imposés.
