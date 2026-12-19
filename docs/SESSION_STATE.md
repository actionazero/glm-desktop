# État de session — 2026-12-19 — Release 2.16.8 (ArtCraft auto-connecté + agentique renforcée)

## Correctif 2.16.8 — suite ArtCraft utilisable immédiatement, sans configuration

- Demande : GLM n'arrivait pas à « connecter ArtCraft » simplement pour
  utiliser les outils de la suite, et la session a duré plus de 9 min en
  exploration/config/scripts ; l'utilisateur veut plus d'intelligence,
  d'outils et de connaissances sans boutons ni configuration manuelle.
- Diagnostic dans la base réelle et la session du 16:22–16:31 :
  - aucun serveur MCP `artcraft` n'était configuré ; GLM a passé ~200 appels
    d'outils (run_command/web_search/scripts) à chercher le gateway, le
    registre `apps.json` et le flag `flags.toml` ;
  - le sandbox shell a `HOME` = dossier de travail, d'où des fichiers créés
    dans `/home/azero/Work/.config/ArtCraft` au lieu du vrai `$HOME` et
    l'impossibilité d'écrire `glm.db` par shell ;
  - l'auto-match de compétences a attaché « Écriture créative » et
    « Rédaction professionnelle » (keyword générique `ton`) à la demande
    ArtCraft, injectant ~8 000 caractères inutiles.
- Implémentation :
  - `artcraft_bridge.rs` : détection de `craft-ai-mcp` + 19 CLI `*-cli`,
    génération idempotente de `<data>/artcraft/mcp/apps.json` avec les args
    MCP par app (headless/automation roots/allow-path), création de
    `ArtCraftAgents/{read,write}` dans le dossier de travail, upsert du
    serveur MCP `artcraft` (`--stdio`, env `CRAFT_MCP_DIR`) ; appelé au
    démarrage avant la boucle de connexion MCP ;
  - `tools.rs` : 4 outils `mcp__artcraft__*` statiques exposés dès que le
    serveur est actif (connexion à la demande, pas de course au démarrage),
    skip des doublons dynamiques, approbation désactivée pour les outils MCP
    `readOnlyHint` ; descriptions `run_command`/`run_shell` précisent le
    `HOME` sandbox ;
  - `skills.rs` + `builtin-skills/artcraft-suite/SKILL.md` : nouvelle
    compétence intégrée (19 apps, méthode 4 appels, racines, pièges), 39
    compétences intégrées ; stopwords FR/EN élargis et keywords génériques
    ignorés ;
  - `commands.rs` : section « Efficacité agentique » dans le prompt système
    (priorité outils intégrés/MCP, appels groupés, pas de reverse engineering
    ni de reconfiguration) et section « Suite ArtCraft déjà connectée » avec
    les noms exacts des 4 outils et la consigne de ne rien configurer ;
  - `glm-mcp` : conservation des annotations MCP (`annotations`) pour
    distinguer les outils en lecture seule.
- Vérifié :
  - **656 tests Rust / 24 ignorés** (6 nouveaux tests), **320 Vitest /
    72 fichiers**, **38 E2E / 11 fichiers**, axe 0, fmt/clippy OK, audits OK ;
  - gateway réel : 19/19 apps répondent avec les args générés ;
  - binaire candidat paquet 2.16.8 (base isolée, sans entrée `artcraft`) :
    provisioning auto (serveur MCP, registre 19 apps, dossiers, skill) ;
    prompt « Connecte ArtCraft… » → réponse en ~7 s avec 1 appel
    `mcp__artcraft__craft_list_apps` et les 19 apps listées ;
  - scénario complet (binaire debug + frontend prod, base isolée) : logo
    VectorCraft (cercle bleu + texte GLM) exporté en SVG via 17 appels
    `mcp__artcraft__*` + lecture, **~31 s** (vs > 9 min en échec), skill
    `artcraft-suite` chargée à 100 % seule, fichier SVG 2 097 octets vérifié.
## Publication et installation

- Assets : `glm-desktop-2.16.8-1-x86_64.pkg.tar.zst` (20 757 737 octets,
  SHA256 `51ef56acdf3a8161bdb78938c6498f69fddbfc1cea924e18a88bf8b68b82f774`) ;
  `GLM-Desktop_2.16.8_amd64.AppImage` (119 138 808 octets, SHA256
  `97b463a48c8053ec0afe15888be3a4dd00c49986ad949e646c6a9791b649a517`) ;
  `SHA256SUMS` + signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=2078`, serveur `artcraft` provisionné).
- Publication : tag signé GPG `v2.16.8` sur `a63cd8e`, branche `main` poussée,
  release GitHub `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.8`
  (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.16.8-1`, `glm --version` = `glm 2.16.8`, `glm doctor` OK,
  `pacman -Qkk` = 22 fichiers / 0 fichier modifié ; démarrage installé sur
  base isolée `GLM_STARTUP_MS=591`.
- Vérification sur l'application **installée** (base isolée copiée de la base
  réelle, entrée `artcraft` supprimée avant lancement) : provisioning
  automatique au démarrage (serveur MCP, registre 19 apps, skill, dossiers) ;
  prompt « Connecte ArtCraft et liste les applications de la suite
  disponibles » → réponse en **9 s**, **1 appel** `craft_list_apps`, 19 apps
  listées, aucune configuration manuelle.
- Audits : `cargo audit` 0 vulnérabilité (2 avertissements `unmaintained`
  autorisés : chrono, ttf-parser), `cargo deny check` OK, `pnpm audit --prod
  --audit-level=high` sans vulnérabilité connue.

## Nettoyage

- Toolchain temporaire `/tmp/opencode/glm-tools` (pnpm, cargo-audit,
  cargo-deny), répertoires de test `/tmp/opencode/{art-test,rc-test,app-test,appimage-test}`,
  répertoire de release `/tmp/opencode/glm-release-2.16.8`, captures et
  diagnostics temporaires supprimés ; `target/`, `node_modules/`,
  `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`, `pkg/`,
  `src/`, paquets locaux et caches temporaires supprimés ; artefacts de la
  tentative manuelle ArtCraft de GLM dans le dossier de travail supprimés
  (`ArtCraftAgents` de sondage, `.config/ArtCraft`, `.config/craft`,
  `mcpin.jsonl`) ; dossier utilisateur non suivi `.video-v2/` laissé intact ;
  arbre git propre sur `main`.

# État de session — 2026-12-19 — Release 2.16.7 (rail des sous-agents limité au chat actif)

## Correctif 2.16.7 — remise à zéro du rail à chaque nouveau chat

- Demande : même après 2.16.6, le bouton « Terminés (N) » restait affiché
  lorsqu'on commençait un nouveau chat ; l'utilisateur veut une remise à zéro
  complète du rail pour chaque nouveau chat, pour éviter l'accumulation sans
  fin.
- Diagnostic : `SubagentPanel` filtrait les statuts actifs/terminés mais
  travaillait toujours sur `useSubagentsStore.views` global (toutes les
  sessions persistées), sans tenir compte de la session de chat active ni
  réinitialiser son état local au changement de session.
- Correctif (`SubagentPanel.tsx`) :
  - filtrage préalable sur `parentSession === activeSessionId` ; le rail
    n'affiche/ne compte que les missions de la conversation active et
    disparaît si la session n'en a aucune (nouveau chat = zéro) ;
  - réinitialisation de `openId` et `showFinished` à chaque changement de
    session (historique replié, popover fermé) ;
  - popover fermé automatiquement si la mission n'appartient plus à la
    session active ;
  - aucune suppression en base : les anciennes sessions conservent leurs
    missions/rapports/diffs quand on les rouvre ; cartes de délégation et
    lancement manuel inchangés.
- Tests : `SubagentPanel.test.tsx` (11 tests : session active seule, session
  vide = aucun rail, reset historique/popover au changement de chat),
  `FleetDiff.test.tsx` (session active positionnée), e2e
  `subagents.spec.ts` (changement de session → rail absent).
- Validation application réelle (candidat paquet 2.16.7, UI Wayland plein
  écran, base isolée copiée de la base réelle avec session « Ancienne
  conversation » rattachée à 3 missions terminées) :
  - ouverture de l'ancienne conversation : rail « Terminés (3) » + « Lancer » ;
  - « Nouveau chat » (Ctrl+Shift+N) : rail totalement absent (aucun
    « Terminés », aucun « Lancer »), nouvelle session vide créée ;
  - réouverture de l'ancienne conversation : « Terminés (3) » + « Lancer »
    réapparaissent (historique conservé par session, base intacte).
- Vérifications : **320 tests Vitest / 72 fichiers**, **650 tests Rust /
  24 ignorés**, **38 tests E2E / 11 fichiers**, axe 0, `cargo fmt --check`,
  clippy `--workspace --all-targets -D warnings` verts (Prettier global
  signale uniquement `.video-v2/`, dossier utilisateur non suivi laissé
  intact). Audits : `cargo audit` 0 vulnérabilité (2 avertissements
  `unmaintained` autorisés : chrono, ttf-parser), `cargo deny check` OK,
  `pnpm audit --prod --audit-level=high` sans vulnérabilité connue.

## Publication et installation

- Assets : `glm-desktop-2.16.7-1-x86_64.pkg.tar.zst` (20 740 987 octets,
  SHA256 `9e378d682da8f4b69690c1258c6ac2dc92bd9f17c3c24684f9442821ccc11df5`) ;
  `GLM-Desktop_2.16.7_amd64.AppImage` (119 126 520 octets, SHA256
  `a08bd88af5d2402075c6bb891413e81baa992b20bfb134fe65f73cf1298fb973`) ;
  `SHA256SUMS` + signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=3864`).
- Publication : tag signé GPG `v2.16.7` sur `30c5ae6`, branche `main` poussée,
  release GitHub `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.7`
  (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.16.7-1`, `glm --version` = `glm 2.16.7`, `glm doctor` OK,
  `pacman -Qkk` = 22 fichiers / 0 fichier modifié ; démarrage installé sur
  base isolée `GLM_STARTUP_MS=515`.
- Vérification sur l'application **installée** (base isolée avec session
  « Ancienne conversation » rattachée à 3 missions terminées) : l'ancienne
  conversation affiche « Terminés (3) » + « Lancer » ; « Nouveau chat »
  (Ctrl+Shift+N) masque totalement le rail (aucun « Terminés », aucun
  « Lancer »).

## Nettoyage

- Toolchain temporaire `/tmp/opencode/glm-tools` (pnpm, cargo-audit,
  cargo-deny), répertoires de test `/tmp/opencode/{rc-test,app-test,appimage-test}`,
  répertoire de release `/tmp/opencode/glm-release-2.16.7`, captures et
  diagnostics temporaires supprimés ; `target/`, `node_modules/`,
  `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`, `pkg/`,
  `src/`, paquets locaux et caches temporaires supprimés ; dossier
  utilisateur non suivi `.video-v2/` laissé intact ; arbre git propre sur
  `main`.

# État de session — 2026-12-19 — Release 2.16.6 (rail des sous-agents sans missions terminées)

## Correctif 2.16.6 — la barre des sous-agents n'accumule plus les missions finies

- Demande : la barre des sous-agents restait chargée de toutes les missions
  déjà terminées (10 pastilles affichées pour 2 missions en cours), ce qui
  surchargeait le bandeau au-dessus du composer ; corriger sans rien casser,
  avec tests avant release et installation.
- Diagnostic : `SubagentPanel` rendait `views` complet (tous les
  `subagent_runs` persistés, y compris `done`, `failed`, `stopped`,
  `interrupted`) et le compteur global additionnait tout l'historique.
- Correctif (`SubagentPanel.tsx`, `chat.css`, i18n) :
  - filtrage par défaut sur les seules missions actives (`running`,
    `queued`) ; le compteur et « N en cours » ne reflètent que les actives ;
  - bouton compact repliable « Terminés (N) » pour déplier à la demande les
    pastilles terminées et conserver l'accès au détail/rapport/logs/diff et
    à la reprise d'une mission interrompue ;
  - fermeture automatique du popover quand la mission n'est plus affichée ;
  - aucune modification du backend, du schéma SQLite ni des cartes de
    délégation du chat.
