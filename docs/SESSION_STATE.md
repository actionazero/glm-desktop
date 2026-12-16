# État de session — 2026-12-17

Base : `v2.11.3` (`02d8c12`). Session consacrée à la **Phase 1 — Sécurité**
du prompt de complétion GLM Desktop.

## Terminé

- **T1.1 — Sandboxer `run_command`** (`a614e0d`)
  - `run_command` sandboxé par défaut via `bwrap` (réseau coupé, tmpfs `/tmp`,
    racine unique = dossier de travail effectif), timeout conservé ;
    `run_shell` utilise le même sandbox de dossier de travail.
  - Paramètre `unsandboxed: bool` : refusé sans approbation persistante
    explicite active (`approvals::explicit_persistent` — une portée session ou
    le mode confiance ne suffisent pas), journalisé avec
    `security = privileged` (classe `Privileged`).
  - Défense en profondeur dans `run_command` et dans les boucles chat,
    sous-agents et automatisations (`tools::privileged_allowed`).
  - Tests Rust : confinement `~/.ssh` hors dossier de travail malgré le HOME
    hôte, refus sans approbation persistante, exécution autorisée avec
    approbation persistante + liste noire levée, journal `privileged` vérifié.

- **T1.2 — Classification structurée des commandes** (`1dd668f`)
  - `crates/glm-tools/src/security.rs` : second niveau d'analyse lexicale
    (lexer shell minimal sans nouvelle dépendance) détectant interpréteurs avec
    script non lu (sh/bash/zsh/python/node/perl/ruby/php/lua…, flags `-c`/`-e`,
    fichiers, pipe, redirections/heredoc, `env`/`nohup`/`time`), encodage ou
    décodage base64/base32/basenc, sous-shells imbriqués (`$(...)`, backticks,
    substitutions de processus), `eval`/`source`.
  - Escalade à `Write` minimum avec `SecurityVerdict.escalated` et raison
    détaillée ; ces cas passent désormais par la modale d'approbation au lieu
    d'un rejet silencieux ou d'une exécution directe ; les classes
    `Destructive`/`Privileged`/`Blocked` restent prioritaires.
  - `ApprovalDialog.tsx` : affiche la classe réelle et la raison pour toutes
    les classes (fr/en : `tools.securityAlertTitle`,
    `tools.securityAlertReason`, `tools.securityAlertHint`) ; test Vitest
    dédié.
  - Test Rust : table de 21 commandes adverses (interpréteurs, base64,
    heredoc/pipe, sous-shells, `eval`, `env`, faux positifs chaînes simples et
    `python --version`).

## Vérifications

- `pnpm check` vert au commit `1dd668f` :
  - Vitest : **252 tests / 57 fichiers** ;
  - Rust : **482 passés / 23 ignorés**, `cargo fmt --check`, clippy
    `-D warnings` ;
  - E2E Playwright : **27 tests / 10 fichiers** ;
  - axe-core : 0 violation sur les 4 vues auditées.
- `glm doctor` exécuté sur la machine : système Wayland, Ollama et Piper
  disponibles, sandbox/presse-papiers/captures/OCR/notifications/TTS ✓,
  base 2,6 Mo ✓ (aucun secret affiché).
- Passages manuels restants de la vérification finale (chat shell avec
  approbation visible, flotte 2 tâches avec dépendance, recherche RAG,
  export/import `.glmbackup`) : non rejoués dans cette session ; le test
  Vitest `ApprovalDialog` couvre l'affichage classe + raison et les tests Rust
  couvrent le sandbox et les approbations persistantes.

## Non commencé

Toutes les tâches suivantes du prompt restent à faire, dans l'ordre prévu :

- Phase 2 : T2.1 orchestrateur de flotte (planner LLM + DAG), T2.2 embeddings
  réels RAG, T2.3 persistance/reprise des sous-agents, T2.4 résilience
  d'exécution, T2.5 client MCP modernisé, T2.6 budget de contexte en tokens +
  résumé d'historique.
- Phase 3 : T3.1 Computer Use, T3.2 recherche hybride câblée UI, T3.3
  commandes Rust mortes.
- Phase 4 : T4.1 lint réel, T4.2 accessibilité complète, T4.3 performance
  frontend, T4.4 `glm-avatars`, T4.5 remise à jour des docs + CHANGELOG.
