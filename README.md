# GLM Desktop

[![CI](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml/badge.svg)](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/actionazero/glm-desktop)](https://github.com/actionazero/glm-desktop/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Assistant IA local pour Linux, pensé pour Omarchy — et désormais intégré
nativement à la suite ArtCraft.**

Chat multi-providers, bots compagnons, flotte d'agents de code, MCP, Computer
Use, voix, documents et RAG, images, automatisations, serveur local
compatible OpenAI, CLI `glm`, sauvegarde/restauration complète, palette
globale **Ctrl+K** et **17 applications ArtCraft pilotées par leurs serveurs
MCP officiels**. Interface **Tauri 2 + React 19**, sans télémétrie ni compte.

> **Local-first, privé par défaut.** Rien ne quitte la machine sans un provider
> explicitement activé ou une action approuvée. Les clés API et les jetons
> restent dans le trousseau système (Secret Service), jamais dans la base.

![Accueil de GLM Desktop](docs/screenshots/hero.png)

## À la une — v2.11.1

- **Correctif avatars 2.11.1** — suppression du zoom avant/arrière de respiration de l’avatar au repos ; le clignement des yeux et les animations des états actifs sont conservés.
- **ArtCraft natif** — les **17 apps Crafting** sont détectées et pilotées via
  leurs serveurs **MCP officiels** (headless, racines confinées), avec cache
  des outils, lancement/arrêt/logs, **artefacts avec provenance** et carte
  dédiée ArtCraft Studio. Sécurité : outils classés
  SAFE/WRITE/DESTRUCTIVE/PRIVILEGED, **approbation UI obligatoire** pour toute
  écriture/suppression/export. Détails : [docs/ARTCRAFT.md](docs/ARTCRAFT.md).
- **Maîtrise des données** — bundle `.glmbackup` unique (snapshot SQLite par
  API backup, manifeste + SHA256), secrets exclus par défaut et confirmés
  explicitement, restauration avec dry-run et stratégies Écraser / Fusionner /
  Dupliquer, sauvegarde préalable et vérification des compteurs — **tables
  ArtCraft incluses** ; sauvegarde automatique avant chaque migration ;
  Doctor Données.
- **Palette globale Ctrl+K / Cmd+K** — **10 sources** : conversations,
  messages (recherche hybride), documents, bots, compétences, connecteurs,
  automatisations, prompts, **apps et artefacts ArtCraft**, sections de
  réglages. Aucun nouvel index, navigation clavier complète, budget < 100 ms.
- **Confiance et distribution** — releases signées **GPG** (`.asc`,
  `SHA256SUMS`) et **Minisign** pour l'updater intégré ; CI avec
  `cargo audit`, `cargo deny` et `pnpm audit` ; gouvernance (`SECURITY.md`,
  `CONTRIBUTING.md`, templates de tickets). Canaux pris en charge : **paquet
  Arch local** et **AppImage**.
- **Qualité mesurée** — `pnpm check` vert : **253 tests Vitest / 58 fichiers**,
  **487 tests Rust passés / 23 ignorés**, **30 tests E2E / 11 fichiers** dont
  streaming SSE contre mock local, cycle de vie connecteur, sauvegarde
  stateful, palette ArtCraft et **axe-core : 0 violation** sur les 4 vues.

## Captures

| | |
|---|---|
| ![Accueil](docs/screenshots/hero.png) | ![Chat avec outils](docs/screenshots/chat-tools.png) |
| ![Botothèque](docs/screenshots/bots.png) | ![Sélecteur de modèles](docs/screenshots/models.png) |
| ![MCP](docs/screenshots/mcp.png) | ![Compétences](docs/screenshots/skills.png) |
| ![Flotte d'agents](docs/screenshots/fleet.png) | ![Réglages](docs/screenshots/settings.png) |

Captures réelles prises sur Omarchy (Arch Linux + Hyprland).

## Installation

### Arch / Omarchy — paquet local

```bash
# Depuis le checkout : construction du paquet
makepkg -f --nodeps
pkexec pacman -U glm-desktop-2.11.1-1-x86_64.pkg.tar.zst

glm --version        # glm 2.11.1
glm doctor           # diagnostic matériel, Ollama, agents, outils et connecteurs
```

`PKGBUILD` à la racine construit depuis le checkout courant et sert aussi de
base à l'AppImage. Voir [packaging/README.md](packaging/README.md).

### AppImage

```bash
chmod +x GLM-Desktop_2.11.1_amd64.AppImage
./GLM-Desktop_2.11.1_amd64.AppImage
```

### Vérifier les téléchargements

Chaque release fournit `SHA256SUMS`, sa signature `SHA256SUMS.asc`, une
signature OpenPGP détachée `.asc` par asset, et une signature Minisign
`.pkg.tar.zst.minisig` pour l'updater.

Empreinte de la clé de signature du projet :
`ED67AB3D65E2C7A572B9BA4F2D88547EB61A7D92`
(`Action Azero <actionazero@gmail.com>`, clé publique dans
`packaging/glm-desktop-signing.asc`).

```bash
gpg --import packaging/glm-desktop-signing.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS

gpg --verify glm-desktop-2.11.1-1-x86_64.pkg.tar.zst.asc \
  glm-desktop-2.11.1-1-x86_64.pkg.tar.zst
gpg --verify GLM-Desktop_2.11.1_amd64.AppImage.asc \
  GLM-Desktop_2.11.1_amd64.AppImage
```

L’updater intégré vérifie en plus la signature Minisign avec la clé publique
embarquée dans l’application avant d’accepter le paquet ; le SHA256 seul n’est
jamais considéré comme une preuve de provenance.

## Démarrage rapide

1. Installez le paquet Arch local ou lancez l’AppImage.
2. Choisissez un modèle dans la pastille en haut de la fenêtre.
   Pour un modèle local : `ollama pull qwen3:8b`.
3. **Réglages → Modèles & Providers** : ajoutez un provider cloud (clé dans le
   trousseau) ou ajustez le contexte Ollama (`num_ctx`, 32 768 par défaut).
4. **Réglages → ArtCraft** : vérifiez les 17 apps détectées, configurez au
   besoin les dossiers suite/travail, puis Ouvrir / Tester une app.
5. **Réglages → Serveur local** : démarrez l’API compatible OpenAI et, pour le
   function calling, cochez explicitement les outils exposés puis redémarrez
   le serveur.
6. **Réglages → Importer des conversations** : ChatGPT, Claude ou GLM Desktop.
7. **Réglages → Données** : exportez un bundle `.glmbackup` ou restaurez une
   sauvegarde avec dry-run.

## Fonctionnalités

### Chat et providers

- **Quatre protocoles** derrière une interface unique : Ollama natif
  (`/api/chat`), OpenAI-compatible (DeepSeek, OpenRouter, Mistral, xAI, Groq,
  Together, LM Studio, vLLM/llama.cpp…), Anthropic et Google Gemini.
- Streaming token par token, raisonnement repliable, Markdown GFM, tableaux,
  KaTeX, blocs de code Shiki, Mermaid, graphiques.
- Sessions SQLite, édition, régénération, branchement, recherche hybride,
  export Markdown / HTML / PDF, pièces jointes et OCR.
- Sélecteur groupé par provider, épingles, contexte, prix, budget quotidien,
  réglage **Effort** (Faible 5 itérations, Moyen 15, Max 50 avec checkpoints
  et sous-agents).
- **Contexte Ollama** configurable par fournisseur ; agrandissement
  automatique en cas de dépassement.
- Liens externes ouverts dans le navigateur système via la commande Tauri
  `open_external_url` (jamais de navigation dans la WebView).

### ArtCraft (17 apps + Studio)

- **Détection et registre** : binaires natifs, CLI, fichiers `.desktop`,
  versions réelles, interface MCP ; 17 apps installées sur la machine de
  référence : PhotoCraft, VectorCraft, FilmCraft, LightCraft, PdfCraft,
  EffectCraft, AniCraft, DesignCraft, FigCraft, TextureCraft, MaterialCraft,
  SoundCraft, WordCraft, DeckCraft, CADCraft, GridCraft, Craft Anything.
- **Réglages → ArtCraft** : grille de cartes (version, dot
  installée/non détectée/en cours, chemin, nombre d’outils MCP, racines
  confinées), **Ouvrir / Arrêter / Tester / Logs**, dossiers de la suite et de
  travail configurables, guide par app manquante, **carte dédiée ArtCraft
  Studio** (non détectée, aucun faux outil).
- **Pilotage agents** : chaque outil MCP devient
  `artcraft__<app>__<outil>` avec son schéma JSON, classé
  **SAFE / WRITE / DESTRUCTIVE / PRIVILEGED** ; allowlist des bots, liste
  noire prioritaire, budgets et contrôle des références sensibles ;
  **approbation UI obligatoire à chaque appel** pour toute écriture,
  suppression ou export, sans auto-approbation possible (même en mode
  confiance). Le préfixe `artcraft__` est bloqué côté serveur local OpenAI.
- **Artefacts** : collecte des fichiers créés/modifiés et des images PNG
  inline dans le dossier de travail, provenance (app, outil, chemin, session),
  liste dans Réglages → ArtCraft et dans la conversation, bouton « Ouvrir dans
  l’app » via le binaire natif.
- **Accès rapide** : rangée ArtCraft sur l’accueil et groupe `artcraft` de la
  palette Ctrl+K (lancement direct d’une app ou ouverture d’un artefact
  récent).
- Migration SQLite **v23** (`external_tools`, `artcraft_artifacts`), test réel
  par app installée via son serveur MCP officiel (17 apps testées, 557 outils
  découverts au sondage de référence). Détails et limites :
  [docs/ARTCRAFT.md](docs/ARTCRAFT.md).

### Bots, mémoire, avatars et artefacts

- **Botothèque** : 12 bots prédéfinis et personnalisables (persona, modèle,
  outils, compétences, mémoire, voix, avatar).
- **Mémoire persistante** : mémoire projet, préférences utilisateur et leçons ;
  recherche FTS5, injection dans le prompt, gestion dans les réglages.
- **Avatars Dot** : respiration, clignement et états `thinking`/`speaking`
  animés par transitions HTML légères et espacées (aucune animation SVG
  interne), avec respect de `prefers-reduced-motion` et du réglage Apparence →
  Animations.
- **Checkpoints Git** avant modification et restauration en un clic.
- **Artifacts** : HTML, SVG, Mermaid et graphiques dans un panneau sandboxé,
  export HTML / Markdown / PNG.

### Agents, flotte, MCP et Computer Use

- **Flotte de 24 adaptateurs headless** (Claude Code, OpenCode, Codex, Gemini,
  Aider, Goose, Crush, Amp, Qwen, Copilot, Droid, Hermes, Pi, OpenClaw, DSH,
  Cursor, Kiro, Mistral Vibe, Cline…) avec routage fournisseur/modèle vérifié,
  worktrees Git isolés, kanban, diff, merge supervisé et tests avant
  intégration.
- **Sous-agents** : 10 rôles spécialisés, profils et templates personnalisés,
  budget strict, parallélisme 1–8, panneau d’orchestration temps réel.
- **MCP** : client stdio / HTTP / SSE, serveur intégré `glm-desktop --mcp`,
  pont pour l’adaptateur OpenCode (`web_search` / `web_fetch`), approbations,
  liste noire et blocage des références sensibles.
- **Computer Use** : Playwright MCP préconfiguré (navigation, clic, capture,
  évaluation JS, console), aperçu navigateur et **Mission Control**.
- **Tâches d’arrière-plan** suivies et consultables ; arrêt propre de
  l’application si des tâches tournent.

### Documents, RAG et recherche web

- **Bibliothèque locale** : PDF, DOCX, PPTX, XLSX/ODS, EPUB, HTML, TXT,
  Markdown, CSV et code ; extraction du texte et des métadonnées.
- **Découpage** par titres et paragraphes (~800 tokens, chevauchement 15 %),
  embeddings Ollama / OpenAI-compatible / repli local déterministe.
- **Recherche hybride** BM25 FTS5 + cosinus, fusion RRF, outil agent
  `rag_search` (SAFE) et injection optionnelle des passages avec sources.
- **Recherche web DeepSeek** : `web_search` (API DeepSeek Search, repli
  SearXNG/Tavily/Brave) et `web_fetch` (lecture de pages publiques, anti-SSRF,
  approbation réseau, troncature configurable).

### Images, galerie et OCR

- Génération locale **ComfyUI** et **Automatic1111**, sans réseau.
- Génération cloud opt-in OpenAI / Gemini-Imagen, désactivée par défaut et
  soumise à approbation à chaque appel.
- **Galerie** : grille, favoris, filtre, export PNG, envoi au chat.
- **OCR** : outil `ocr` (tesseract) et OCR des PDF scannés page par page.

### Voix

- **Dictée** : Superwhisper d’Omarchy, repli whisper-cli ou commande
  personnalisée.
- **Synthèse** : Piper local, voix `.onnx` détectées automatiquement.
- **Mode conversation** : écoute continue, VAD réglable, envoi automatique,
  lecture phrase par phrase et barge-in.

### Automatisations, prompts et Studio Git

- Déclencheurs **cron**, intervalle, connecteur et fichier ; file persistée,
  limite de 2 exécutions simultanées, historique et annulation.
- Bibliothèque de prompts (tags, catégories, favoris) importable/exportable.
- **Studio Git & fichiers** : explorateur, recherche, éditeur CodeMirror 6,
  viewer de diff unifié/côte à côte, application/rejet de hunk, statut,
  branches, blame et stash ; secrets et dossiers de build exclus.

### Données, sauvegarde et palette

- **Bundle `.glmbackup`** : archive ZIP avec `manifest.json` (format, version,
  schéma, compteurs, SHA256, `includesSecrets`), `glm.db` copié par l’API
  backup SQLite (cohérente WAL) et `secrets.json` **uniquement** si l’option
  est activée et confirmée (avertissement clair : secrets en clair).
- Contenu couvert : réglages, bots, rôles de sous-agents, agents personnalisés,
  documents et extraits, automatisations, prompts, connexions, providers,
  images, mémoires et **registre/artefacts ArtCraft** (`external_tools`,
  `artcraft_artifacts`).
- **Restauration** : dry-run (intégrité, schéma, compteurs, conflits
  d’identifiants), stratégies **Écraser / Fusionner / Dupliquer**, confirmation
  explicite, sauvegarde préalable automatique dans `backups/` (rotation 3),
  vérification des compteurs (`countsMatch`) et redémarrage proposé. Les
  secrets ne sont restaurés que sur second opt-in décoché par défaut ;
  `signing/*` est toujours refusé.
- **Sauvegardes pré-migration automatiques** : instantané SQLite avant toute
  migration (`backups/glm-pre-migration-vN-….db`, rotation 3), appliqué aux
  migrations v23+.
- **Doctor Données** (Réglages → Données et dialog Doctor) : intégrité SQLite,
  taille, schéma, dernière sauvegarde, sauvegardes listées, intégrité du
  dernier bundle, compteurs dont outils et artefacts ArtCraft.
- **Palette Ctrl+K / Cmd+K** : 10 sources groupées, récent d’abord, filtre
  insensible aux accents, navigation flèches / Home / End / Entrée / Échap,
  focus piégé dans le dialogue et rendu au déclencheur à la fermeture.

### Connecteurs (11 services)

Telegram, WhatsApp, Discord, Matrix, Gmail, Google Calendar, IMAP/SMTP,
Outlook/M365, Notion, GitHub et Slack : états vérifiés en direct, erreurs
typées et guidées i18n fr/en, journal de synchronisation, reprise avec backoff,
onglet Flux, approbation obligatoire pour tout envoi (jamais auto-approuvé).
Voir [docs/PROVIDERS.md](docs/PROVIDERS.md).

### Sécurité et vie privée

- **Secrets** : uniquement dans le Secret Service (gnome-keyring / KWallet) ;
  jamais en SQLite, logs ou fichiers de config. Aucun secret commité.
- **Serveur local** : écoute `127.0.0.1` uniquement, jeton Bearer optionnel en
  comparaison à temps constant ; n’exécute jamais d’outil.
- **Classification des outils** : SAFE, WRITE, DESTRUCTIVE, PRIVILEGED ;
  approbations ponctuelles/session/persistantes révocables ; liste noire
  prioritaire ; sandbox `bwrap` pour les commandes ; chemins sensibles
  bloqués.
- **Cloud** : opt-in, désactivable globalement ; aucune télémétrie.
- Gouvernance et signalement : [SECURITY.md](SECURITY.md),
  [CONTRIBUTING.md](CONTRIBUTING.md).

## Serveur local compatible OpenAI

L’API est servie par l’application (Réglages → Serveur local) ou en headless :

```bash
glm serve                          # 127.0.0.1:8765, sans jeton
glm serve --port 9123 --token "$(openssl rand -hex 24)"
GLM_SERVER_TOKEN=… glm serve       # jeton via l'environnement
```

- **Endpoints réels** : `GET /health`, `GET /v1/models`,
  `POST /v1/chat/completions` (JSON ou SSE), `POST /v1/completions`,
  `POST /v1/embeddings`.
- **Modèles** : `/v1/models` liste les providers actifs avec `id`,
  `context_length`, `local`, `vision`/`tools`/`embeddings`, plus l’entrée
  virtuelle `glm-local/embedding` (`embedding_dimensions: 256`). Utilisez
  `provider/model` (ex. `ollama-local/qwen3:8b`) ou le nom nu s’il est unique.
- **Authentification optionnelle** : jeton Bearer généré dans l’UI, conservé
  dans le trousseau, jamais journalisé ni réaffiché ; sans jeton, seules les
  connexions locales sont acceptées.
- **Paramètres d’échantillonnage** validés puis transmis au provider ; un
  paramètre non supporté par le protocole actif est refusé en **400**, jamais
  ignoré :

| Paramètre | Bornes | OpenAI-compatible | Ollama | Anthropic | Gemini |
|---|---|---|---|---|---|
| `temperature` | 0–2 | ✅ | ✅ | ✅ | ✅ |
| `top_p` | 0–1 | ✅ | ✅ | ✅ | ✅ |
| `max_tokens` | entier > 0 | ✅ | ✅ (`num_predict`) | ✅ | ✅ (`maxOutputTokens`) |
| `stop` | chaîne ou ≤ 4 chaînes ≤ 256 car. | ✅ | ✅ | ✅ (`stop_sequences`) | ✅ (`stopSequences`) |
| `seed` | entier 64 bits | ✅ | ✅ | ❌ 400 | ✅ |
| `presence_penalty` | −2–2 | ✅ | ✅ | ❌ 400 | ✅ |
| `frequency_penalty` | −2–2 | ✅ | ✅ | ❌ 400 | ✅ |

- **Outils / function calling** : le serveur relaie les définitions autorisées
  au provider et renvoie les `tool_calls` au client, puis accepte le tour
  suivant `role: "tool"` ; il **n’exécute jamais** l’outil (exécution et
  approbations côté client).
  - Allowlist `server.toolAllowlist` lue au démarrage (redémarrer après
    modification) ; sans allowlist, `tools` est refusé en
    **400 `tools_not_enabled`**.
  - Liste noire prioritaire non contournable : `run_shell`, `run_command`,
    `run_in_background`, `write_file`, `edit_file`, worktrees, sous-agents,
    captures, génération d’images, `save_memory`, `browser_click`, et tout
    préfixe `connection_*`, `mcp__*`, `artcraft__*` → **400 `tool_blocked`**.
  - Validation : `type: "function"`, noms uniques `[a-zA-Z0-9_-]{1,64}`,
    `parameters` JSON Schema objet, 32 outils / 64 Kio maximum ;
    `tool_choice` accepte `auto` et `none` (`required`/fonction forcée → 400
    `unsupported_parameter`).
- **Embeddings** : `POST /v1/embeddings` utilise le repli local déterministe
  256 dimensions (sans réseau) ; `dimensions` (1–256) tronque et renormalise ;
  `input` accepte une chaîne ou jusqu’à 64 chaînes (8 192 caractères chacune) ;
  `encoding_format` uniquement `float`.
- **Exemple chat** :

```bash
curl http://127.0.0.1:8765/v1/chat/completions \
  -H "Authorization: Bearer $GLM_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "ollama-local/qwen3:8b",
    "messages": [{"role":"user","content":"Bonjour"}],
    "stream": true
  }'
```

**Limites de l’API** : les outils ne sont exposés que via l’allowlist et hors
liste noire ; `parallel_tool_calls` n’est pas interprété (plusieurs appels
restent relayés avec index croissant) ; l’embedding local est **lexical**
(mots + trigrammes hachés), pas un modèle neuronal ; Anthropic refuse
`temperature` + `top_p` simultanément (erreur amont relayée en 502) ; les URL
d’images distantes ne sont pas téléchargées.

## CLI `glm`

```bash
glm help
glm doctor                         # diagnostic matériel, Ollama, agents, outils
glm doctor benchmark               # latence, tok/s, RAM/VRAM
glm models [--json]                # modèles des providers actifs
glm chat "Résume ce fichier" --model qwen3:8b
glm chat "Bonjour" --provider deepseek --json
glm serve [--port 8765] [--token <jeton>]
glm conversations import export.json --dry-run
glm conversations import export.json --format chatgpt
glm conversations list --json
glm automations list
glm automations run auto-1
glm prompts list --json
glm prompts export --output prompts.json
```

- Codes de sortie : **0** succès, **1** échec d’exécution, **2** usage
  incorrect.
- `--db <chemin>` permet une base alternative (tests/dépannage) sans toucher à
  `~/.local/share/glm-desktop/glm.db`.
- `glm chat` et `glm models` lisent la même configuration SQLite et le même
  trousseau que l’application.
- `glm automations run` exécute le prompt avec le modèle du profil (ou le
  modèle actif) **sans outils**, journalise dans `automation_runs` et
  n’enfile rien pour le démon de l’application.

## Import de conversations

Formats reconnus automatiquement :

- **ChatGPT** : `conversations.json` (arbre `mapping`, `current_node`), seule
  la branche courante est importée ; messages `system`, `tool` et contenus non
  texte ignorés.
- **Claude** : `conversations.json` avec `chat_messages` (`sender`, `text` ou
  `content[]`), dates ISO.
- **GLM Desktop** : export JSON existant (`conversations[].session/messages`).

Chaque conversation devient une session locale ; messages ordonnés et
normalisés `user` / `assistant`. Métadonnées source conservées dans
`imported_conversations` (sans secret) ; un fichier réimporté ne crée aucun
doublon et l’UI affiche un badge « déjà importée ».

## Qualité, tests et accessibilité

- **`pnpm check`** enchaîne : typecheck TypeScript, Vitest, `cargo fmt
  --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, puis Playwright E2E.
- État vérifié v2.11.0 : **253 tests Vitest / 58 fichiers** ; workspace Rust
  **487 passés / 23 ignorés** ; **30 tests E2E / 11 fichiers**.
- **E2E** déterministes et hors ligne : layout 4 résolutions (1024×680 →
  1920×1080), chat et streaming SSE contre un mini-serveur mock
  OpenAI-compatible local, connexions (dont cycle 401 → réessayer →
  déconnecter avec journal), sauvegarde/restauration stateful, palette
  10 sources et lancement ArtCraft, ArtCraft, sous-agents, tableaux, liens,
  budget, accessibilité.
- **Accessibilité** : axe-core (WCAG 2 A/AA + 2.1 A/AA) sur accueil, chat,
  connexions et réglages → **0 violation** ; piège de focus Tab/Shift+Tab dans
  les modales et la palette avec retour du focus au déclencheur.
- **Sécurité chaîne d’approvisionnement** : `cargo audit` (0 vulnérabilité ;
  2 avertissements « unmaintained » tolérés : `chrono`, `ttf-parser`),
  `cargo deny check` (advisories/bans/licenses/sources OK),
  `pnpm audit --prod` sans vulnérabilité connue ; Dependabot groupé, sans
  automerge.
- Preuves, commandes et limites détaillées : [docs/CHANGELOG.md](docs/CHANGELOG.md).

## Prérequis

Pour construire et exécuter sur Arch / Omarchy :

```bash
sudo pacman -S --needed base-devel rust nodejs pnpm gtk3 webkit2gtk-4.1 \
  libsoup3 bubblewrap wl-clipboard grim slurp tesseract poppler ollama \
  piper pipewire-tools gnome-keyring

# OCR français (optionnel)
sudo pacman -S --needed tesseract-data-fra

# Rust si absent
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
```

## Développement

```bash
pnpm install       # dépendances JS du monorepo
pnpm dev           # UI seule dans le navigateur
pnpm tauri dev     # application complète (Tauri + Wayland)

pnpm typecheck
pnpm test          # Vitest (UI)
pnpm e2e           # Playwright, Chrome système/Chromium, 30 tests
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

Tout-en-un : `pnpm check` (nécessite `cargo` dans le `PATH`) ; la suite E2E
est exécutée en dernier. Les échecs et captures E2E sont archivés dans
`apps/desktop/e2e-artifacts/`. Pour construire l’AppImage :
`pnpm tauri build --bundles appimage` ; pour le paquet Arch :
`makepkg -f --nodeps`.

**Génération locale (optionnelle)** : lancez ComfyUI sur
`http://127.0.0.1:8188` ou Automatic1111 avec `--api` sur
`http://127.0.0.1:7860` ; sans ces services, galerie, OCR et providers cloud
restent utilisables.

**Tests réels ArtCraft** : exécutés si les binaires ArtCraft sont installés
(`cargo test -p glm-desktop artcraft::tests::real_mcp_smoke_for_installed_apps
-- --nocapture`) ; ignorés explicitement en CI lorsqu’ils sont absents.

## Architecture

```
apps/desktop/          Tauri 2 + React 19 (UI + src-tauri Rust)
crates/                glm-core, glm-llm, glm-server, glm-connect, glm-agents,
                       glm-mcp, glm-memory, glm-voice, glm-tools, glm-avatars, glm-cli
packages/ui            tokens CSS « Graphite Aurora »
packages/shared        types IPC partagés
packaging/             .desktop, clé GPG de signature
docs/                  ARCHITECTURE, DESIGN, ADAPTERS, ARTCRAFT, OMARCHY,
                       DECISIONS, PERFORMANCE, PROVIDERS, RELEASE, CHANGELOG
```

- **Rust** : providers LLM, serveur HTTP local, outils sandboxés `bwrap`, MCP
  client/serveur, SQLite (migrations v23, FTS5, RAG, sauvegarde/restauration),
  flotte et worktrees, connecteurs, voix, ArtCraft (registre, processus, MCP,
  artefacts), sécurité.
- **TypeScript** : UI React, stores Zustand, i18n fr/en, design system,
  palette, E2E Playwright.
- IPC Tauri typé et événements temps réel (streaming, agents, tâches,
  connexions, artefacts ArtCraft).
- Détails : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Documentation

- [ARCHITECTURE](docs/ARCHITECTURE.md) — crates, flux de données, serveur
  local, ArtCraft, migration v23, palette, sauvegarde
- [ARTCRAFT](docs/ARTCRAFT.md) — intégration native des 17 apps, interfaces
  MCP, sécurité, artefacts, limites
- [PROVIDERS](docs/PROVIDERS.md) — providers, tool-calling, connecteurs (11)
- [ADAPTERS](docs/ADAPTERS.md) — 24 adaptateurs d’agents de la flotte
- [PERFORMANCE](docs/PERFORMANCE.md) — budgets et mesures réelles v2.11.0
- [DESIGN](docs/DESIGN.md) — design system Graphite Aurora
- [OMARCHY](docs/OMARCHY.md) — intégration Hyprland, raccourcis, notifications
- [PACKAGING](packaging/README.md) — paquet Arch local et AppImage
- [RELEASE](docs/RELEASE.md) — clés, signature, publication et vérification
- [DECISIONS](docs/DECISIONS.md) — choix techniques et arbitrages
- [SÉCURITÉ](SECURITY.md) — politique de sécurité et signalement privé
- [CONTRIBUER](CONTRIBUTING.md) — setup, conventions, guides d’extension,
  process de release
- [CHANGELOG](docs/CHANGELOG.md) — historique et preuves détaillées

## Limites connues

- **Canaux pris en charge** : paquet Arch local et AppImage uniquement.
- **ArtCraft Studio** n’est pas installée sur cette machine : carte dédiée
  « non détectée » + guide d’installation, aucun outil MCP simulé. Le mode
  fenêtre live via la passerelle `craft-ai-mcp` reste désactivé tant que le
  réglage Launcher correspondant n’est pas activé et confirmé ; l’intégration
  utilise les serveurs MCP headless officiels. Les apps communautaires
  (SolidCraft, MailCraft, NoteCraft) sont hors périmètre des 17 apps ArtCraft.
  Voir [docs/ARTCRAFT.md](docs/ARTCRAFT.md).
- **Paramètres d’échantillonnage** : les pénalités et `seed` ne sont pas
  supportés par tous les protocoles ; refus 400 plutôt qu’ignorés. Anthropic
  refuse `temperature` + `top_p` simultanément (erreur amont relayée).
- **Outils via l’API locale** : `tools`/`tool_choice` sont validés et relayés
  au provider (allowlist, liste noire prioritaire, refus
  `tools_not_enabled`/`tool_blocked`), mais le serveur n’exécute jamais
  l’outil.
- **Sauvegardes avec secrets** : les bundles incluant les secrets les stockent
  en clair dans le ZIP (avertissement + confirmation explicite) ; ils ne sont
  pas chiffrés. Les secrets ne sont restaurés que sur second opt-in.
- **E2E** : la suite navigateur utilise Chrome système/Chromium et des mocks
  locaux déterministes ; elle ne remplace pas les tests Rust/Tauri ni les
  providers réels. Les tests réels ArtCraft nécessitent les binaires installés.
- **Import** : seuls les trois formats documentés sont reconnus ; pièces
  jointes, images et tool calls des exports ne sont pas réimportés ; les dates
  absentes retombent sur la date d’import.

## Contribuer

Les rapports de bug et suggestions passent par les
[issues](https://github.com/actionazero/glm-desktop/issues) et les modèles
GitHub. Pour une contribution : lire [CONTRIBUTING.md](CONTRIBUTING.md), fork,
branche, `pnpm check`, puis pull request. Les vulnérabilités se signalent en
privé via [SECURITY.md](SECURITY.md). Aucun secret ne doit être commité.

## Licence

[MIT](LICENSE).
