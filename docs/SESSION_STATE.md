# État de session — 2026-12-17 — Release 2.12.0

## Correctif 2.12.2 — champs de formulaire de la modale de mission

- Commit fix `3c3ccb0` : `.field`, `.field-hint`, `input`/`select`/`textarea`
  déplacés de `bots.css` (lazy) vers `app.css` (boot) ; test de régression
  `LayoutSpacing.test.ts`.
- Release 2.12.2 publiée : paquet `glm-desktop-2.12.2-1-x86_64.pkg.tar.zst`
  (19 237 029 o, SHA256 `996b44f609cf9bbe5c09f70b69a0ed89cc9da31bcc5cdc472d54dc8db1239112`),
  AppImage `GLM-Desktop_2.12.2_amd64.AppImage` (118 290 936 o, SHA256
  `65d1f2a1becad36e64fe8afb127d802131b580d0ff23f44e104608def863f178`),
  signatures `.asc`/`.minisig`, tag `v2.12.2`.
- `pnpm check` vert : 263 Vitest / 58 fichiers, Rust 515 / 23 ignorés,
  36 E2E, axe 0.


## Correctif 2.12.1 — bouton Conversation

- Commit fix `8eb0c97` : `.voice-badge` et `@keyframes voice-pulse` déplacés
  de `conversation.css` (lazy) vers `app.css` (boot) ; test de régression
  dans `LayoutSpacing.test.ts`.
- Release 2.12.1 publiée : paquet `glm-desktop-2.12.1-1-x86_64.pkg.tar.zst`
  (19 239 062 o, SHA256 `70cd6fbad39ad7def80d9d51e705706808cb284b030d38c328769ba1cc00cb35`),
  AppImage `GLM-Desktop_2.12.1_amd64.AppImage` (118 299 128 o, SHA256
  `1cb3eea17aa2e781dad190ada09de2bd83b2cd7e1d8174a236be27a26976cc5c`),
  signatures `.asc`/`.minisig`, tag `v2.12.1`.
- `pnpm check` vert : 262 Vitest / 58 fichiers, Rust 515 / 23 ignorés,
  36 E2E, axe 0.


Session de rattrapage release 2.12.0 : bump de version, empaquetage des
dépendances Computer Use, validations manuelles lourdes sur matériel réel,
test automatisé de compatibilité des sauvegardes et publication.

## Terminé

### T5.1 — Bump 2.12.0 (`55a8d6f`)

- `Cargo.toml` (`[workspace.package] version = "2.12.0"`), `Cargo.lock`
  (crates internes 2.12.0), `PKGBUILD` (`pkgver=2.12.0`), `package.json`,
  `apps/desktop/package.json`, `apps/desktop/src-tauri/tauri.conf.json`,
  README (paquet/AppImage/`glm --version` 2.12.0), `packaging/README.md`,
  `docs/RELEASE.md`.
- Build workspace OK ; `target/release/glm --version` →
  `glm 2.12.0` ; `target/release/glm doctor` → `GLM Desktop 2.12.0`,
  diagnostic OK, `Embeddings ✓ ollama · nomic-embed-text`.
- Schéma SQLite documenté dans README : **v29**.
- `grep -rn "2\.11\.3"` hors CHANGELOG/screenshots : aucune occurrence dans
  les fichiers de version (seuls les journaux historiques CHANGELOG en
  parlent).

### T5.2 — Empaquetage Computer Use (`eda0607`)

- `PKGBUILD` `optdepends` :
  - `wtype: Computer Use — saisie clavier Wayland` (dépôt officiel `extra`,
    vérifié `pacman -Si wtype` → 0.4-2) ;
  - `wlrctl: Computer Use — pointeur Wayland (AUR)` (`pacman -Si wlrctl` :
    absent des dépôts officiels ; paquet AUR vérifié via `yay -Si wlrctl`
    → 0.2.2-2, construit et installé avec `makepkg` + `pkexec pacman -U`).
- Prérequis ajoutés dans README (installation + développement),
  `docs/OMARCHY.md` (Wayland natif uniquement, X11/XWayland non pris en
  charge) et `docs/COMPUTER_USE.md` (commandes `pacman`/`yay`, note AUR).