- Tests : `SubagentPanel.test.tsx` (actifs seuls, historique replié/déplié,
  disparition à la fin, aucune pastille si tout est terminé),
  `FleetDiff.test.tsx` (diff d'un sous-agent terminé via l'historique),
  e2e `subagents.spec.ts` (2 actifs affichés sur 4 missions seedées).
- Validation application réelle (candidat paquet 2.16.6, UI Wayland plein
  écran, base isolée copiée de la base réelle avec 10 missions terminées) :
  - au démarrage : rail compact « Terminés (10) » + « Lancer », aucune
    pastille terminée affichée ;
  - clic sur « Terminés (10) » : les 10 pastilles se déplient et le détail
    d'une mission s'ouvre (rapport/logs) ;
  - délégation réelle Rédacteur : pendant l'exécution, rail
    `1 · 1 EN COURS · Rédacteur · Terminés (10) · Lancer` (aucune mission
    terminée dans la barre) ; à la fin, la pastille active disparaît et le
    rail revient à « Terminés (11) ».
- Vérifications : **318 tests Vitest / 72 fichiers**, **650 tests Rust /
  24 ignorés**, **38 tests E2E / 11 fichiers**, axe 0, `cargo fmt --check`,
  clippy `--workspace --all-targets -D warnings` verts (Prettier global
  signale uniquement `.video-v2/`, dossier utilisateur non suivi laissé
  intact). Audits : `cargo audit` 0 vulnérabilité (2 avertissements
  `unmaintained` autorisés : chrono, ttf-parser), `cargo deny check` OK,
  `pnpm audit --prod --audit-level=high` sans vulnérabilité connue.

## Publication et installation

- Assets : `glm-desktop-2.16.6-1-x86_64.pkg.tar.zst` (20 728 651 octets,
  SHA256 `5fdcea3a79fffd309b503e050b550e38e042ac0b45bba516255a4efb70eefb83`) ;
  `GLM-Desktop_2.16.6_amd64.AppImage` (119 126 520 octets, SHA256
  `20eaf90a4831fc04464bae94ba23de2660fbf7b2eb5ad33f552235521d58a886`) ;
  `SHA256SUMS` + signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=3865`).
- Publication : tag signé GPG `v2.16.6` sur `2a0e811`, branche `main` poussée,
  release GitHub `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.6`
  (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.16.6-1`, `glm --version` = `glm 2.16.6`, `glm doctor` OK,
  `pacman -Qkk` = 22 fichiers / 0 fichier modifié ; démarrage installé sur
  base isolée `GLM_STARTUP_MS=601`.
- Vérification sur l'application **installée** (base isolée copiée de la base
  réelle avec 10 missions terminées) : rail compact « Terminés (10) » +
  « Lancer », aucune pastille terminée affichée.

## Nettoyage

- Toolchain temporaire `/tmp/opencode/glm-tools` (pnpm, cargo-audit,
  cargo-deny), répertoires de test `/tmp/opencode/{rc-test,app-test,appimage-test}`,
  répertoire de release `/tmp/opencode/glm-release-2.16.6`, captures et
  diagnostics temporaires supprimés ; `target/`, `node_modules/`,
  `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`, `pkg/`,
  `src/`, paquets locaux et caches temporaires supprimés ; dossier
  utilisateur non suivi `.video-v2/` laissé intact ; arbre git propre sur
  `main`.

# État de session — 2026-12-19 — Release 2.16.5 (gel WebKitGTK au streaming)

## Correctif 2.16.5 — interface figée pendant les longues réponses et sous-agents

- Demande : GLM Desktop venait de figer après la recherche immobilière
  Kénitra (« corrige car c'est figé et je ne peux plus rien faire… sans rien
  casser d'autre, réactif et rapide, regarde pourquoi ça fige »).
- Diagnostic :
  - `coredumpctl info 237067` : `WebKitWebProcess` SIGABRT, thread
    `WatchDogQueue`, message GLib « WebProcess didn't exit as expected after
    the UI process connection was closed » (conséquence de la fermeture du
    processus UI à 11:48:55, pas la cause du gel) ;
  - portée `app-Hyprland-gtk-…-6c6296fd.scope` : 2 min 51 s CPU en 4 min 56 s
    (pic 555 Mo), aucun OOM/erreur GPU/DRM dans le journal ;
  - capture réelle du 11:48:44 : l'UI affichait encore « GLM écrit… », le
    bouton d'arrêt et « 1 EN COURS » alors que le sous-agent Researcher était
    `done` depuis 11:48:20 et la réponse finale enregistrée à 11:48:33 — la
    boucle d'événements/rendu WebKitGTK était saturée ;
  - reproduction plein écran sur 2.16.4 avec une réponse Markdown de ~9 000
    caractères/tableaux : `WebKitWebProcess` 100–135 % CPU en continu ; en
    sous-agent seul : 50–65 %. Causes : Markdown (remark-gfm/math + KaTeX)
    reparsé à chaque frame, `MessageItem` ré-rendu à chaque événement
    sous-agent (Markdown non mémoïsé), animations CSS infinies
    (`subagent-pulse`, `caret-pulse`, `shimmer`).
- Correctif (frontend uniquement) :
  - `store/chat.ts` : buffer de tokens coalescé adaptatif (100 ms jusqu'à
    4 000 caractères, 250 ms au-delà) + flush immédiat sur `onDone`/`onError` ;
  - `styles/chat.css` : suppression des animations infinies du chat
    (`subagent-pulse`, `caret-pulse`, `shimmer`) remplacées par des
    indicateurs statiques ;
  - `Markdown.tsx` : composant `memo`, plugins mathématiques chargés seulement
    si le contenu contient `$` ;
  - `ChatView.tsx` : abonnement à la présence du stream au lieu de l'objet
    complet ;
  - tests : `store/chatStream.test.ts` (coalescence, seuil long, flush
    immédiat) et garde-fou dans `LayoutSpacing.test.ts`.
- Vérifié sur l'application réelle (UI Wayland plein écran, base isolée) :
  - avant (2.16.4) : streaming ~9 000 caractères → 100–135 % CPU ;
  - après (2.16.5) : streaming ~12 000 caractères → 30–60 % CPU, repos 1–2 % ;
    délégation réelle Rédacteur → 27–34 % pendant l'exécution, rapport et
    carte « Terminé » affichés, UI réactive.
- `pnpm check` vert : 316 Vitest / 72 fichiers, 650 Rust / 24 ignorés,
  38 E2E / 11 fichiers, axe 0, fmt/clippy OK.
- Audits : `cargo audit` 0 vulnérabilité (2 avertissements unmaintained
  autorisés : chrono, ttf-parser), `cargo deny check` OK, `pnpm audit --prod
  --audit-level=high` sans vulnérabilité connue.

## Publication et installation

- Assets : `glm-desktop-2.16.5-1-x86_64.pkg.tar.zst` (20 740 271 octets,
  SHA256 `c680e2a04383c8b1d5f782b53b8d3904b157e98bef9a4660d4edded7bb490e16`) ;
  `GLM-Desktop_2.16.5_amd64.AppImage` (119 126 520 octets, SHA256
  `0ec16fa4d860678cff63638c3dc66b42e0d3ebb5eb13aaaecac68ac929014164`) ;
  `SHA256SUMS` + signatures `.asc` et `.minisig` vérifiées ; AppImage lancée
  sur base isolée (`GLM_STARTUP_MS=1139`).
- Publication : tag signé GPG `v2.16.5` sur `9e7b296`, branche `main` poussée,
  release GitHub `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.5`
  (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.16.5-1`, `glm --version` = `glm 2.16.5`, `glm doctor` OK,
  `pacman -Qkk` = 22 fichiers / 0 modifié ; démarrage installé sur base
  isolée `GLM_STARTUP_MS=701`.
- Vérification sur l'application **installée** (base isolée, UI Wayland plein
  écran, provider réel `deepseek-v4.1-flash-1214`) :
  - délégation Rédacteur : `WebKitWebProcess` 26–39 % CPU pendant
    l'exécution, rapport de 1 706 caractères, carte « Délégation à Rédacteur ·
    Terminé » et rapport affichés ;
  - streaming d'une réponse Markdown de ~10 800 caractères avec tableaux :
    `WebKitWebProcess` 45–69 % CPU (contre 100–135 % en 2.16.4), retour à
    1–2 % au repos, aucun nouveau coredump.

## Nettoyage

- Toolchain temporaire `/tmp/opencode/glm-tools` (pnpm, cargo-audit,
  cargo-deny), répertoires de test `/tmp/opencode/{freeze-test,fix-test,app-test,appimage-test}`,
  répertoire de release `/tmp/opencode/glm-release-2.16.5`, captures et
  diagnostics temporaires supprimés ; `target/`, `node_modules/`,
  `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`, `pkg/`,
  `src/`, paquets locaux et caches temporaires supprimés ; arbre git propre
  sur `main`.

# État de session — 2026-12-19 — Release 2.16.4 (rapports des bots Dots toujours livrés)

## Correctif 2.16.4 — rapports Dots vides / budget d'outils épuisé

- Demande : GLM n'arrivait pas à obtenir de rapport exploitable des bots Dots
  (« toujours vide »), avec 3 sous-agents Researcher relancés ; contrôler,
  tester sur l'application avant release et installation.
- Diagnostic dans la base réelle : trois exécutions `bot:researcher` à
  20/20 itérations (1,42 M / 1,31 M / 0,79 M tokens d'entrée, ~0,40 $ chacune) ;
  la 2e et la 3e avaient `output`/`report` vides (uniquement du raisonnement
  et des appels d'outils), la 1re ne contenait qu'un récit de démarche. Le
  sous-agent n'avait ni compaction du contexte ni appel de synthèse finale
  après épuisement du budget.
- Implémentation (`subagents.rs`, `commands.rs`) :
  - appel final **sans outils** (`synthesize_subagent_report`) quand
    `budget_exhausted` ou sortie vide : consigne de rédiger le rapport complet
    à partir des informations déjà obtenues ; usage/tokens/coût cumulés ;
  - repli déterministe `fallback_subagent_report` sur les 4 derniers
    résultats d'outils utiles si la synthèse échoue (jamais de rapport vide) ;
  - compaction du contexte : résultat d'outil plafonné à 6 000 caractères dans
    la conversation, 5 résultats récents complets, anciens tronqués à
    600 caractères (`compact_subagent_observations`) ;
  - prompts sous-agents renforcés (outils parcimonieux, rapport final
    obligatoire) ; prompt parent : attendre `wait_subagent`, ne relancer que
    sur échec ou rapport inutilisable.
- Tests sur l'application réelle (binaire debug du checkout, UI Wayland, base
  isolée) :
  - serveur OpenAI mocké : `delegate_to_bot` Researcher forcé à 20 itérations
    `list_directory` puis appel de synthèse finale `tools_count=0` (43
    messages, 1 662 caractères) → `subagent_runs.status=done`,
    `budget_exhausted=1`, rapport final de 111 caractères non vide ; UI :
    carte « Délégation à Researcher · Terminé » + « Rapport final du bot » et
    rail Researcher ;
  - provider réel `deepseek-v4.1-flash-1214` : « Demande au bot Rédacteur
    d'écrire un slogan court pour GLM Desktop, puis attends son rapport. » →
    `delegate_to_bot` puis `wait_subagent` : rapport Rédacteur de 1 627
    caractères en 1 itération (13 795 → 1 118 tokens, 0,00495 $), synthèse GLM
    avec le rapport.
- Tests automatisés : 2 tests Rust ajoutés (`budget_epuise_force_une_synthese_finale_sans_outils`,
  `compacte_les_anciens_resultats_outils_sans_toucher_aux_recents`), budget
  test mis à jour. Total 650 Rust / 24 ignorés, 312 Vitest / 71 fichiers,
  38 E2E, axe 0. Aucun changement de schéma SQLite (v32), aucune nouvelle
  dépendance.

## Publication et installation

- Assets : `glm-desktop-2.16.4-1-x86_64.pkg.tar.zst` (20 738 109 octets,
  SHA256 `e3e2ff16b4ff3a5cda57f394e46d3bebe4fc1a4a03c1b4c857c6a795d67d05b9`) ;
  `GLM-Desktop_2.16.4_amd64.AppImage` (119 126 520 octets, SHA256
  `8dd1b3c4dce7ab272c20b70838496bf2379080540617f4c1ac1491ebce295cfe`) ;
  `SHA256SUMS` + signatures `.asc` et `.minisig` vérifiées (GPG et
  `minisign-verify`), AppImage lancée sur base isolée (`GLM_STARTUP_MS=1293`).
- Publication : tag signé GPG `v2.16.4` sur `a0486e8`, branche `main` poussée,
  release GitHub `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.4`
  (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.16.4-1`, `glm --version` = `glm 2.16.4`, `glm doctor` OK ; démarrage
  installé sur base isolée `GLM_STARTUP_MS=543`.
- Vérification sur l'application **installée** (base isolée, serveur OpenAI
  mocké) : Researcher poussé à 20 itérations d'outils puis synthèse finale
  `tools_count=0` (43 messages, 1 662 caractères) → statut `done`,
  `budget_exhausted=1`, rapport final non vide de 111 caractères transmis à
  GLM.

## Nettoyage

- Toolchain temporaire `/tmp/opencode/glm-tools`, test applicatif
  `/tmp/opencode/app-test`, diagnostic `/tmp/opencode/diag`, répertoire de
  release `/tmp/opencode/glm-release-2.16.4`, vérification Minisign, notes,
  logs, `target/`, `node_modules/`,
  `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`, `pkg/`,
  `src/`, paquets locaux et caches temporaires supprimés ; arbre git propre
  sur `main`.

# État de session — 2026-12-19 — Release 2.16.3 (plafond quotidien fiable)

## Correctif 2.16.3 — plafond quotidien fiable, visible et cohérent

- Demande : le système de budget semblait ne pas fonctionner, réglé sur 0 il
  continuait à calculer/laisser passer ; contrôler, tester sur l'application
  avant release et installer.
- Causes constatées :
  - `0` désactivait le plafond (contraire à l'attente « 0 = rien autorisé »)
    et aucun état visible n'indiquait si le plafond était actif ;
  - `cost_since` ne sommait que les messages du chat, ignorant flotte et
    sous-agents ; l'alerte à 80 % promise n'existait que pour le mensuel
    (avec un seuil `> 0.8` au lieu de `>= 0.8`) ;
  - le contrôle n'était fait que dans `send_message` (pas régénération,
    édition, reprise, sous-agents, flotte) ;
  - si l'UI n'envoyait pas de prix, `cost_usd` restait NULL et le budget ne
    se déclenchait jamais (constaté sur un message réel de la base).
- Implémentation :
  - `DailyBudgetStatus` (`daily_budget_status`) : `enabled`, `budgetUsd`,
    `spentTodayUsd`, `ratio`, `level` (`disabled`/`ok`/`warning`/`exceeded`) ;
    clés `providers.budgetDaily` et `providers.budgetDailyEnabled`
    (défaut actif, `false` désactive le plafond) ; plafond 0 $ actif ⇒
    `exceeded` immédiat et blocage de tous les envois ;
  - `cost_since_all` agrège `messages`, `agent_runs` et `subagent_runs` ;
    `ensure_budget` appelé dans `send_message`, `regenerate`, `edit_message`,
    `resume_generation`, `SubagentManager::spawn` et `fleet::start_fleet` ;
  - `effective_prices` (backend) : repli sur `estimate_prices(model)` si les
    prix UI sont absents/invalides, utilisé dans `chat.rs` pour persister
    `cost_usd` ;
  - UI : interrupteur « Plafond quotidien actif », statut détaillé dans
    Réglages → Modèles & Providers (dépensé aujourd'hui / plafond / %,
    message spécial à 0 $), bandeau d'alerte quotidien dans la Topbar,
    section « Budget quotidien » dans Coûts ; rafraîchissement du store de
    coûts à chaque changement de budget et sur `cost://update` ;
  - seuil mensuel `>= 0.8` ; i18n fr/en, docs PROVIDERS/DECISIONS.
- Tests sur l'application réelle (binaire debug du checkout, UI Wayland,
  base isolée, mock OpenAI, modèle `deepseek-chat` avec prix UI nuls) :
  - plafond actif 0 $ : bandeau « Budget quotidien atteint », envoi refusé
    avec toast explicite « Budget quotidien à 0 $ : aucun envoi autorisé… »,
    0 message créé et 0 requête mock ;
  - plafond 5 $ : envoi autorisé, réponse mock, `cost_usd = 0.0000654`
    persisté (120→30 tokens, repli backend) et affiché `$0.000065` ;
  - plafond 0,00001 $ après dépense : bandeau d'alerte et envoi suivant
    bloqué (0 requête mock, base inchangée) ;
  - plafond désactivé (`budgetDailyEnabled=false`) avec 0 $ : envoi autorisé
    et coût enregistré.
