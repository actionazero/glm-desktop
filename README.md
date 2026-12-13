# GLM Desktop

[![CI](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml/badge.svg)](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/actionazero/glm-desktop)](https://github.com/actionazero/glm-desktop/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Application de bureau Linux : assistant IA local, bots compagnons animés (**Dots**) et
flotte d'agents de code supervisée. Conçue pour **Omarchy** (Arch Linux + Hyprland),
utilisable sur un ASUS TUF A15 (16 Go RAM, GTX 1660 Ti 6 Go) et au-delà.

> **Local-first, privé par défaut.** Aucune télémétrie, aucun compte. Le réseau ne
> sort que vers les providers explicitement activés et les outils web approuvés.

## État du projet

| Jalon | Contenu | État |
|---|---|---|
| **M0** | Socle : monorepo, Tauri 2 + React 19, design « Graphite Aurora », shell UI, CI | ✅ |
| **M1** | Chat local : streaming Ollama, markdown/code, sessions SQLite, stop, régénération, export | ✅ |
| **M2** | Dots & bots : 3 présets, Botothèque, mémoire FTS5, budget VRAM, outils sandboxés | ✅ |
| **M3** | Écosystème : MCP client/serveur, skills, web, pièces jointes, RAG | ✅ |
| **M4** | Flotte d'agents : OpenCode, Claude Code, Codex, Gemini, worktrees, kanban | ✅ |
| **M5** | Multimodal : vision locale, artifacts, voix (adaptateurs), i18n fr/en | ✅ |
| **M6** | Durcissement : PKGBUILD, `glm doctor` + benchmark, perf, docs | ✅ |
| **M7** | Providers & endpoints (4 protocoles) + Réglages complets — v1.1.0 | ✅ |
| **M8** | Tool-calling, merge de flotte, virtualisation, MCP HTTP, notifications, exports, composer — v1.2.0 | ✅ |
| **M11** | Publication GitHub : dépôt public, captures réelles, release avec paquets | ✅ |
| **M12** | Paquet final installé nativement sur Omarchy, vérifié et mesuré | ✅ |
| **M13** | Dossier de travail : sélecteur topbar persistant, trombone, flotte et outils — v1.3.0 | ✅ |
| **M14** | Mémoire persistante utilisateur, flotte mode direct sans git, mises à jour in-app — v1.4.1 | ✅ |
| **M15** | Navigation entre messages (↑/↓ flottant, position n/total) — v1.5.0 | ✅ |
| **M16** | Bibliothèque de 24 compétences intégrées, matching, /skill, restauration — v1.6.0 | ✅ |
| **M17** | Connexions : 12 connecteurs (messageries, email, calendrier, notes, forge), OAuth2 loopback, keyring, sync, outils — v1.7.0 | ✅ |
| **M18** | Approbations : « Toujours autoriser » (session/persistant), liste révocable, liste noire, mode confiance, badge auto — v1.8.0 | ✅ |
| **M19** | Flotte : registre extensible, 14 adaptateurs intégrés, agents personnalisés avec testeur — v1.9.0 | ✅ |
| **M20** | Terminal système intégré (PTY, onglets, signaux) + outil agent `run_command` — v1.10.0 | ✅ |
| **M21** | Boucle d'agent dynamique : budgets 10/30/50, checkpoints, reprise, retries, compaction — v1.11.0 | ✅ |
| **M22** | Sécurité : classification SAFE/WRITE/DESTRUCTIVE/PRIVILEGED, garde-fou secrets, édition atomique — v1.12.0 | ✅ |
| **M23** | Mémoire persistante, checkpoints Git et worktrees d'exploration — v1.13.0 | ✅ |
| **M24** | MCP stdio/HTTP/SSE, sous-agents parallèles et vue d'orchestration — v1.14.0 | ✅ |
| **M25** | Computer Use (Playwright, captures, console), tâches d'arrière-plan et Mission Control — v1.15.0 | ✅ |
| **M26** | Contexte Ollama natif (`num_ctx`) configurable et agrandissement automatique — v1.16.0 | ✅ |
| **M27** | Dictée Superwhisper (Omarchy), moteur STT configurable et Piper — v1.17.0 | ✅ |
| **M28** | Synthèse Piper complète (voix auto-détectée, test et lecture) — v1.18.0 | ✅ |

## Captures

| | |
|---|---|
| ![Accueil](docs/screenshots/hero.png) | ![Chat avec outils](docs/screenshots/chat-tools.png) |
| ![Botothèque](docs/screenshots/bots.png) | ![Sélecteur de modèles](docs/screenshots/models.png) |
| ![MCP](docs/screenshots/mcp.png) | ![Compétences](docs/screenshots/skills.png) |
| ![Flotte d'agents](docs/screenshots/fleet.png) | ![Réglages](docs/screenshots/settings.png) |

Captures réelles prises sur Omarchy (Hyprland, 1920×1080), sans données simulées.

## Prérequis (Arch / Omarchy)

```bash
# Outils de build
sudo pacman -S --needed base-devel rust nodejs pnpm \
  gtk3 webkit2gtk-4.1 libsoup3 \
  bubblewrap wl-clipboard grim slurp tesseract ollama

# Rust (si absent) — rustup installe dans ~/.cargo
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
```

## Développement

```bash
pnpm install          # dépendances JS du monorepo
pnpm dev              # UI seule dans le navigateur (aperçu, sans backend)
pnpm tauri dev        # application complète (Tauri + Wayland)
```

## Téléchargement (v1.18.1)

Depuis la [release GitHub](https://github.com/actionazero/glm-desktop/releases/latest) :

- `glm-desktop-1.18.1-1-x86_64.pkg.tar.zst` — paquet Arch/Omarchy ;
- `GLM-Desktop_1.18.1_amd64.AppImage` — autres distributions ;
- `SHA256SUMS` — empreintes des fichiers.

**Arch / Omarchy** (paquet natif, vérifié sur cette machine) :

```bash
pkexec pacman -U glm-desktop-1.18.1-1-x86_64.pkg.tar.zst
glm doctor           # diagnostic matériel, Ollama, agents, outils
glm doctor benchmark # latence, tok/s, RAM/VRAM réels
```

**AppImage** :

```bash
chmod +x GLM-Desktop_1.18.1_amd64.AppImage
./GLM-Desktop_1.3.0_amd64.AppImage
```

## Installation depuis les sources (Omarchy / Arch)

```bash
makepkg -si          # construit le paquet, installe glm-desktop et la CLI glm
```

Ou en développement : `pnpm tauri dev`, et pour reconstruire l'AppImage :
`pnpm tauri build --bundles appimage`.

## Vérifications

```bash
pnpm typecheck        # TypeScript strict
pnpm test             # vitest (UI)
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
pnpm build            # bundle UI (dist/)
```

Tout-en-un : `pnpm check` (nécessite `cargo` dans le `PATH`).

## Chat local (M1)

- Streaming token par token via Ollama (`/api/chat`), rendu markdown (GFM,
  tableaux, KaTeX) et blocs de code **shiki** (copier, retour à la ligne).
- Sessions et messages persistés en SQLite (`~/.local/share/glm-desktop/glm.db`).
- Arrêt de la génération, régénération, édition d'un message, branche de
  conversation, export Markdown/HTML.
- Raisonnement (`thinking`) replié dans un accordéon pendant la génération.
- Modèles locaux listés par `/api/tags` ; sélecteur dans la barre supérieure.
- Raccourci **Ctrl+L** : focus du composer.

## Dots & bots (M2)

- **Botothèque** : trois présets (GLM, Coder, Researcher) avec personas dédiées,
  avatars procéduraux et création de bots personnalisés (nom, persona, avatar
  régénérable au dé).
- Chaque conversation est liée à un bot ; son persona est le system prompt et
  son avatar réagit pendant le streaming (le Dot « parle »).
- **Mémoire FTS5** : faits ajoutés avec consentement (global ou par bot),
  recherchables, consultables et effaçables ; les faits pertinents sont injectés
  dans le prompt (RAG local).
- **Budget VRAM** : le sélecteur de modèle lit la VRAM libre (`nvidia-smi`) et
  signale les modèles qui dépassent la mémoire disponible. Un seul modèle à la
  fois (`OLLAMA_MAX_LOADED_MODELS=1`).
- **Outils sandboxés** (`glm-tools`) : lecture/écriture/liste confinées au
  répertoire personnel, shell via `bwrap` (réseau coupé par défaut, approbation
  explicite), capture `grim`.
- Raccourcis : **Ctrl+B** Botothèque, **Ctrl+M** Mémoire, **Ctrl+Shift+N** nouveau bot.

## Écosystème (M3)

- **MCP** : client stdio (JSON-RPC 2.0) et serveur intégré (`glm-desktop --mcp`).
  Deux serveurs sont fournis : GLM (intégré : date, sessions, bots, mémoire) et
  Filesystem (`npx @modelcontextprotocol/server-filesystem`). Connexion,
  inventaire des outils et appel **avec confirmation explicite**.
- **Compétences** : `skills/<id>/SKILL.md`, chargées à la demande quand elles
  correspondent au message ; création/suppression dans l'interface.
- **Web** : recherche via SearXNG local (ou Tavily/Brave opt-in), lecture de
  pages et insertion des résultats (sources citées) dans le composer.
- **Pièces jointes** : texte, code, PDF, DOCX, XLSX, PPTX ; découpage et index
  FTS5, extraits cités `[fichier]` dans le prompt.
- Raccourcis : **Ctrl+Shift+M** MCP, **Ctrl+Shift+K** Compétences,
  **Ctrl+Shift+W** recherche web.

## Flotte d'agents (M4)

- Adaptateurs **OpenCode, Claude Code, Codex CLI, Gemini CLI** (détection du
  binaire et de la version ; flags headless dans `docs/ADAPTERS.md`).
- Une mission sur un dépôt git : chaque agent reçoit un **worktree isolé** et sa
  branche `glm/<id>` — aucun conflit possible entre agents.
- Kanban (en cours / terminées / échecs) : statut, branche, fichiers modifiés,
  `+n/−n`, sortie de l'agent, diff complet, arrêt et suppression.
- Les agents réutilisent leur propre authentification ; GLM ne stocke aucun
  identifiant et ne modifie jamais le dépôt principal (seul le worktree est
  touché).
- Raccourcis : **Ctrl+Shift+F** Flotte, **Ctrl+Shift+N** nouvelle mission.
- Événements temps réel `fleet://update` ; arrêt propre à la fermeture.

## Synthèse Piper (M28)

- Détection automatique de `piper` (PATH, `~/.local/bin`, outil `uv`) et de la
  première voix `.onnx` dans `~/.local/share/glm-desktop/tts/voices/`.
- Bouton **Tester la synthèse** dans Réglages → Voix.
- Lecture d'un message et lecture automatique via la voix Piper configurée
  ou détectée.

## Voix Superwhisper (M27)

- Dictée via le service **Superwhisper** d'Omarchy (`transcribe` + `read`),
  avec repli whisper-cli ou commande personnalisée.
- Sélecteur **Moteur de dictée** (Automatique / Superwhisper / Whisper /
  personnalisé) dans Réglages → Voix.
- Réglages Whisper, commande STT et voix Piper lus depuis la base.
- Synthèse locale Piper avec la voix .onnx configurée.

## Contexte Ollama (M26)

- L'API native `/api/chat` reçoit toujours `options.num_ctx`, avec **32 768
  tokens** par défaut.
- Champ **« Taille du contexte (tokens) »** dans l'éditeur du fournisseur
  Ollama (Réglages → Modèles), stocké par fournisseur.
- En cas d'erreur 400 « contexte dépassé », la requête double automatiquement
  `num_ctx` (jusqu'à 262 144) avant de réessayer ; sinon un message clair
  indique la limite et le réglage à augmenter.

## Computer Use & arrière-plan (M25)

- **Navigateur** : Playwright MCP pré-configuré ; `browser_navigate`,
  `browser_click`, `browser_screenshot`, `browser_evaluate` (approbation) et
  `browser_get_console_logs`. Les captures sont enregistrées et analysées par un
  modèle multimodal (actif ou de secours `vision.provider` / `vision.model`).
- **Vérification UI** : après une modification front-end, l'agent lance le
  serveur, navigue sur `localhost`, capture et lit la console avant de conclure.
- **Tâches asynchrones** : `run_in_background` (sandbox, 8 max),
  `check_background_task` pour les logs et le code de sortie.
- **Mission Control** (Ctrl+Maj+T) : statut, durée, logs, arrêt individuel et
  toasts de fin ; **Aperçu navigateur** (Ctrl+Maj+R).
- **Fermeture** : laisser les tâches continuer en daemon ou les annuler.

## MCP & sous-agents (M24)

- **MCP** : stdio, HTTP streamable et SSE ; serveurs activés connectés au
  démarrage, outils découverts dynamiquement et injectés dans le registre.
  Approbation obligatoire, liste noire et blocage des arguments référençant
  des secrets.
- **Sous-agents** : `spawn_subagent` lance jusqu'à 3 agents isolés (budget 20,
  contexte propre, worktree), `wait_subagent` renvoie rapport + diff,
  `subagent_status` et `cancel_subagent` complètent le contrôle.
- **Vue d'orchestration** sous le chat : cartes temps réel, arrêt individuel,
  raisonnement, logs, rapport et diff dépliables.

## Mémoire & checkpoints (M23)

- **Mémoire persistante** : projet (conventions), utilisateur (préférences) et
  leçons apprises. Injectée dans le prompt système ; l'agent peut écrire via
  `save_memory`. Gestion dans Réglages → Mémoire.
- **Checkpoints Git** avant toute modification (dépôt propre uniquement),
  affichés par « Checkpoint créé : a1b2c3d » avec bouton de restauration.
- **Rollback** : outil `rollback_to_checkpoint` (confirmation) et bouton UI
  « Restaurer l'état avant l'exécution ».
- **Worktrees** : `create_worktree` pour expérimenter sur une branche isolée,
  `merge_worktree` (confirmation) et `remove_worktree` (confirmation).

## Sécurité des outils (M22)

- Chaque commande agent est classée : **SAFE** (lecture), **WRITE**
  (modification projet), **DESTRUCTIVE** (suppression/reset) ou
  **PRIVILEGED** (sudo/su).
- SAFE/WRITE s'exécutent directement ; DESTRUCTIVE ouvre une confirmation
  renforcée ; PRIVILEGED est bloqué. Les secrets (`.env`, `*.pem`, `*.key`,
  `.ssh`, `id_rsa`) sont interdits au terminal et aux outils de lecture.
- Les badges SAFE/WRITE/DESTRUCTIVE/PRIVILEGED/BLOQUÉ apparaissent dans
  « Outils utilisés ».
- Outils d'édition : `edit_file`, `read_file_range`, `grep_search`,
  `list_files`.
- `run_command` s'exécute sans variables d'environnement sensibles ;
  `run_shell` reste sandboxé par bubblewrap sans réseau.

## Boucle d'agent (M21)

- Budget d'itérations par mode : **10** chat, **30** recherche/web, **50**
  exécution/code. Réglable dans Réglages → Général → Boucle d'agent.
- Badge discret « Itérations : 12/30 » dans le composer.
- À l'épuisement, l'agent produit un **checkpoint** (accompli, résultats,
  prochaine étape) au lieu d'échouer ; le bouton
  « Continuer l'exécution (Réinitialiser le budget) » (ou
  **Ctrl+Shift+Entrée**) réinjecte le résumé et relance la boucle.
- Un outil en échec est retenté une fois puis renvoyé au modèle avec un message
  clair ; **l'échec ne consomme pas d'itération**.
- Au-delà de 15 itérations, les anciennes observations sont tronquées pour
  préserver le contexte.

## Terminal intégré (M20)

- **Ctrl+`** affiche ou masque le panneau terminal ; le focus revient au terminal
  à l'ouverture, et **Ctrl+L** ramène au composer.
- Chaque onglet est un vrai shell système persistant (`$SHELL`, sinon zsh/bash),
  avec couleurs ANSI, redimensionnement du PTY, `Ctrl+C` (SIGINT), `Ctrl+D`
  (EOF) et `Ctrl+L` (effacement).
- **+** crée un onglet, **×** le ferme (SIGTERM puis SIGKILL du groupe), la
  poignée supérieure redimensionne le panneau.
- L'agent peut appeler **`run_command`** avec `command`, `cwd` et `timeout`
  (120 s par défaut) : stdout/stderr et code de sortie reviennent dans la
  conversation. Toute commande passe par l'approbation (la liste noire
  « shell » interdit l'auto-approbation).

## Multimodal (M5)

- **Vision locale** : collez une capture d'écran (Ctrl+V ou bouton image) ; le
  modèle vision local (`qwen2.5vl:3b`) décrit l'image. Bascule automatique vers
  un modèle vision quand une image est jointe.
- **OCR de secours** : `tesseract` extrait le texte des images et l'ajoute au
  contexte (utile sans modèle vision).
- **Artifacts** : les blocs `html`, `svg`, `mermaid` et `chart` produits par GLM
  s'ouvrent dans le panneau latéral (iframe sandboxée, sans réseau), avec copie
  et export HTML/Markdown.
- **Voix** : dictée (enregistreur + whisper/commande configurable) et lecture
  Piper, activées si les binaires sont présents (`GLM_WHISPER_MODEL`,
  `GLM_STT_COMMAND`, `GLM_PIPER_VOICE`).
- **i18n** : interface complète en français et en anglais.


## Structure

```
apps/desktop/          Tauri + React (src/ UI, src-tauri/ Rust)
crates/                glm-core, glm-llm, glm-agents, glm-mcp,
                       glm-memory, glm-voice, glm-tools, glm-avatars
packages/ui            tokens CSS « Graphite Aurora »
packages/shared        types IPC partagés
docs/                  ARCHITECTURE, DESIGN, ADAPTERS, OMARCHY, DECISIONS
```

## Puissance (v1.2)

- **Tool-calling automatique** : le modèle reçoit les outils intégrés (fichiers,
  shell, web, capture), les outils MCP connectés et les compétences ; boucle
  bornée à 8 itérations, approbation pour shell/web/écriture, accordéon
  « Outils utilisés » par message (nom, arguments, résultat, durée).
- **Merge de flotte** : analyse des diffs, branche d'intégration, tests dans le
  worktree, conflits signalés, application **uniquement après approbation** et
  rapport de mission.
- **Virtualisation** de la liste des messages (TanStack Virtual) : 500 messages
  ouverts au dernier message, seules les lignes proches du viewport sont montées.
- **MCP HTTP streamable** en plus de stdio, délai d'attente réglable.
- **Notifications** `notify-send` opt-in (fin de réponse, fin de mission).
- **Exports** : artifacts en PNG, conversation en PDF (Chrome headless local).
- **Composer** : `/web`, `/image`, `/fleet`, `/skill`, mentions `@bot` et
  `@chemin/vers/fichier`.

## Providers & Réglages (v1.1)

- **4 protocoles** : Ollama, OpenAI-compatible, Anthropic, Google Gemini ; tout
  endpoint éditable (LM Studio, vLLM, proxy LiteLLM, gateway maison).
- **Clés dans le Secret Service**, affichage masqué, test de connexion, cloud
  globalement désactivable ; jamais de clé en SQLite.
- **Sélecteur groupé** par provider avec badges Local / Cloud / Perso, recherche,
  épingles, contexte, capacités et prix.
- **Coût par message** et **budget quotidien** bloquant.
- **Réglages** : 10 sections (général, apparence, providers, voix, mémoire,
  confidentialité, intégrations, flotte, raccourcis, à propos).
- Détails et limites : [docs/PROVIDERS.md](docs/PROVIDERS.md).

## Performances (machine cible)

Démarrage **0,47 s**, RAM idle **349 Mo PSS**. Ollama GPU (GTX 1660 Ti) :
**139 tok/s** sur `qwen2.5:1.5b`, **85 tok/s** sur `qwen2.5vl:3b`. Détails et
méthode : [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

## Documentation

- [ARCHITECTURE](docs/ARCHITECTURE.md) — crates, flux de données, IPC
- [DESIGN](docs/DESIGN.md) — design system « Graphite Aurora »
- [ADAPTERS](docs/ADAPTERS.md) — adaptateurs de CLIs d'agents
- [OMARCHY](docs/OMARCHY.md) — intégration Hyprland, raccourci, notifications
- [DECISIONS](docs/DECISIONS.md) — choix techniques et arbitrages
- [PERFORMANCE](docs/PERFORMANCE.md)
- [CHANGELOG](docs/CHANGELOG.md)

## Licence

MIT.