- `makepkg -f --nodeps` OK → `glm-desktop-2.12.0-1-x86_64.pkg.tar.zst`
  (19 Mo) ; installation initiale via `pkexec pacman -U` OK.

### T5.3 — Validations manuelles réelles

Toutes exécutées sur matériel réel (Hyprland/Wayland `wayland-1`, GTX 1660 Ti,
Ollama 0.40.19, `opencode` 2.5.1, `wtype` 0.4, `wlrctl` 0.2.2, `grim`) avec
données isolées dans `/tmp/opencode/glm-manual/`. Sorties tronquées :

#### 1. Sandbox `run_command` (T1.1) — chat réel `lfm2.5-vl-3b:ud-q8_k_xl`

- Commande `curl https://example.com` :
  ```text
  tool_calls: run_command {"command":"curl https://example.com"} | done | safe
  $ curl https://example.com
  Dossier : /home/azero
  stderr: curl: (7) Failed to connect to example.com:443 after 12 ms:
  Could not connect to server
  [code de sortie : 7]
  ```
- Commande `cat ~/.ssh/known_hosts` :
  ```text
  tool_calls: run_command {"command":"cat ~/.ssh/known_hosts"} | blocked | blocked
  Commande bloquée par la politique de sécurité (accès à un fichier sensible
  interdit : ~/.ssh/known_hosts).
  ```
- `unsandboxed: true` **sans** approbation persistante :
  ```text
  tool_calls: run_command {"command":"echo unsandboxed-manual","unsandboxed":true}
  | blocked | privileged
  Commande bloquée par la politique de sécurité (exécution non sandboxée :
  approbation persistante explicite requise).
  ```
- `unsandboxed: true` **avec** approbation persistante active
  (`tool_approvals` persistent + liste noire `run_command` levée) :
  ```text
  tool_calls: run_command {"command":"echo unsandboxed-manual","unsandboxed":true}
  | done | privileged
  stdout: unsandboxed-manual
  [code de sortie : 0]
  ```

#### 2. Flotte DAG réelle (T2.1) — 2 tâches `opencode` réelles, Ollama local

- Dépôt git jetable `fleet-repo4` (commit initial), agent `opencode` v2.5.1
  routé vers Ollama `lfm2.5-vl-3b:ud-q8_k_xl` (`OLLAMA_CONTEXT_LENGTH=16384`),
  planificateur local scripté retournant le plan DAG :
  `t1` (`depends_on: []`) crée `rapport.txt` avec `Ligne A: alpha` ; `t2`
  (`depends_on: ["t1"]`) recrée le fichier depuis le diff injecté de `t1` et
  ajoute `Ligne B: beta inspiree de A`.
- Ordre observé en base (`fleet_tasks`) : `t1 running / t2 pending ["t1"]`,
  puis `t1 done` (`diff` 173 o, 1 fichier), puis `t2 running` et `t2 done`
  (`diff` 204 o, 2 insertions). Graphe FleetView : cartes `t1`/`t2` avec
  `Dépend de : t1` (captures `fleet-graph-dag2.png`).
- Injection du contexte dans `agent_runs.task` de `t2` :
  ```text
  ## Contexte des dépendances (lecture seule)
  ### Tâche t1
  Résumé : ... Le fichier rapport.txt a été créé avec la ligne "Ligne A: alpha".
  Diff :
  +Ligne A: alpha
  ```
- Fichier dans le worktree de `t2` : `Ligne A: alpha` + `Ligne B: beta inspiree de A`.
- Relance isolée de `t2` (bouton « Relancer cette tâche ») :
  nouvel `agent_run` `e5983713…` uniquement (`t1` conservé `a53d5d07…`),
  `t2` repasse `running` puis `done` avec le même diff (2 lignes), contexte
  de dépendance relu en lecture seule.