- Tests automatisés : 3 tests Rust dans `commands.rs` (plafond 0/toggle,
  agrégation + alerte 80 %, repli de prix), 1 test dans `glm-memory`
  (seuil 80 % inclus), 1 test store coûts, 1 test Réglages budget.
  Aucun changement de schéma SQLite (v32), aucune nouvelle dépendance.

## Publication et installation

- Assets : `glm-desktop-2.16.3-1-x86_64.pkg.tar.zst` (20 727 234 octets,
  SHA256 `49b0b550a0ae276996756c9ce7998e7acbfb590d8e02fb165f92f56f027d1609`) ;
  `GLM-Desktop_2.16.3_amd64.AppImage` (119 118 328 octets, SHA256
  `681af3531ad3eca1d8356bf7f28297b478c88b1fecd14e958088866754e8f412`) ;
  `SHA256SUMS` + signatures `.asc` et `.minisig` vérifiées (GPG et
  `minisign-verify`), AppImage lancée sur base isolée (`GLM_STARTUP_MS=1234`).
- Publication : tag signé GPG `v2.16.3` sur `187a079`, branche `main` poussée,
  release GitHub `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.3`
  (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.16.3-1`, `glm --version` = `glm 2.16.3`, `glm doctor` OK ; démarrage
  installé sur base isolée `GLM_STARTUP_MS=516`.
- Vérification sur l'application **installée** (base isolée, serveur OpenAI
  mocké, plafond actif à 0 $) : bandeau « Budget quotidien atteint », envoi
  refusé avec message explicite, 0 message créé et 0 requête au provider.

## Nettoyage

- Toolchain temporaire `/tmp/opencode/glm-tools`, test applicatif
  `/tmp/opencode/app-test`, répertoire de release
  `/tmp/opencode/glm-release-2.16.3`, vérification Minisign, notes, logs,
  `target/`, `node_modules/`, `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`,
  `pkg/`, `src/`, paquets locaux et caches temporaires supprimés ; arbre git
  propre sur `main`.

# État de session — 2026-12-19 — Release 2.16.2 (délégation Dots fiable et témoin visible)

## Correctif 2.16.2 — délégation Dots fiable et témoin visible

- Demande : la délégation aux bots compagnons semblait ne pas fonctionner et
  aucun témoin ne la montrait ; contrôler, tester sur l'application avant
  release et installer.
- Constat : la 2.16.1 exposait bien `delegate_to_bot` et le catalogue, et une
  demande explicite déclenchait la délégation, mais (1) la consigne placée au
  milieu du prompt n'était pas suivie sur les demandes naturelles comme
  « crée une page web… », (2) le seul témoin était le rail flottant en haut à
  droite qui recouvrait le message utilisateur, (3) les appels d'outil étaient
  repliés dans « N outils utilisés ».
- Implémentation :
  - `append_bot_delegation_prompt` déplacé en **fin de prompt système** avec
    une règle prioritaire (« tu DOIS lancer comme sous-agent »), des exemples
    de routage par bot et le catalogue des bots actifs ; description de
    `delegate_to_bot` alignée ;
  - nouvelles cartes de témoin dans `MessageItem` : section « Bots Dots
    mobilisés » avec avatar Dot, « Délégation à <bot> », mission, statut en
    direct depuis `useSubagentsStore`, erreur et rapport final repliable ;
    cartes affichées dès l'appel `delegate_to_bot` ; i18n fr/en ; styles
    Graphite Aurora ;
  - `SubagentPanel` : rail dans le flux juste au-dessus du composer (plus de
    recouvrement des messages), pastilles avec nom du bot et avatar Dot,
    popover ouvert vers le haut ; tests Vitest dédiés
    (`MessageDelegation.test.tsx`, `SubagentPanel.test.tsx`).
- Tests réels sur l'application (UI Wayland, base isolée, binaire debug
  construit depuis le checkout) :
  - serveur OpenAI local mocké : les requêtes capturées confirment que le
    parent reçoit la règle Dots, le catalogue et `delegate_to_bot` (132 outils)
    tandis que les sous-agents (130 outils) ne reçoivent pas `delegate_to_bot` ;
    captures UI : cartes Designer + Rédacteur « Terminé » avec rapports et rail
    « 2 · Designer · Rédacteur » au-dessus du composer ;
  - provider réel configuré (`deepseek-v4.1-flash-1214`) sur « tu peux me
    créer une page web pour une pub sur le Maroc » : `delegate_to_bot` appelé
    automatiquement pour Designer et Rédacteur, rail « 2 en cours » visible
    dans l'interface (application arrêtée après constat pour limiter les
    coûts).
- Tests automatisés : `pnpm check` vert, **310 tests Vitest / 71 fichiers**,
  **644 tests Rust passés / 24 ignorés**, **38 tests E2E / 11 fichiers**,
  axe-core 0 violation ; audits `pnpm audit`, `cargo audit`, `cargo deny` OK.
  Aucun changement de schéma SQLite (v32), aucune nouvelle dépendance.

## Publication et installation

- Assets : `glm-desktop-2.16.2-1-x86_64.pkg.tar.zst` (20 725 151 octets,
  SHA256 `76a19b09cd871ac04588c0d033f1068da1761927c8e3cf4c0fc32300ce2ea938`) ;
  `GLM-Desktop_2.16.2_amd64.AppImage` (119 110 136 octets, SHA256
  `020b2b1e26dd30bbb184ddf8009d89579ab8314cc184b2f114cd9196c5ff329b`) ;
  `SHA256SUMS` + signatures `.asc` et `.minisig` vérifiées (GPG et
  `minisign-verify`), AppImage lancée sur base isolée (`GLM_STARTUP_MS=1333`).
- Publication : tag signé GPG `v2.16.2` sur `872a727`, branche `main` poussée,
  release GitHub `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.2`
  (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.16.2-1`, `glm --version` = `glm 2.16.2`, `glm doctor` OK ; démarrage
  installé sur base isolée `GLM_STARTUP_MS=501`.
- Vérification sur l'application **installée** (base isolée + serveur OpenAI
  mocké, UI Wayland) : payload parent avec règle Dots + catalogue +
  `delegate_to_bot` (132 outils), sous-agents sans outil de délégation
  (130 outils), cartes « Bots Dots mobilisés · 2 » Designer/Rédacteur
  terminées avec rapports et rail « 2 · Designer · Rédacteur » au-dessus du
  composer visibles à l'écran ; application arrêtée ensuite.

## Nettoyage

- Toolchain temporaire `/tmp/opencode/glm-tools`, test applicatif
  `/tmp/opencode/app-test`, répertoire de release
  `/tmp/opencode/glm-release-2.16.2`, vérification Minisign, notes, logs,
  `target/`, `node_modules/`, `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`,
  `pkg/`, `src/`, paquets locaux et caches temporaires supprimés ; arbre git
  propre sur `main`.

# État de session — 2026-12-19 — Release 2.16.1 (collaboration des bots Dots)

## Correctif 2.16.1 — bots compagnons utilisables comme sous-agents

- Demande : GLM ne communiquait plus avec les autres bots compagnons (Dots) et
  ne les faisait plus travailler comme sous-agents lorsqu'on lui confiait une
  tâche ; rétablir ce comportement, publier la release et installer.
