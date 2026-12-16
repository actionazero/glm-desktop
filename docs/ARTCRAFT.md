# Intégration ArtCraft

Intégration native des **17 applications Crafting** de la suite ArtCraft dans
GLM Desktop (v2.10.0–v2.11.0), via leurs interfaces d'automatisation **officielles** :
les serveurs **MCP stdio** fournis par chaque CLI `<app>-cli mcp`. Aucun clic
d'UI simulé, aucun stub : les outils sont découverts dynamiquement et exécutés
par le client MCP existant (`glm-mcp`).

## Installation détectée sur cette machine (16 décembre 2026)

Paquets pacman `ai.storyteller.*` (dépôt local), binaires `/usr/bin/<app>` et
`/usr/bin/<app>-cli`, fichiers `.desktop`
`/usr/share/applications/ai.storyteller.<app>.desktop`. Les 17 apps sont
installées et leur serveur MCP répond hors ligne (`initialize` + `tools/list`).

| App | Version | Binaire CLI / natif | Interface détectée | Outils MCP | Mode d'intégration retenu | Priorité |
|---|---|---|---|---|---|---|
| PhotoCraft | 0.24.6 | `photocraft-cli` / `photocraft` | MCP stdio (headless, racines) | 20 | MCP + lancement/arrêt/logs | 1 |
| VectorCraft | 0.25.3 | `vectorcraft-cli` / `vectorcraft` | MCP stdio (headless, racines) | 34 | MCP + lancement/arrêt/logs | 1 |
| FilmCraft | 0.21.1 | `filmcraft-cli` / `filmcraft` | MCP stdio (headless, cwd confiné) | 17 | MCP + lancement/arrêt/logs | 1 |
| LightCraft | 0.23.0 | `lightcraft-cli` / `lightcraft` | MCP stdio (headless) | 16 | MCP + lancement/arrêt/logs | 1 |
| PdfCraft | 0.23.2 | `pdfcraft-cli` / `pdfcraft` | MCP stdio (headless, racines) | 217 | MCP + lancement/arrêt/logs | 1 |
| EffectCraft | 0.26.0 | `effectcraft-cli` / `effectcraft` | MCP stdio (headless, cwd confiné) | 27 | MCP + lancement/arrêt/logs | 1 |
| AniCraft | 0.3.0 | `anicraft-cli` / `anicraft` | MCP stdio (headless, racines obligatoires) | 5 | MCP + lancement/arrêt/logs | 1 |
| DesignCraft | 0.22.0 | `designcraft-cli` / `designcraft` | MCP stdio (headless, racines) | 26 | MCP + lancement/arrêt/logs | 1 |
| FigCraft | 0.20.0 | `figcraft-cli` / `figcraft` | MCP stdio (headless, racines obligatoires) | 25 | MCP + lancement/arrêt/logs | 1 |
| TextureCraft | 0.7.3 | `texturecraft-cli` / `texturecraft` | MCP stdio (headless, racines obligatoires) | 23 | MCP + lancement/arrêt/logs | 1 |
| MaterialCraft | 0.5.0 | `materialcraft-cli` / `materialcraft` | MCP stdio (headless, racines) | 21 | MCP + lancement/arrêt/logs | 1 |
| SoundCraft | 0.21.0 | `soundcraft-cli` / `soundcraft` | MCP stdio (headless, racines) | 17 | MCP + lancement/arrêt/logs | 1 |
| WordCraft | 0.21.0 | `wordcraft-cli` / `wordcraft` | MCP stdio (headless, racines obligatoires) | 19 | MCP + lancement/arrêt/logs | 1 |
| DeckCraft | 0.20.0 | `deckcraft-cli` / `deckcraft` | MCP stdio (headless, racines) | 25 | MCP + lancement/arrêt/logs | 1 |
| CADCraft | 0.21.0 | `cadcraft-cli` / `cadcraft` | MCP stdio (headless, racines) | 12 | MCP + lancement/arrêt/logs | 1 |
| GridCraft | 0.20.0 | `gridcraft-cli` / `gridcraft` | MCP stdio (headless, cwd confiné) | 22 | MCP + lancement/arrêt/logs | 1 |
| Craft Anything | 0.7.0 | `craft-anything-cli` / `craft-anything` | MCP stdio (headless) | 31 (Essentials ; `--all-tools` disponible) | MCP + lancement/arrêt/logs | 1 |
| ArtCraft Launcher | 0.21.0 | `artcraft-launcher`, `craft-ai-mcp` | Passerelle `craft-ai-mcp` présente, réglage « AI agents » désactivé | — | Non requis : serveurs MCP par app | — |
| ArtCraft Studio | **non détectée** | aucun binaire / paquet / `.desktop` local | non installée (téléchargement Linux officiel disponible, aucun paquet local détecté) | — | **Carte dédiée « non détectée » + guide**, aucun faux outil | 1 (carte) |

### Notes de détection

- Les apps communautaires `SolidCraft` (`io.tangencylabs.solidcraft`), MailCraft
  et NoteCraft ne font pas partie des 17 apps ArtCraft et ne sont pas intégrées.
- La passerelle `craft-ai-mcp` du Launcher renvoie « AI agents are turned off »
  tant que le réglage Launcher › Settings › AI agents n'est pas activé. GLM
  Desktop n'en dépend pas : chaque CLI expose directement son serveur MCP
  officiel, utilisé en headless avec des racines confinées au dossier de
  travail ArtCraft.
- ArtCraft Studio n'est pas installée ; aucun outil n'est simulé pour elle.

## Fonctionnement dans GLM Desktop

### Détection et registre (migration SQLite v23)