- Merge `--3way` (UI Intégrer) : l'exécution finale `t2` (`e5983713…`,
  incluant les deux lignes) est intégrée ; test `grep -q "Ligne A" rapport.txt
  && grep -q "Ligne B" rapport.txt` **vert (150 ms)** ; branche
  `glm/integration-1797475130919-459699-1`, commit `901d96e` intitulé
  `glm: intégration de 1 exécution(s)`, contenant les deux lignes.
- Décision observée : les worktrees étant isolés depuis `HEAD`, le prompt de
  `t2` doit recréer le fichier à partir du diff de `t1` (le contexte est
  injecté dans le prompt) ; sélectionner simultanément `t1` et `t2` produit un
  conflit add/add attendu, résolu en n'intégrant que la tâche finale.

#### 3. RAG réel (T2.2) — PDF réel + `nomic-embed-text`

- `ollama pull nomic-embed-text` → 274 Mo, `nomic-embed-text:latest` 768 dim.
- PDF réel créé par Chrome print-to-pdf (`capybara.pdf`, 26 Ko, 1 page ;
  `capybara-long.pdf`, 20 pages, 71 Ko), ingérés via Documents :
  ```text
  capybara.pdf      ready  1 chunk  nomic-embed-text
  capybara-long.pdf ready 20 chunks nomic-embed-text
  ```
- Recherche par paraphrase sans mot du document :
  `« mammifère amphibie tropical »` → hit `capybara.pdf page 1`, origine
  **vecteur**, score RRF 0.016 ; cosinus réel calculé sur le vecteur stocké
  (768 dim) : **0.6399** (Ollama `nomic-embed-text`).
- Changement de modèle dans Réglages → Documents & RAG (réindexation
  automatique en arrière-plan, debounce + verrou documents) puis retour à
  `nomic-embed-text` :
  ```text
  documents.embedModel = nomic-embed-text
  documents: capybara.pdf ready 1 chunk nomic-embed-text
             capybara-long.pdf ready 20 chunks nomic-embed-text
  embedding_cache: provider=ollama model=nomic-embed-text dim=768
  ```
  Pendant l'essai de modèle alternatif, repli local `local-hash-256` observé
  (`documents.embed_model`), puis retour à `nomic-embed-text` après
  changement UI. Bouton « Tout réindexer » → toast
  `Indexation terminée.` + `20 extrait(s) réutilisé(s) depuis le cache
  d'embeddings` ; statut transitoire `indexing` observé en base. Re-recherche
  après réindexation → `capybara.pdf` origine `vecteur`, score 0.016.

#### 4. Computer Use réel (T3.1) — Wayland natif

- `wayland-1`, `grim`, `wtype`, `wlrctl` (AUR) installés ;
  `computer.enabled=true`, `computer.scope=ask`.
- Chat réel `lfm2.5-vl-3b` → outil `screenshot` : modale « Approbation d'outil »
  visible (`Outil sensible : la confirmation reste obligatoire à chaque
  appel.`, « Toujours autoriser » désactivé car liste noire `computer`),
  clic « Autoriser » → `Capture enregistrée : .../screenshots/computer-
  1797476104730.png`, chip outil `screenshot DONE 148 ms`.
- **Bug réel corrigé** : `tauri.conf.json` n'autorisait que
  `images/**` pour `assetProtocol`, l'image inline s'affichait cassée
  (icône image brisée). Ajout de
  `$APPDATA/glm-desktop/screenshots/**` et
  `$HOME/.local/share/glm-desktop/screenshots/**` (`76bb450`), rebuild,
  vérification UI : la capture réelle s'affiche inline dans le bloc
  `Arguments & résultat` (miniature visible).
- `click` (arguments `{}`) → modale d'approbation visible → « Autoriser » →
  `Clic left envoyé.` (`DONE`) ; `type_text` (`{"text":"computer-use-ok"}`) →
  modale visible → « Autoriser » → `Texte saisi (15 caractère(s)).` (`DONE`).
- X11/XWayland : test réel `execute(Click)` sans `WAYLAND_DISPLAY` →
  ```text
  Computer Use nécessite une session Wayland (X11 non pris en charge).
  ```
  (test `execute_rejects_x11_with_clear_error_before_spawning`, inclus dans
  `76bb450`).