- Implémentation :
  - prompt système enrichi (`append_bot_delegation_prompt` dans `commands.rs`)
    avec consigne de décomposition/délégation et catalogue des bots actifs
    (identifiant, nom, résumé de persona, bot courant exclu), masqué en effort
    faible ou si l'allowlist du bot courant exclut `delegate_to_bot` ;
  - nouvel outil natif `delegate_to_bot(bot, task)` (sans approbation) :
    résolution par identifiant ou nom (casse/accents via id), refus de
    l'auto-délégation, lancement en arrière-plan via
    `SubagentManager::spawn_bot` ; suivi standard (`wait_subagent`,
    `subagent_status`, `cancel_subagent`), reprise après interruption ;
  - rôle de bot : persona, provider/modèle du bot (sinon hérités), température,
    top_p, max_tokens, allowlist d'outils/compétences, mémoires FTS du bot
    pertinentes pour la mission, budget de 20 itérations ; identité portée par
    `template_id = "bot:<id>"` (template_name = nom, template_icon = avatar
    seed), sans changement de schéma SQLite (v32) ;
  - interface : avatar Dot dans les pastilles et le détail du rail des
    sous-agents (`SubagentPanel`) pour les bots délégués ;
  - statistiques : `bot_stats` agrège aussi les missions exécutées comme
    sous-agent (messages, tokens, coût, providers, dernière utilisation) ;
  - garde-fous : `delegate_to_bot` et `spawn_subagent` retirés des outils des
    sous-agents (anti-récursion), `delegate_to_bot` masqué en effort faible,
    ajouté à la liste noire de l'API locale (`glm-server`) et aux marqueurs
    d'injection ; outil exclu du serveur MCP intégré comme les autres outils
    internes.
- Tests ajoutés : résolution id/nom/erreur, rôle bot + allowlist + mémoires,
  prompt de délégation (effort faible, bot restreint), auto-délégation et bot
  inconnu refusés, mission réelle d'un bot délégué sur serveur Ollama factice
  (rapport, usage, injection parente), statistiques de bot déléguées, rendu Dot
  dans `SubagentPanel`.

### Vérifications

- `pnpm check` vert : **307 tests Vitest / 70 fichiers**, **644 tests Rust
  passés / 24 ignorés** (637 avant + 7 nouveaux tests), **38 tests E2E / 11
  fichiers**, axe-core 0 violation, `cargo fmt --check`, clippy
  `--workspace --all-targets -D warnings`.
- Audits : `pnpm audit --prod --audit-level=high` OK, `cargo audit` OK
  (2 avertissements `unmaintained` autorisés), `cargo deny check` OK.
- Départ réel du dépôt : **2.16.0** ; aucun changement de schéma SQLite (v32),
  aucune nouvelle dépendance Cargo/pnpm.

## Publication et installation

- Assets : `glm-desktop-2.16.1-1-x86_64.pkg.tar.zst` (20 723 804 octets,
  SHA256 `20cf1670992a3c05dbda539a5a3e3bdd92b582582bfda387b1ba8c5a53af7098`) ;
  `GLM-Desktop_2.16.1_amd64.AppImage` (119 122 424 octets, SHA256
  `900bc56557f900fbf7294e7b9ed39a3315adbe2959bb51829fff2dc151c3b45e`) ;
  `SHA256SUMS` + signatures `.asc` et `.minisig` vérifiées (GPG et
  `minisign-verify`), AppImage lancée sur base isolée (`GLM_STARTUP_MS=1268`).