- `crates/glm-tools/src/artcraft.rs` : registre statique des 17 apps (binaire,
  CLI, catégorie, URL d'installation, style de racines MCP), construction des
  arguments `mcp`, classification de sécurité, validation des noms d'outils.
- `apps/desktop/src-tauri/src/artcraft.rs` : détection des binaires (dossier de
  la suite configurable sinon `PATH`), versions (`--version`), fichiers
  `.desktop`, sondage MCP séquentiel et cache des outils.
- Tables `external_tools` (chemin, version, interface, état, erreur, cache des
  outils, dernier contrôle) et `artcraft_artifacts` (app, action, chemin,
  session, date). Migration v23 idempotente, sauvegarde automatique
  pré-migration existante, testée sur copie de la base réelle.
- Réglages → **ArtCraft** : grille de 17 cartes + carte Studio dédiée, dots
  d'état (installée / non détectée / en cours), version, chemin, nombre
  d'outils MCP, champs « dossier de la suite » et « dossier de travail des
  artefacts », boutons Ouvrir / Arrêter / Tester / Logs, guide d'installation
  pour les apps manquantes. Accès rapide depuis l'accueil (rangée ArtCraft) et
  la palette Ctrl+K (section de réglages).

### Lancement et suivi

- « Ouvrir » lance le binaire natif réel (`/usr/bin/<app>` ou dossier de la
  suite) dans le dossier de travail de l'app, journalise stdout/stderr dans
  `~/.local/share/glm-desktop/logs/artcraft/<app>.log`, suit le PID et arrête
  proprement le processus via « Arrêter ».

### Outils MCP, sécurité et approbations

- Chaque outil découvert est exposé au tool-calling sous le nom
  `artcraft__<app>__<outil>` avec son schéma JSON d'origine.
- Classification **SAFE / WRITE / DESTRUCTIVE / PRIVILEGED** à partir des
  annotations MCP (`readOnlyHint`, `destructiveHint`) et du nom :
  - SAFE : lecture seule, aucun approbation ;
  - WRITE : écritures, exports, rendus, exécutions de commandes → approbation
    UI **obligatoire à chaque appel** ;
  - DESTRUCTIVE : suppressions, réinitialisations → approbation UI + alerte ;
  - PRIVILEGED : installation/publication de plugins → bloqué par la boucle
    standard.
- Respect de l'allowlist des bots, de la liste noire prioritaire, des budgets
  d'itérations et du contrôle des références sensibles. Les outils
  `artcraft__*` ne sont pas exposés par le serveur local OpenAI (préfixe
  bloqué dans `glm-server::tool_policy`). Les écritures ArtCraft ne sont jamais
  auto-approuvées, même en mode confiance ou avec une approbation persistante.

### Artefacts

- Chaque appel MCP est encadré par un instantané du dossier de travail
  (`~/Documents/ArtCraft/GLM-Desktop/<app>/` par défaut) : les fichiers créés
  ou modifiés sont enregistrés dans `artcraft_artifacts` avec provenance
  (app, outil, chemin, session). Les images PNG renvoyées inline par un MCP
  (`render_frame`, `render_preview`, etc.) sont décodées dans
  `<workspace>/inline/` et enregistrées comme artefacts.
- La liste des artefacts est visible dans Réglages → ArtCraft et le résultat
  de l'outil dans la conversation inclut la provenance et les chemins ;
  « Ouvrir dans l'app » relance le binaire natif avec le fichier.

## Vérifications réelles (à jour dans `docs/CHANGELOG.md`)

- Test d'intégration Rust `artcraft::tests::real_mcp_smoke_for_installed_apps` :
  détecte chaque app installée, lance son serveur MCP officiel via le client
  `glm-mcp`, exécute un scénario simple (création/export/rendu) et vérifie
  qu'au moins un artefact non vide est enregistré. Exécuté sur les **17 apps**
  installées (`17 app(s) ArtCraft testée(s) en réel via MCP.`) et le cache
  d'outils alimente **557 outils** exposés (`557 outil(s) ArtCraft exposé(s)
  via 17 app(s) en cache.`) ; les apps absentes sont ignorées en CI.
- Bouton « Tester » de chaque carte : même scénario via la commande Tauri
  `artcraft_test_action`, preuve visible dans la liste des artefacts.
- Tests Vitest de la grille/réglages et E2E Playwright `artcraft.spec.ts`
  (détection mock, ouverture, pilotage, artefact, rangée d'accueil) ;
  `pnpm check` vert et audits.

## Limites

- **ArtCraft Studio** n'est pas installée sur cette machine : carte « non
  détectée » avec lien de téléchargement, aucun outil MCP simulé. Procédure :
  installer ArtCraft Studio (téléchargement officiel `getartcraft.com/download`
  ou version web) puis relancer « Actualiser et sonder » ; si un binaire local
  est détecté il sera listé, sinon la carte reste un guide.
- Le mode « fenêtre live » des apps via la passerelle `craft-ai-mcp` exige
  d'activer le réglage ArtCraft Launcher › Settings › AI agents (non modifié
  ici) ; l'intégration utilise les serveurs MCP headless officiels de chaque
  app, qui fonctionnent sans ce réglage.
- Les apps communautaires (SolidCraft, MailCraft, NoteCraft) sont hors
  périmètre des 17 apps ArtCraft.
- Les tests réels nécessitent les binaires ArtCraft installés localement ; en
  CI sans ces binaires, le test d'intégration réel est explicitement ignoré
  (message dans la sortie) tandis que les tests unitaires, Vitest et E2E avec
  mock restent exécutés.