#### 5. Backup ancien bundle → 2.12.0

- Export depuis l'ancien binaire installé (release précédente) sur base
  temporaire isolée (v24 seedée : 12 bots ; import CLI 2 sessions / 4 messages ;
  document `legacy.pdf`) via Réglages → Données → Exporter le bundle :
  ```text
  manifest: appVersion=release précédente, schemaVersion=24 includesSecrets=false
  counts: sessions=2 messages=4 bots=12 documents=1
  archive: 26 303 octets (legacy-v24.glmbackup)
  ```
- Restauration sur 2.12.0 via Réglages → Données :
  - Aperçu : `Schéma v24 (actuel v29) · 26 ko`, avertissement
    `Schéma v24 plus ancien : la restauration le migrera vers v29`,
    `23 conflit(s) d'identifiants`, compteurs Sessions 2 / Messages 4 /
    Bots 12 / Documents 1 ;
  - Stratégie `Écraser` + confirmation → résultat UI :
    `Restauré (Écraser) : 2 session(s), 4 message(s) · compteurs vérifiés`
    puis `Base migrée de v24 vers v29 après restauration.` et sauvegarde
    préalable automatique `glm-pre-restore-1797476622152.db`.
  - Vérification SQLite : `user_version=29`, `sessions=2`, `messages=4`,
    `bots=12`, `documents=1` (`legacy.pdf ready local-hash-256`), intégrité OK.

### T5.4 — Test automatisé compatibilité backup v24 (`4d35452`)

- Fixture minimal committée sans secret :
  `apps/desktop/src-tauri/tests/fixtures/legacy-v24.glmbackup` (26 303 o,
  `includesSecrets=false`, schéma v24, 2 sessions / 4 messages / 12 bots /
  1 document).
- Test Rust `restores_legacy_v24_backup_and_migrates_to_current_schema` :
  inspection → `schema_version=24`, `older_schema=true`,
  `current_schema_version=29`, compteurs ; restauration `Overwrite` →
  `counts_match=Some(true)`, `schema_version=29`, sessions 2 / messages 4 /
  bots 12 / documents 1, sauvegarde pré-restauration présente, tables
  `fleet_tasks` et `subagent_runs` migrées (v25–v29) vides.
- Exécution ciblée : `1 passed; 0 failed; 0 ignored` (1,21 s).

## Vérifications

- `pnpm check` final vert (lint ESLint strict + Prettier 0 erreur, 261 tests
  Vitest / 58 fichiers, fmt, clippy `-D warnings`, Rust 515 passés / 23
  ignorés après ajout des tests X11 et backup v24, E2E 36 tests / 10 fichiers,
  axe-core 0 violation).
- `glm --version` = `glm 2.12.0` ; `glm doctor` = diagnostic OK avec
  `Embeddings ✓ ollama · nomic-embed-text`.
- Les 5 scénarios T5.3 sont documentés ci-dessus avec sorties réelles.

### T5.5 — Publication

- Intégrité git : `git fsck --full` sans erreur, 165 commits, historique
  conventionnel, aucun commit vide ; arbre propre.
- Assets construits et signés dans un répertoire temporaire :
  - `glm-desktop-2.12.0-1-x86_64.pkg.tar.zst` — 19 238 429 octets, SHA256
    `d73c7bf478577ebca429691b4d2c1f74ebbece0dff178735449b08c4a7258d2e` ;
  - `GLM-Desktop_2.12.0_amd64.AppImage` — 118 295 032 octets, SHA256
    `9f445fff2cae7e11c4747b734c9c081999b08fbcc4585562e17d98ef3faa637c` ;
    lancée sur base isolée : `GLM_STARTUP_MS=1219` ;
  - `SHA256SUMS`, signatures OpenPGP `.asc` (clé
    `46FCE34AF0175C79A90B3D75821961D28AC97C4C`) et signature Minisign
    `.minisig` du paquet Arch vérifiées.
- Push `main`, tag signé GPG `v2.12.0` et release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.12.0` avec les
  7 assets (notes générées depuis `[2.12.0]` du CHANGELOG, sans
  `SESSION_STATE.md`).