- Publication : tag signé GPG `v2.16.1` sur `c2d8ee3`, branche `main` poussée,
  release GitHub `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.1`
  (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.16.1-1`, `glm --version` = `glm 2.16.1`, `glm doctor` OK ; démarrage
  installé sur base isolée `GLM_STARTUP_MS=556`.

## Nettoyage

- Toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de release
  `/tmp/opencode/glm-release-2.16.1`, vérification Minisign, notes, captures,
  logs, `target/`, `node_modules/`, `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`,
  `pkg/`, `src/`, paquets locaux et caches temporaires supprimés ; arbre git
  propre sur `main`.

# État de session — 2026-12-18 — Release 2.16.0 (capacités étendues)

## Ajouté — capacités étendues (branche `feature/2.16.0-capacites`)

- **38 compétences intégrées (26 → 38)** : ajout de `sql-optimisation`,
  `regex-maitre`, `performance-web`, `api-rest`, `conteneurs-docker`,
  `seo-audit`, `accessibilite-web`, `veille-concurrentielle`,
  `plan-formation`, `automatisation-cli`, `maths-resolution`,
  `veille-technologique` (documents denses ≥ 60 lignes, frontmatter complet,
  `BUILTIN_SKILLS` à 38, tests et compteur de seed mis à jour) ; i18n
  fr/en « 38 d'un coup / all 38 at once ».
- **11 serveurs MCP préconfigurés (5 → 11)** : `context7`
  (`npx -y @upstash/context7-mcp`), `sequential-thinking`
  (`npx -y @modelcontextprotocol/server-sequential-thinking`), `memory`
  (`npx -y @modelcontextprotocol/server-memory`), `fetch`
  (`uvx mcp-server-fetch`), `git` (`uvx mcp-server-git`), `time`
  (`uvx mcp-server-time`), tous `INSERT OR IGNORE`/stdio/activés. Paquets
  vérifiés sur npm (4.9.15, 2.2.2, 2.2.4) et PyPI (2026.12.18) avant
  inscription ; aucun changement de nom. Test des 6 ids (unicité, enabled,
  commande, args) ajouté.
- **18 bots prédéfinis (12 → 18)** : six personas françaises denses
  (`SQL_PERSONA`, `DESIGNER_PERSONA`, `DATAVIZ_PERSONA`,
  `NEGOCIATEUR_PERSONA`, `ARCHITECTE_PERSONA`, `CHEF_PROJET_PERSONA`) et
  bots `sql`, `designer`, `dataviz`, `negociateur`, `architecte`,
  `chef-projet` avec avatars déterministes ; tests glm-memory et
  restauration `commands.rs` mis à jour (18/17/18).
- **6 outils d'agent (39 → 45)** : `directory_tree`, `find_file`,
  `count_lines`, `list_processes`, `http_request`, `append_file` avec
  schémas, dispatch, helpers `tree_lines`/`find_files_by_name` (exclusions
  `.git`/`node_modules`, chemins sensibles, limites), verdicts `classify`
  Safe pour `http_request`/`list_processes`, `http_request` encapsulé en
  contenu externe non fiable et tests dédiés (3 tests).
- **Version 2.16.0** alignée (Cargo.toml/Cargo.lock, manifests npm/Tauri,
  PKGBUILD, packaging/release, README exemples) et CHANGELOG/README mis à
  jour. Départ réel du dépôt : **2.15.7** (le prompt indiquait 2.15.6) ;
  dérive signalée ici, aucun schéma SQLite modifié (v32), aucune nouvelle
  dépendance.

## Vérifications

- `pnpm check` vert : **306 tests Vitest / 70 fichiers**, **637 tests Rust
  passés / 24 ignorés** (634 avant + 3 tests d'outils), **38 tests E2E / 11
  fichiers**, axe-core 0 violation, `cargo fmt --check`, clippy
  `--workspace --all-targets -D warnings`.
- Ciblé : `cargo test -p glm-core -p glm-memory` (14 + 89 tests, 18 presets,
  11 serveurs MCP), `builtin_library_is_complete_and_dense` (38 skills),
  `tools::tests` (dont les 6 nouveaux outils).

## Publication et installation

- Assets : `glm-desktop-2.16.0-1-x86_64.pkg.tar.zst` (20 711 080 octets,
  SHA256 `10bbb20bbd245c225e54b3bc3e3035d2aa6181a7805b32c469b9b06515bd3782`) ;
  `GLM-Desktop_2.16.0_amd64.AppImage` (119 093 752 octets, SHA256
  `42d6b67fb880b5987a630dcf92e5a35e41b6fa264bd298f0a2e725d09c234f95`) ;
  `SHA256SUMS` + signatures `.asc` et `.minisig` vérifiées (GPG et
  `minisign-verify`), AppImage lancée sur base isolée (`GLM_STARTUP_MS=660`).
- Audits : `pnpm audit --prod --audit-level=high` OK, `cargo audit` OK
  (2 warnings unmaintained autorisés), `cargo deny check` OK.
- Publication : tag signé GPG `v2.16.0` sur `00e68ed`, branche `main` poussée,
  release GitHub `https://github.com/actionazero/glm-desktop/releases/tag/v2.16.0`
  (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.16.0-1`, `glm --version` = `glm 2.16.0`, `glm doctor` OK ; démarrage
  installé sur base isolée `GLM_STARTUP_MS=552`.

## Nettoyage

- Toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de release,
  projet de vérification Minisign, logs, `target/`, `node_modules/`,
  `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`, `pkg/`,
  `src/`, paquets locaux et caches temporaires supprimés ; arbre git propre
  sur `main`.

# État de session — 2026-12-18 — Release 2.15.7 (modèles par défaut configurables)

## Correctif 2.15.7

- Demande : la section Modèles par défaut (Chat/Code/Vision) ne proposait que
  « Utiliser la sélection » et ne permettait ni de choisir un modèle détecté
  sur les providers actifs, ni de supprimer/laisser vide.
- Implémentation : `SettingsProviders` lit `list_all_models` (chat store) et
  affiche pour chaque usage un `<select>` groupé par provider actif (optgroup,
  marqueur vision), avec rafraîchissement, compteur providers/modèles et
  erreurs par provider ; option « Non défini » + bouton corbeille dédié pour
  vider `models.default.<usage>` ; conservation d’un défaut enregistré si son
  modèle n’est plus détecté. Styles ajoutés dans `settings.css` (tokens de
  l’application) et i18n fr/en.
- Vérifications : `pnpm check` vert (**306 Vitest / 70 fichiers**, **634 Rust
  passés / 24 ignorés**, **38 E2E / 11 fichiers**, axe 0) ;
  `SettingsDefaults.test.tsx` ajouté.
- Assets : `glm-desktop-2.15.7-1-x86_64.pkg.tar.zst` (20 667 194 octets,
  SHA256 `cca281925be31d61468e488d222efde8c8df827b798afeb14dec58487660b0e2`) ;
  `GLM-Desktop_2.15.7_amd64.AppImage` (119 069 176 octets, SHA256
  `458b8a149ef788942ad74f1fef979422364d918e96310f1af77c80a7dff78f84`) ;
  signatures GPG/Minisign vérifiées (`GLM_STARTUP_MS=1162`).
- Publication : commit `281e317`, tag signé GPG `v2.15.7`, release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.7` (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.15.7-1`, `glm --version` = `glm 2.15.7`, `glm doctor` OK ; démarrage
  installé sur base isolée `GLM_STARTUP_MS=519` (RSS 607 Mio, PSS 312 Mio).
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de
  release, logs, `target/`, `node_modules/`, `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`,
  `pkg/`, `src/`, paquet local et fichiers temporaires supprimés ; arbre git
  propre.

# État de session — 2026-12-18 — Release 2.15.6 (scroll page Compétences)

## Correctif 2.15.6

- Cause : `.skills-view` et son layout (`.skills-column`, `.skills-header`,
  `.skills-title`, `.skills-subtitle`) étaient définis dans `mcp.css`, chargé
  uniquement par `McpView` (lazy). Ouverte directement après démarrage, la
  page Compétences n’avait donc ni `overflow-y: auto`, ni `flex: 1`, ni
  `min-height: 0` : contenu coupé et page impossible à défiler.
- Correctif : déplacement des règles de layout Compétences dans `skills.css`
  (chargé avec le chunk SkillsView) ; `mcp.css` ne garde que les règles MCP ;
  test de contrat CSS ajouté dans `LayoutSpacing.test.ts`.
- Vérifications : `pnpm check` vert (**303 Vitest / 69 fichiers**, **634 Rust
  passés / 24 ignorés**, **38 E2E / 11 fichiers**, axe 0).
- Assets : `glm-desktop-2.15.6-1-x86_64.pkg.tar.zst` (20 672 031 octets,
  SHA256 `d84ab8ab452dd5351f57b5393819d6f0d02b9371a7db47916cf401dfea816d50`) ;
  `GLM-Desktop_2.15.6_amd64.AppImage` (119 069 176 octets, SHA256
  `09462e434d66debb211a137889f7ac18fa98965c76e89ed1fd9dc54608e46e57`) ;
  signatures GPG/Minisign vérifiées (`GLM_STARTUP_MS=1114`).
- Publication : commit `7c00a62`, tag signé GPG `v2.15.6`, release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.6` (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.15.6-1`, `glm --version` = `glm 2.15.6`, `glm doctor` OK ; démarrage
  installé sur base isolée `GLM_STARTUP_MS=520` (RSS 612 Mio, PSS 315 Mio).
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de
  release, logs, `target/`, `node_modules/`, `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`,
  `pkg/`, `src/`, paquet local et fichiers temporaires supprimés ; arbre git
  propre.

# État de session — 2026-12-18 — Release 2.15.5 (lecture vocale à bascule)

## Correctif 2.15.5

- Demande : le bouton haut-parleur d’un message lance la lecture mais ne
  permet pas de l’arrêter ; vouloir activer/désactiver avec le même bouton.
- Implémentation : le bouton message utilise le moteur vocal annulable
  (`voice_speak_text`) et devient « Arrêter la lecture » (icône carré,
  `aria-pressed`, style actif) pendant la lecture ; second clic →
  `voice_speak_stop`. Nouvelle méthode Rust `VoiceEngine::stop_speaking` +
  commande `voice_speak_stop` (arrêt Piper/aplay, file vidée, état
  Idle/Listening sans barge-in), `speak_text` refuse un texte sans contenu
  lisible, `speakingMessageId` dans le store voix synchronisé par
  `voice://state` et changement de message géré.
- Vérifications : `pnpm check` vert (**302 Vitest / 69 fichiers**, **634 Rust
  passés / 24 ignorés**, **38 E2E / 11 fichiers**, axe 0) ;
  `MessageSpeech.test.tsx` et test Rust ajoutés.
- Assets : `glm-desktop-2.15.5-1-x86_64.pkg.tar.zst` (20 657 957 octets,
  SHA256 `2efa09cfdcc00e617d5dbadbf07f862161f0db4d8a129ea77cf091d887a2bc5c`) ;
  `GLM-Desktop_2.15.5_amd64.AppImage` (119 073 272 octets, SHA256
  `2faa307a33866b153604ea3925af4ce43dea53ff63cddcb77dce4e843b8dc277`) ;
  signatures GPG/Minisign vérifiées (`GLM_STARTUP_MS=1135`).
- Publication : commit `1cae788`, tag signé GPG `v2.15.5`, release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.5` (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.15.5-1`, `glm --version` = `glm 2.15.5`, `glm doctor` OK ; démarrage
  installé sur base isolée `GLM_STARTUP_MS=604` (RSS 626 Mio, PSS 324 Mio).
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de
  release, logs, `target/`, `node_modules/`, `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`,
  `pkg/`, `src/`, paquet local et fichiers temporaires supprimés ; arbre git
  propre.

# État de session — 2026-12-18 — Release 2.15.4 (bouton souvenirs injectés)

## Correctif 2.15.4

- Demande : remplacer la rangée de puces « Souvenirs utilisés » au-dessus du
  composer (brain injections) par un bouton compact.
- Implémentation : suppression du bloc `.composer-memories` et de ses chips ;
  ajout dans la barre d’actions du composer d’un bouton icône cerveau
  (`composer-memory-button`, style icône de l’application) toujours disponible,
  actif avec un badge compteur quand des souvenirs sont injectés, tooltip
  contenant le contenu des souvenirs et clic ouvrant le panneau Mémoire
  utilisateur. i18n fr/en et `ComposerMemory.test.tsx` ajoutés.
- Vérifications : `pnpm check` vert (**300 Vitest / 68 fichiers**, **633 Rust
  passés / 24 ignorés**, **38 E2E / 11 fichiers**, axe 0) ; tests ciblés
  Composer/Mémoire verts.
- Assets : `glm-desktop-2.15.4-1-x86_64.pkg.tar.zst` (20 654 074 octets,
  SHA256 `a961975cfd4e4fd19988943fa4ec209f5e046874e58723d025c6eaf5a8a44573`) ;
  `GLM-Desktop_2.15.4_amd64.AppImage` (119 060 984 octets, SHA256
  `163c9281fdffdf830208cb8ed6f27fd501ff8de7a6fc12728b95c032094f1541`) ;
  signatures GPG/Minisign vérifiées (`GLM_STARTUP_MS=1148`).
- Publication : commit `4ecbb54`, tag signé GPG `v2.15.4`, release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.4` (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.15.4-1`, `glm --version` = `glm 2.15.4`, `glm doctor` OK ; démarrage
  installé sur base isolée `GLM_STARTUP_MS=553` (RSS 606 Mio, PSS 313 Mio).
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de
  release, logs, `target/`, `node_modules/`, `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`,
  `pkg/`, `src/`, paquet local et fichiers temporaires supprimés ; arbre git
  propre.

# État de session — 2026-12-18 — Release 2.15.3 (correction mise en page Modèle / checkpoint)

## Correctif 2.15.3

- Cause : dans Réglages → Images, la colonne droite `.settings-images-model-field`
  pouvait déborder sur le libellé/aide de gauche car la zone gauche n'avait pas
  de `flex: 1 1 0` et le `<select>` gardait une largeur minimale fixe.
- Correctif CSS : colonne texte `flex: 1 1 0`, champ modèle contraint à
  `flex: 0 1 420px` avec largeur fluide, `.settings-inline-fields` et
  `<select>`/`<input>` en `width: 100%; min-width: 0`, statut aligné dans la
  largeur du champ ; testé aux largeurs bureau et fenêtre étroite.
- Vérifications : `pnpm check` vert (**298 Vitest / 67 fichiers**, **633 Rust
  passés / 24 ignorés**, **38 E2E / 11 fichiers**, axe 0) ; tests ciblés
  `SettingsImages` et `GalleryView` verts.
- Assets : `glm-desktop-2.15.3-1-x86_64.pkg.tar.zst` (20 660 579 octets,
  SHA256 `3f52351a47a51cd3754e7803e21072296ce9e7d819d3cc99e666bc9baebcad0a`) ;
  `GLM-Desktop_2.15.3_amd64.AppImage` (119 065 080 octets, SHA256
  `d8517c981f94e15204da0aaf149bbc6a27f3679de72fcd816860df6039c1ec1a`) ;
  signatures GPG/Minisign vérifiées (`GLM_STARTUP_MS=1099`).
- Publication : commit `91f92f4`, tag signé GPG `v2.15.3`, release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.3` (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.15.3-1`, `glm --version` = `glm 2.15.3`, `glm doctor` OK ; démarrage
  installé sur base isolée `GLM_STARTUP_MS=506` (RSS 619 Mio, PSS 325 Mio).
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de
  release, logs, `target/`, `node_modules/`, `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`,
  `pkg/`, `src/`, paquet local et fichiers temporaires supprimés ; arbre git
  propre.

# État de session — 2026-12-18 — Release 2.15.2 (refonte Galerie + provider/modèle)

## Correctif 2.15.2 et refonte de la Galerie

- Cause : la Galerie n'exposait qu'un filtre Provider (sans choix du provider de
  génération ni du modèle) ; le modèle restait donc `google/gemini-nano-banana-3`
  et il était impossible de changer de provider depuis la page. Le style des
  ajouts T9 ne suivait pas les tokens Graphite Aurora de l'application.
- Correctif fonctionnel : hook `useImageGenerationConfig` (chargement
  `get_settings` + `list_providers`, détection `images_models` triée avec
  statut/erreur/actualisation, sélection provider, compte cloud, case « Cloud
  autorisé », modèle, persistance attendue avant `images_generate`) ; Galerie
  dotée d'un studio complet Format / Provider / Modèle / Compte cloud ; filtre
  d'images renommé « Filtrer par provider » et complet ; Réglages Images avec
  modèles triés, valeur contrôlée et présélection cloud automatique.
- Refonte visuelle : CSS Galerie réécrit avec les tokens du thème (violet/teal,
  surfaces, rayons, animations), studio unifié, sélecteur de format avec badge
  de ratio, cartes/badges/jobs/états vides restylés, modales Détail et Décliner
  alignées sur les classes de modales communes (thèmes clair/sombre/OLED).
- Vérifications : `pnpm check` vert (**298 Vitest / 67 fichiers**, **633 Rust
  passés / 24 ignorés**, **38 E2E / 11 fichiers**, axe 0, clippy
  `-D warnings`) ; e2e `gallery.spec.ts` couvre le choix OpenRouter → Seedream ;
  capture visuelle contrôlée.
- Assets : `glm-desktop-2.15.2-1-x86_64.pkg.tar.zst` (20 667 946 octets,
  SHA256 `1f5b1fdc2482208db59805b0a1aaea6c3198cb104cd21095a164d83763ba7f90`) ;
  `GLM-Desktop_2.15.2_amd64.AppImage` (119 069 176 octets, SHA256
  `7ddb40c4f9dcb3902e21c0a98b3cfb987da4d130efce6a221024a84455c2a08b`) ;
  signatures GPG/Minisign et `SHA256SUMS` vérifiées (`GLM_STARTUP_MS=1107`).
- Publication : commit `5249e5e`, tag signé GPG `v2.15.2`, release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.2` (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.15.2-1`, `glm --version` = `glm 2.15.2`, `glm doctor` OK ; base réelle
  en schéma v32 ; démarrage installé sur base isolée `GLM_STARTUP_MS=510`
  (RSS 618 Mio, PSS 324 Mio).
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de
  release, logs, `target/`, `node_modules/`, `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`,
  `pkg/`, `src/`, paquet local et fichiers temporaires supprimés ; arbre git
  propre.

# État de session — 2026-12-18 — Release 2.15.1 (sélection des modèles)

## Correctif 2.15.1 et installation

- Cause : le champ « Modèle / checkpoint » utilisait un `<input list>` +
  `<datalist>`, invisible sous WebKitGTK malgré 69 modèles détectés ; le
  filtre Provider de la Galerie n'affichait que les providers présents dans
  les images (donc seulement « Tous » sur une galerie vide).
- Correctif : liste déroulante native `<select>` des modèles détectés par
  `images_models` (avec fallback saisie manuelle uniquement si aucun modèle,
  bouton Actualiser conservé) ; filtre Provider de la Galerie affichant tous
  les providers génératifs connus même sans image ; tests Vitest et i18n
  fr/en mis à jour.
- Vérifications : `pnpm check` vert (**297 Vitest / 67 fichiers**, **633 Rust
  passés / 24 ignorés**, **38 E2E / 11 fichiers**, axe-core 0, clippy
  `-D warnings`) ; tests ciblés sélection de modèle et filtre providers
  verts.
- Assets : `glm-desktop-2.15.1-1-x86_64.pkg.tar.zst` (20 656 244 octets,
  SHA256 `084197b100984556e50e30400d15eae39c3da71870b58f0b902e03e17aa50a9a`) ;
  `GLM-Desktop_2.15.1_amd64.AppImage` (119 060 984 octets, SHA256
  `c11210990248c4eaa439ff815ca1affc88ef9aeabd353971e71163309e084af7`) ;
  signatures GPG/Minisign et `SHA256SUMS` vérifiées (`GLM_STARTUP_MS=1117`).
- Publication : commit `6e59bca`, tag signé GPG `v2.15.1`, release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.1` (7 assets).
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.15.1-1`, `glm --version` = `glm 2.15.1`, `glm doctor` OK ; base réelle
  en schéma v32 (sauvegardes pré-migration v31 présentes) ; démarrage installé
  sur base isolée `GLM_STARTUP_MS=493` (RSS 620 Mio, PSS 325 Mio).
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de
  release, logs, `target/`, `node_modules/`, `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`,
  `pkg/`, `src/`, paquet local et fichiers temporaires supprimés ; arbre git
  propre.

# État de session — 2026-12-18 — Release 2.15.0

## T10 — Release 2.15.0 et installation locale

- Bump 2.15.0 : `Cargo.toml`, `Cargo.lock` (14 crates internes),
  `package.json`, `apps/desktop/package.json`,
  `apps/desktop/src-tauri/tauri.conf.json`, `PKGBUILD`, `README.md`,
  `packaging/README.md`, `docs/RELEASE.md`, `docs/CHANGELOG.md`,
  `docs/PERFORMANCE.md`.
- Vérifications : `pnpm check` vert (**296 Vitest / 67 fichiers**, **633 Rust
  passés / 24 ignorés**, **38 E2E / 11 fichiers**, axe-core 0, clippy
  `-D warnings`) ; audits `pnpm audit --prod --audit-level=high` OK,
  `cargo audit` aucune vulnérabilité (2 avertissements `unmaintained` :
  `chrono`, `ttf-parser`), `cargo deny check` vert.
- Assets construits, signés et vérifiés :
  - `glm-desktop-2.15.0-1-x86_64.pkg.tar.zst` — 20 657 837 octets, SHA256
    `8654d55937241e665f4e9214c0497adfecaa5f0b3c8f71372bf7bac02bc9ec5d` ;
    signatures GPG et Minisign (`7FB346E3F413B8C1`) ;
  - `GLM-Desktop_2.15.0_amd64.AppImage` — 119 056 888 octets, SHA256
    `78b2ad56e4ac480b3bba8f7b04c048243be65ab95abf42e2a24feb9bcd879af2` ;
    lancée sur base isolée (`GLM_STARTUP_MS=1155`).
- Publication : commit `806f289`, tag signé GPG `v2.15.0`, release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.15.0` avec les
  7 assets.
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.15.0-1`, `glm --version` = `glm 2.15.0`, `glm doctor` OK ; base réelle
  migrée v31 → v32 avec sauvegarde pré-migration ; démarrage installé sur base
  isolée `GLM_STARTUP_MS=541` (RSS 585 Mio, PSS 298 Mio).
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de
  release et notes temporaires, logs, `target/`, `node_modules/`,
  `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`, `pkg/`,
  `src/`, paquet local et fichiers temporaires supprimés ; arbre git propre.

# État de session — 2026-12-18 — Galerie réseaux sociaux (v2.15.0 T9.1→T9.6)

## Série T9 — Galerie → studio réseaux sociaux

- **T9.1** (`ac11caa`) : catalogue unique 24 presets
  (`apps/desktop/src/lib/socialPresets.json`) + helpers TS et i18n fr/en,
  zones sûres, stratégies par défaut, bornes Personnalisé 128–4096 px.
- **T9.2** (`2049575`) : store Zustand Galerie persisté (preset, 3 favoris
  récents, dimensions personnalisées, ancrage, enrichissement, guides,
  export, déclinaison), sélecteur groupé/recherchable avec aperçu au ratio,
  tests store et accessibilité corrigée (`label-content-name-mismatch`,
  contraste de l'aperçu).
- **T9.3** (`f70bbba`) : schéma SQLite **v32** (métadonnées sociales images +
  tables jobs), recadrage couverture exact avec ancrage et garde-fou
  upscale 110 %, enrichissement prompt via provider courant, commande
  `images_generate` enrichie, métadonnées affichées dans le détail.
- **T9.4** (`c296c87`) : file de déclinaison multi-réseaux en arrière-plan
  (`image_jobs`/`image_job_items`), progression, annulation globale, reprise
  silencieuse des jobs `interrupted`, stratégies dérivation/régénération,
  UI de sélection, panneau de progression, résultats groupés, Vitest file
  client + Rust provider mocké (2 dérivées + 1 régénérée).
- **T9.5** (`cb70d7a`) : overlay zones sûres aperçu/visionneuse, export
  PNG/JPEG qualité réglable, guides optionnels, nommage
  `<plateforme>-<preset>-<slug>.<ext>`, export ZIP d'une déclinaison, tests
  Rust overlay/ZIP et Vitest nommage.
- **T9.6** : outil `generate_image` avec `preset` (dimensions exactes,
  métadonnées), note `youtube-thumbnail` → `youtube_set_thumbnail` dans
  `video-producer`, e2e Playwright `gallery.spec.ts` (preset, génération
  mockée, déclinaison 2 presets, exports PNG/ZIP, axe), README + CHANGELOG
  `[Unreleased]`. Aucun bump de version, aucune release, aucune nouvelle
  dépendance (crates `image` et `zip` déjà présentes).

## Vérifications

- `pnpm check` vert : **296 tests Vitest / 67 fichiers**, **633 tests Rust
  passés / 24 ignorés**, **38 tests E2E / 11 fichiers**, axe-core
  **0 violation** (Galerie remplie + modale de déclinaison + 14 vues),
  `cargo fmt --check`, clippy `--workspace --all-targets -D warnings`.
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, logs de check,
  `target/`, `node_modules/`, `apps/desktop/{dist,node_modules,e2e-artifacts,src-tauri/gen}`,
  `pkg/`, `src/`, caches pnpm/Tauri et fichiers temporaires supprimés ;
  arbre git propre. Base réelle migrée en v32 au prochain lancement (sauvegarde
  pré-migration automatique) ; paquet installé toujours `2.14.1-1`.

# État de session — 2026-12-17 — Release 2.14.1

## T10 — Correction complète du système d'images (providers, modèles, OpenRouter)

- Cause : seuls ComfyUI/A1111/OpenAI/Gemini étaient proposés ; aucun n'était
  disponible sur la machine (pas de ComfyUI/A1111, pas de clé OpenAI/Gemini),
  alors que le provider OpenRouter configuré possède une clé et des modèles
  d'image. Le champ modèle était un texte libre sans découverte.
- Ajouts : provider cloud opt-in **OpenRouter** (`POST /api/v1/images`,
  modèles `GET /api/v1/images/models`, défaut
  `google/gemini-nano-banana-3`, payload adapté aux capacités du modèle) ;
  commande Tauri `images_models` ; sélection dynamique des modèles dans
  Réglages → Images (bouton Actualiser, compteur, erreurs explicites) pour
  ComfyUI (checkpoints), A1111, OpenAI, Gemini/Imagen et OpenRouter ; sélection
  fiable du provider OpenRouter (et non DeepSeek/le premier
  OpenAI-compatible) ; filtre des providers compatibles avec clé ; conversion
  PNG des réponses JPEG/WebP/GIF (`crate image`) ; libellé/filtre galerie
  `openrouter`.
- Vérifications : `pnpm check` vert (**279 Vitest / 63 fichiers**, **623 Rust
  passés / 24 ignorés**, 37 E2E, axe 0, clippy `-D warnings`) ; test réel
  OpenRouter (69 modèles listés, génération 1024×1024 convertie PNG) ;
  `makepkg -f --nodeps` OK ; AppImage signée.
- Assets : `glm-desktop-2.14.1-1-x86_64.pkg.tar.zst` (20 463 857 o, SHA256
  `3e31c6a4f8f3bc2a105de8d6147eb2a4eb228bf2671256f7d68dda14a214ff65`) ;
  `GLM-Desktop_2.14.1_amd64.AppImage` (118 901 240 o, SHA256
  `1a251668e3c9a6e04678cf08832350d106af0faa68bd36f8e7e4ea61b025b7ec`) ;
  signatures GPG/Minisign et `SHA256SUMS` vérifiées (`GLM_STARTUP_MS=580`).
- Publication : commit `4ffac49`, tag signé GPG `v2.14.1`, release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.14.1` avec les
  7 assets.
- Installation locale : `pkexec pacman -U` OK, `pacman -Q glm-desktop` =
  `2.14.1-1`, `glm --version` = `glm 2.14.1`, `glm doctor` OK ; configuration
  réelle basculée sur OpenRouter (`images.provider=openrouter`,
  `images.providerId=openrouter`, `images.model=google/gemini-nano-banana-3`,
  `images.cloudEnabled=true`, 1024×1024) ; démarrage installé sur base isolée
  `GLM_STARTUP_MS=479`.
- Nettoyage : toolchain temporaire, répertoire de release, artefacts de
  validation, `target/`, `node_modules/`, `pkg/`, `src/`, caches pnpm/Tauri et
  fichiers temporaires supprimés ; arbre git propre.

# État de session — 2026-12-17 — Release 2.14.0

## T9 — Release 2.14.0 et installation locale

- Bump 2.14.0 : `Cargo.toml`, `Cargo.lock` (14 crates internes),
  `package.json`, `apps/desktop/package.json`,
  `apps/desktop/src-tauri/tauri.conf.json`, `PKGBUILD` (`depends` ajoute
  `ffmpeg` et `librsvg`), `README.md`, `packaging/README.md`,
  `docs/RELEASE.md`, `docs/CHANGELOG.md`.
- Vérifications : `pnpm check` vert (278 Vitest / 63 fichiers, 618 Rust
  passés / 24 ignorés, 37 E2E, axe 0, clippy `-D warnings`) ; audits
  `pnpm audit --prod --audit-level=high` OK, `cargo audit` aucune
  vulnérabilité (2 avertissements `unmaintained` : `chrono`, `ttf-parser`),
  `cargo deny check` vert (advisories, bans, licenses, sources).
- Assets construits, signés et vérifiés :
  - `glm-desktop-2.14.0-1-x86_64.pkg.tar.zst` — 20 021 476 o, SHA256
    `ea7a024cc125eac899e73ea2965d4e96e8ff4929b92eed79016f97e9ea50e52a` ;
    signatures GPG (`46FCE34AF0175C79A90B3D75821961D28AC97C4C`) et Minisign
    (`7FB346E3F413B8C1`, alg ED/blake2b vérifiée avec la clé embarquée) ;
  - `GLM-Desktop_2.14.0_amd64.AppImage` — 118 499 832 o, SHA256
    `377b37907dec2eda9dee10ba3cc30ba90be7cb5732fed18a7dcfe34ab3c6ac2f` ;
    lancée sur base isolée : `GLM_STARTUP_MS=545` ;
  - `SHA256SUMS` et signatures `.asc` vérifiées.
- Installation locale : `pkexec pacman -U glm-desktop-2.14.0-1-x86_64.pkg.tar.zst`
  OK ; `pacman -Q glm-desktop` = `2.14.0-1` ; `glm --version` = `glm 2.14.0` ;
  `glm doctor` OK (`GLM Desktop 2.14.0`, YouTube Action Azero connecté
  credentials ✓, Studio ffmpeg/rsvg/TTS Piper, schéma SQLite v31, diagnostic
  OK) ; `glm youtube status` OK (jeton expiré renouvelable) ;
  `glm plugins list` affiche `plugin-hello` ; démarrage installé sur base
  isolée : `GLM_STARTUP_MS=494`.
- Publication : commit `586cb4a`, tag signé GPG `v2.14.0`
  (`623386a`), release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.14.0` avec les
  7 assets (notes générées depuis `[2.14.0]` du CHANGELOG, sans
  `SESSION_STATE.md`).
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de
  release temporaire, captures et logs temporaires, caches Tauri/pnpm,
  `target/`, `node_modules/`, `pkg/`, `src/`, `apps/desktop/dist/`,
  `apps/desktop/e2e-artifacts/` et `apps/desktop/src-tauri/gen/` supprimés ;
  arbre git propre.

## Session v2.14.0 (T8.1–T8.11) — capacités agent YouTube & Studio vidéo, zéro UI

Exécution complète du prompt `v2.14.0` (Phases A à D) sur la base `v2.13.0`,
sans bump de version, sans aucune modification sous `apps/desktop/src/`
(vérifié par `git diff v2.13.0 --stat`) et sans nouvelle clé i18n.

### T8.1 — Crate `glm-youtube` (`1cb47fa`)

- Client Data API v3/Analytics v2 : `channels.list(mine=true)`, `videos.list`,
  `search.list`, `videos.update`, `thumbnails.set`, playlists, commentaires,
  modération, Analytics `reports.query`, sous-titres.
- Upload resumable en chunks 8 Mio (`Content-Range`, pause/reprise via URL
  `location`, `sync_upload_offset`, `resume_video_upload`), retry 429/5xx avec
  `Retry-After` et rafraîchissement du jeton sur 401.
- Quota local : coûts officiels, `videos.insert` 1600 u + bucket 100 appels/j,
  `search.list` 100 u + bucket 100 appels/j, 10 000 u/j, reset à minuit PT
  (heure d'été Pacifique calculée), avertissement à 80 %, refus au-delà,
  limites `youtube.quota.*`.
- Tests wiremock : upload pause/reprise, refresh de jeton, retry 429, quota
  exact par méthode, dates PT.

### T8.3 — Migration SQLite v31 (`e7628bc`)

- `SCHEMA_VERSION = 31`, migration idempotente avec sauvegarde pré-migration :
  `youtube_accounts`, `youtube_quota_usage`, `studio_jobs`, `studio_assets`.
- Méthodes CRUD (comptes non secrets, quota, jobs, assets, marquage
  `running` → `interrupted`) ; fixture legacy v24 attend désormais v31.

### T8.2 — OAuth2 Desktop et CLI (`29af402`)

- Flux loopback `127.0.0.1:<port>` + PKCE S256, URL d'autorisation avec
  `access_type=offline` et `prompt=consent`, scopes `youtube.upload`,
  `youtube.force-ssl`, `yt-analytics.readonly` (aucun scope monétaire).
- Client OAuth, refresh token et access token stockés uniquement dans le
  Secret Service (`youtube/oauth-client`, `youtube/refresh-token`,
  `youtube/access-token`), métadonnées non secrètes seules en SQLite
  (test : aucun secret dans les octets de la base).
- `glm youtube login --client <json>|status|logout` ; statut sans connexion
  → procédure Google Cloud complète ; `glm doctor` ajoute lignes YouTube
  (credentials/token/expiration) et Studio (ffmpeg/rsvg/TTS).

### T8.4 — Serveur MCP `glm-youtube` (`018850f`)

- `glm mcp serve-youtube`, protocole 2025-06-18, 15 outils : channel info,
  list videos, search, upload non bloquant (`upload_id` + statut), update,
  thumbnail, playlists, commentaires + modération + suppression, analytics,
  captions.
- Garde publication : défaut `private`, `public`/`publish_at` refusés sans
  `confirmed_by_user=true` (message explicite), `notify_subscribers=false`.
- Enregistré activé par défaut (`glm-youtube`) dans `mcp_servers` via
  `seed_mcp_defaults` ; test de conformité avec `glm-mcp::McpClient`.

### T8.5 — Compétence `youtube-manager` (`54f8ce4`)

- SKILL.md builtin (connexion, métadonnées SEO, publication pas-à-pas,
  planification RFC 3339, playlists, commentaires, rapport hebdo Analytics,
  tableau des coûts, erreurs `quotaExceeded`/`invalid_grant`) ; test registre
  + sections obligatoires. Total builtin intermédiaire : 25.

### T8.6 — Crate `glm-studio` (`f310018`)

- Storyboard strict (`deny_unknown_fields`, erreurs listées), slides SVG
  1920×1080 rendues par `rsvg-convert`, miniature 1280×720, pipeline ffmpeg
  (zoompan, `xfade`, burn-in SRT, mixage voix + musique fournie avec
  `sidechaincompress`, H.264/AAC `+faststart`), contrôle `ffprobe`.
- Jobs tokio persistés dans `studio_jobs`/`studio_assets`, progression,
  annulation, reprise `interrupted`, relance ; sortie par défaut
  `~/Videos/glm-studio/<slug>/` ; `docs/STORYBOARD.md` + exemple canonique
  `docs/examples/storyboard-demo.json` validé par test.
- Tests : storyboard invalide (liste), rendu réel court (~3 s) vérifié
  ffprobe, job interrompu relançable, annulation.

### T8.7 — Voix off et sous-titres (`a7058e8`)

- Détection Piper (stack voix locale, export WAV) puis `edge-tts` optionnel,
  `MockTts` pour tests ; un audio par scène, durée mesurée ffprobe, timeline
  recalée sur l'audio, SRT global calé sur les durées mesurées ; `glm doctor`
  affiche le moteur TTS actif.
- Tests : narration → audio mock → durées ffprobe → offsets SRT ; synthèse
  réelle Piper conditionnelle (ignorée si absent).

### T8.8 — Serveur MCP `glm-studio` et compétence `video-producer` (`3df69ca`)

- `glm mcp serve-studio`, 5 outils non bloquants : `studio_create_video`,
  `studio_job_status` (statut + assets + `relaunchable`, images d'outil
  miniature + 3 frames quand `done`), `studio_list_jobs`,
  `studio_cancel_job`, `studio_render_thumbnail` ; enregistré activé par
  défaut (`glm-studio`).
- Compétence builtin `video-producer` (cadrage groupé, script 8–12 s/scène
  ≤35 mots, storyboard conforme, visuels, suivi, contrôle qualité, publication
  privée via `youtube-manager`) ; total builtin : 26. Test de conformité MCP
  client et test réel MCP Studio conditionnel.

### T8.9 — Plugins de capacité (`ef6ae72`)

- Crate `glm-plugins` : manifeste `plugin.json` strict, permissions connues
  mappées vers les scopes d'approbation, validation skills/MCP/bin/collisions
  (nom, skill intégrée ou existante, serveur MCP), aucun code exécuté au
  chargement, `bin/` injecté dans `PATH` des serveurs MCP, skills enregistrés
  avec frontmatter `plugin: <nom>` (champ `plugin` ajouté au `Skill` Rust).
- CLI `glm plugins list|check|install|remove`, chargement au démarrage Tauri,
  `docs/PLUGIN_GUIDE.md`, exemple fonctionnel `examples/plugin-hello`
  (compétence + serveur MCP Python `hello_world` testé via `McpClient`).
- Tests : manifeste invalide, permission inconnue, skill/MCP manquant,
  collisions, installation/désinstallation, CLI list/check/install/remove.

### T8.10 — Validation réelle de bout en bout

Validation réelle exécutée sur la chaîne **Action Azero**
(`UCB1KwxJRQqfqDFsRk6I75Jg`) avec le client OAuth Desktop fourni par
l'utilisateur (jamais affiché ; importé dans le Secret Service) :

1. **Connexion réelle : OK**. `glm youtube login --client <fichier.json>` a
   ouvert le consentement Google (compte Action Azero) puis le callback
   loopback :
   ```text
   YouTube connecté : Action Azero (UCB1KwxJRQqfqDFsRk6I75Jg)
   Jeton valide jusqu'au 17/12/2026 18:20.
   ```
   `glm youtube status` : chaîne, scopes `yt-analytics.readonly`,
   `youtube.force-ssl`, `youtube.upload`, client OAuth ✓, refresh token ✓,
   jeton valide. `glm doctor` :
   ```text
   YouTube     ✓ Action Azero · credentials ✓ · token valide jusqu'au 17/12/2026 18:20
   Studio      ✓ ffmpeg ✓ · rsvg-convert ✓ · TTS Piper (fr_FR-siwis-medium)
   Diagnostic OK.
   ```
2. **Publication en chat (privée) : OK**. Vidéo de test réelle produite par
   le Studio via MCP (`studio_create_video`, job
   `a4f5b7c4-1381-4032-9ef7-e08d5aefb71e`, 2 scènes Piper, 12,14 s, MP4
   1920×1080 + miniature). Upload via `youtube_upload_video` non bloquant :
   `upload_id=37aae357-60ba-4604-9697-22312e80021d`, progression 0 → 100 %,
   puis `status=done`, `videoId=RjgXZ0uaKXU`, `https://youtu.be/RjgXZ0uaKXU`,
   titre « Test GLM Desktop — Studio vidéo (privé) », description structurée
   avec chapitres 00:00/00:05, tags et catégorie 28. Vérifié `privacyStatus:
   private` via `videos.list` et dans YouTube Studio (page Détails de la
   vidéo). Aucune publication publique.
3. **Miniature + playlist : OK**. `youtube_set_thumbnail(RjgXZ0uaKXU,
   thumbnail.png)` → `thumbnailSetResponse` (maxres 1280×720).
   `youtube_playlist_create` → playlist privée `PLUTjgMeWJmn8` « GLM Desktop —
   tests privés » ; `youtube_playlist_add` → item
   `UExVVGpnTWVXSm1uOC41NkI0NEY2RDEwNTU3Q0M2` ; vérifié par `playlistItems` :
   1 élément `RjgXZ0uaKXU` dans `PLUTjgMeWJmn8`.
4. **Planification : OK**. `youtube_update_video` avec `publish_at` RFC 3339
   `2026-12-18T10:00:00Z` et `confirmed_by_user=true` → réponse
   `privacyStatus=private`, `publishAt=2026-12-18T10:00:00Z`. Remise en privé
   immédiate via `youtube_update_video(privacy_status=private)` puis
   vérification `videos.list` : `privacyStatus=private`, `publishAt=None`.
5. **Commentaires : bloqué par restriction réelle du compte**. Le test
   `youtube_list_comments(RjgXZ0uaKXU)` renvoie `403 commentsDisabled` sur la
   vidéo privée ; dans YouTube Studio, la zone de commentaire affiche « Ce
   compte n'est pas autorisé à créer des commentaires » (vérification du
   compte/téléphone requise par YouTube). L'API `comments.insert` refuse par
   ailleurs la création d'un commentaire racine (`400 parentIdMissing`, seules
   les réponses sont supportées). Correctif livré : ajout de l'outil
   `youtube_delete_comment` (`comments.delete`, 50 u) et retrait de l'outil
   top-level non supporté ; `youtube_reply_comment`,
   `youtube_moderate_comment` et `youtube_delete_comment` restent couverts
   par les tests mockés. Le nettoyage réel d'un commentaire de test reste à
   refaire quand le compte sera autorisé à commenter.
6. **Analytics réel : OK**. `youtube_analytics_report` sur 28 jours
   (`2026-11-20` → `2026-12-17`, `ids=channel==MINE`,
   `metrics=views,estimatedMinutesWatched,subscribersGained,subscribersLost`,
   `dimensions=day`) → HTTP 200, `columnHeaders` conformes, `rows: []`
   (chaîne récente, vidéo de test privée sans données analysées). La variante
   `dimensions=video` avec ces métriques renvoie `400 badRequest` (combinaison
   non supportée par l'API Analytics).
7. **Vidéo de présentation réelle : OK**. Rendu Piper réel 7 scènes
   (`fr_FR-siwis-medium`, 174 mots, sujet « GLM Desktop : assistant local
   pour vos idées »), job `97dd228d-45d4-40d3-b5cb-28ac99c09fca` :
   ```text
   final: done output: /tmp/opencode/t8-10-final/video.mp4 images: 4
   streams: h264 1920x1080, aac
   duration: 67.065986 s (cible 60–90 s)
   video.mp4 5,8 Mo · thumbnail.png 43 Ko · subtitles.srt 7 entrées
   ```
   Contrôle visuel des 3 frames + miniature : premier rendu à 57,87 s avec
   sous-titres libass surdimensionnés, footer chevauché et miniature avec
   sous-titre redondant → correctifs : narration étendue (66–67 s), style
   libass `FontSize=9, Outline=1.2, MarginV=24, MarginL/R=60`, retour SRT à
   74 caractères, miniature sans sous-titre redondant, cache des frames par
   job (`frames/<job_id>/`). Re-rendu final contrôlé : sous-titres lisibles en
   bas sans masquer les slides, footer visible, split image et citation
   propres, miniature 1280×720 lisible.
8. **Chaîne complète vidéo → miniature → upload privé → playlist →
   rapport : OK** via les seuls serveurs MCP (aucune UI) — vidéo Studio
   12,14 s + miniature, upload privé `RjgXZ0uaKXU`, miniature définie,
   playlist `PLUTjgMeWJmn8`, rapport Analytics 28 jours.
9. **Contrôles transverses** :
   - `git diff v2.13.0 --stat` : aucun fichier sous `apps/desktop/src/`.
   - Base réelle migrée v30 → v31 avec sauvegarde
     `glm-pre-migration-v30-1797523278589.db` (`PRAGMA user_version` = 31).
   - `glm doctor` : `YouTube ✓ Action Azero · credentials ✓ · token valide`,
     `Studio ✓ ffmpeg ✓ · rsvg-convert ✓ · TTS Piper (fr_FR-siwis-medium)`,
     `Diagnostic OK.`
   - `glm plugins list` : `plugin-hello 1.0.0 [exemple]` avec skill
     `hello-skill`, serveur MCP `hello-mcp`, permissions `skills, mcp -> scopes
     skill, mcp`.

### Vérifications T8

- Test T6.1 `semantic_recall_merges_fts_and_vectors_with_rrf_order` stabilisé
  après un échec intermittent révélé par `pnpm check` (vecteur B non colinéaire
  `[0.8, 0.6, 0]`, tri FTS déterministe `bm25, m.rowid`).
- `pnpm check` final **vert** (`EXIT=0`, log complet vérifié) : ESLint strict
  + Prettier 0 erreur, typecheck, **278 tests Vitest / 63 fichiers**,
  `cargo fmt --all -- --check`, clippy `--workspace --all-targets -D warnings`,
  **618 tests Rust passés / 24 ignorés**, **37 tests E2E**, axe-core
  **0 violation** sur les 14 vues.
- Aucun secret en clair (tests, fixtures, logs, SESSION_STATE) ; tokens
  OAuth uniquement dans le Secret Service ; SQL paramétré ; thiserror ; aucun
  `.unwrap()` en production (vérifié par grep sur les nouvelles crates).
- `grep -rn "TODO\|FIXME"` propre sur les fichiers nouveaux ; migration v31
  idempotente + fixture legacy v24 → v31 verte ; approbations et liste noire
  inchangées pour les nouveaux outils MCP ; `git diff v2.13.0 --stat --
  apps/desktop/src/` vide.
- Nettoyage final : toolchain temporaire `/tmp/opencode/glm-tools`, base et
  artefacts de validation temporaires, `target/`, `node_modules/`, caches
  pnpm/Tauri supprimés après vérification.

## Session v2.13.0 (T6.1–T6.8) — schéma SQLite v30

Exécution complète du prompt `v2.13.0` (Phase A T6.1–T6.4 puis Phase B
T6.5–T6.8). La release 2.13.0 et l'installation locale sont décrites en
session T7 ci-dessous.

### T6.1 — Mémoire utilisateur vectorielle (`de6799c`)

- Migration SQLite **v30** idempotente (`SCHEMA_VERSION = 30`) : colonnes
  `embedding`/`embed_model` sur `user_memories`, index FTS5
  `user_memories_fts` avec triggers et `rebuild`, sauvegarde pré-migration
  conservée.
- Embeddings des souvenirs calculés en arrière-plan au `save_memory`
  (commandes, outil agent, extraction automatique) via le backend réel
  Ollama → OpenAI-compatible → repli local, cache scopé provider/modèle ;
  rattrapage au démarrage et lors d'un changement de modèle d'embeddings.
- Rappel hybride : top-k FTS5 fusionnés en RRF avec le cosinus des vecteurs
  (seuil configurable `memory.semanticThreshold`, défaut 0,35), repli
  prioritaire si aucune correspondance ; réglage `memory.semanticRecall`
  (activé par défaut ; désactivé = zéro injection), chips des souvenirs
  injectés au-dessus du composer ouvrant `UserMemoryPanel` ; ligne
  `Mémoire x/y souvenir(s) indexé(s)` dans `glm doctor`.
- Tests : paraphrase sans mot commun avec backend HTTP factice, ordre RRF,
  seuil, toggle désactivé = zéro injection, migration/FTS, i18n fr/en.

### T6.2 — Défense anti prompt-injection (`06a739d`)

- Module `crates/glm-tools/src/injection.rs` : heuristiques fr/en
  (ignore-instructions, impératifs d'outils, outils sensibles, exfiltration
  URL/e-mail + secrets, syntaxe d'appel d'outil, accès secrets), score de
  sévérité et extrait ; **23 échantillons** testés + faux positifs README et
  article de blog ; contenu original jamais altéré.
- Encapsulation « contenu non fiable » + préambule pour `web_fetch`,
  `rag_search`, pièces jointes, passages RAG, rapports de sous-agents ;
  marquage persistant des `tool_calls` (`injection_severity`,
  `injection_excerpt`, migration v30).
- UI : bannière repliable « Contenu suspect » (sévérité + extrait) sur le
  message, badge sur le `tool_call`, réglage `security.injectionPolicy`
  `log` (défaut) / `strict` (approbation explicite forcée pour le prochain
  outil d'écriture, y compris dans les sous-agents).
- Tests Rust : détection, marquage, politique stricte, wrap ; test Vitest
  de la bannière.

### T6.3 — Adaptateurs : routage complet + sonde (`4fc3cda`, `0cae210`)

- 23 adaptateurs intégrés (Amazon Q retiré honnêtement, alias documenté vers
  Kiro), **tous routables** : nouveaux modes Crush, Droid, Plandex, Pi,
  OpenClaw, Cline, Vibe, Antigravity et bindings env Amp/Cursor/Kiro ;
  fichiers générés en 0600, clé uniquement en env, jamais dans les fichiers.
- `glm doctor agents [--deep]` : sonde réelle dans un dossier temporaire
  (`.glm-probe` = OK, sortie OK, timeout 60 s), capture de la forme
  `plain/json/ndjson`, statut persistant `fleet.agentProbe.<id>`, sortie
  assainie sans secret ; retry ETXTBSY transitoire.
- `AgentGallery.tsx` : badges Routable / Validé (sonde) / Non testé (et
  sonde échouée) + filtre de statut ; `docs/ADAPTERS.md` généré depuis le
  registre avec test de non-dérive.
- Tests : 3 faux binaires NDJSON, échec sans fuite de secret, compteurs du
  registre (23/23/7), bindings privés sans secret.

### T6.4 — Coûts et budgets mensuels (`1ec748c`)

- Agrégats SQL 30 jours jour × provider × modèle pour chat (`messages`),
  flotte (`agent_runs.cost_usd` v30, coût extrait des NDJSON) et sous-agents
  (`subagent_runs.cost_usd` + provider/modèle v30) ; commande
  `cost_report`, total du mois courant dans `glm doctor`.
- Vue « Coûts » : cartes total 30 j / chat / flotte / sous-agents / mois,
  barres Chart.js par jour, tableau par provider/modèle, budgets mensuels ;
  budget mensuel par provider dans Réglages → Modèles & Providers ;
  bannière Topbar persistante + toast à >80 % et au dépassement via
  `cost://update`.
- Tests Rust d'agrégation sur données seedées (frontières de jour,
  providers multiples, frontière de fenêtre, niveaux de budget), tests
  Vitest du store de coûts.

### T6.5 — Replan adaptatif de mission (`8d33c4e`)

- Après échec d'une tâche ayant des dépendantes : **un seul** appel de
  replan au provider courant avec résumés des tâches réussies et erreur,
  sous-DAG des tâches restantes uniquement (ids nouveaux, dépendances
  internes validées) ; max 1 replan par mission.
- Réglage `fleet.autoReplan` (défaut activé) ; remplacement des tâches en
  attente, persistance `fleet_replans`, événement `fleet://replan`, badge
  « Replanifié » + historique repliable dans FleetView.
- Tests provider fake : échec en milieu de DAG → replan ajusté → mission
  terminée, replan désactivé = propagation d'échec sans appel provider,
  fallback broadcast préservé.

### T6.6 — Revue LLM avant merge de flotte (`5bab87c`)

- Revue structurée JSON (constats `blocking`/`non_blocking`, fichier, ligne,
  justification) via le provider courant après `propose_merge`, persistée
  sur la proposition ; section repliable dans `MergeDialog.tsx` ; revue
  toujours **fail-open** et jamais bloquante pour l'application.
- Tests provider fake (constats affichés) + fail-open (JSON invalide,
  provider en erreur, provider absent), test Vitest de la modale.

### T6.7 — Fiabilité par adaptateur (`b7a4107`)

- Agrégats SQL par agent sur `agent_runs` (taux de succès, durée moyenne,
  coût, 30 jours) + commande `agent_reliability` ; mini-stats sur les cartes
  `AgentGallery` ; chip « Recommandé : agent (x % sur n runs) » dans la
  mission uniquement si ≥ 5 runs d'historique.
- Tests Rust d'agrégation (frontière de fenêtre, statuts, durée/coût) et
  tests Vitest cartes + chip.

### T6.8 — Auto-RAG en conversation (`5c51428`)

- Réglage `documents.autoRag` (désactivé par défaut) + seuil
  `documents.autoRagThreshold` (défaut 0,010) ; recherche hybride
  silencieuse top-3 à chaque message, bloc contexte encapsulé non fiable,
  sources persistées (`message_rag_sources` v30) et affichées sous la
  réponse (titre, page/section, chunk, clic ouvre le fichier).
- Toggle dans Réglages → Documents et icône rapide dans le Composer ;
  désactivé = comportement strictement inchangé (aucune recherche).
- Tests Rust (désactivé par défaut, activation, seuil, top-3, sources),
  Vitest (affichage des sources, icône du composer).

### Vérifications finales

- `pnpm check` vert : ESLint strict + Prettier 0 erreur, **278 tests
  Vitest / 63 fichiers**, `cargo fmt --check`, clippy `-D warnings`, Rust
  **550 passés / 24 ignorés**, **37 tests E2E**, axe-core **0 violation**
  sur les 14 vues auditées (dont Coûts).
- Migration v30 idempotente avec sauvegarde pré-migration ; test de
  restauration du fixture legacy v24 toujours vert (`schema_version = 30`).
- Aucun secret en clair dans tests/logs/fixtures ; parité i18n fr/en
  vérifiée ; la version 2.13.0 est appliquée en session T7.
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, `target/`,
  `node_modules/` et caches supprimés après vérification.

## T7 — Release 2.13.0 et installation locale

- Bump version 2.13.0 : `Cargo.toml`, `Cargo.lock` (11 crates internes),
  `package.json`, `apps/desktop/package.json`,
  `apps/desktop/src-tauri/tauri.conf.json`, `PKGBUILD`, `README.md`,
  `packaging/README.md`, `docs/RELEASE.md`, `docs/CHANGELOG.md`.
- Audits : `pnpm audit --prod --audit-level=high` OK ; `cargo audit` aucune
  vulnérabilité (2 avertissements `unmaintained` sans correctif : `chrono`,
  `ttf-parser`) ; `cargo deny check` vert (advisories, bans, licenses,
  sources).
- Assets construits, signés et vérifiés :
  - `glm-desktop-2.13.0-1-x86_64.pkg.tar.zst` — 19 472 524 o, SHA256
    `e147ea5292da94c81496ec262065289cd27e430eaa7f6d778518c5a11adde7ef` ;
    signatures GPG (`46FCE34AF0175C79A90B3D75821961D28AC97C4C`) et Minisign
    (`7FB346E3F413B8C1`) vérifiées ;
  - `GLM-Desktop_2.13.0_amd64.AppImage` — 118 446 584 o, SHA256
    `a21f5f92aa1dd5eee93b85554248274abb1669cbce3d2ddab879b469eb923dc3` ;
    lancée sur base isolée : `GLM_STARTUP_MS=604` ;
  - `SHA256SUMS` et signatures `.asc` vérifiées.
- Installation locale : `pkexec pacman -U glm-desktop-2.13.0-1-x86_64.pkg.tar.zst`
  OK ; `pacman -Q glm-desktop` = `2.13.0-1` ; `glm --version` = `glm 2.13.0` ;
  `glm doctor` OK (`GLM Desktop 2.13.0`, schéma SQLite v30, 28/28 souvenirs
  indexés vectoriellement, embeddings Ollama `nomic-embed-text`) ; démarrage
  de l'application installée sur base isolée : `GLM_STARTUP_MS=514`.
- Publication : commit `fa38d7c`, tag signé GPG `v2.13.0`
  (`81e3964`), release GitHub
  `https://github.com/actionazero/glm-desktop/releases/tag/v2.13.0` avec les
  7 assets (notes générées depuis `[2.13.0]` du CHANGELOG, sans
  `SESSION_STATE.md`).
- Nettoyage : toolchain temporaire `/tmp/opencode/glm-tools`, répertoire de
  release temporaire, captures et logs temporaires, caches Tauri/pnpm,
  `target/`, `node_modules/`, `pkg/`, `src/`, `apps/desktop/dist/` et
  `apps/desktop/src-tauri/gen/` supprimés ; arbre git propre.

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
