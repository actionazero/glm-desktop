# GLM Desktop

[![CI](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml/badge.svg)](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/actionazero/glm-desktop)](https://github.com/actionazero/glm-desktop/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Assistant IA local pour Linux, pensé pour Omarchy.** Chat multi-providers,
bots compagnons, flotte d'agents de code, MCP, Computer Use avec navigateur,
dictée Superwhisper et synthèse Piper — le tout dans une interface Tauri 2 +
React 19, sans télémétrie ni compte.

> **Local-first, privé par défaut.** Rien ne quitte la machine sans un provider
> explicitement activé ou une action approuvée. Les clés API restent dans le
> trousseau système, jamais dans la base.

![Accueil de GLM Desktop](docs/screenshots/hero.png)

## Points clés

- **Chat local ou cloud** : Ollama natif, OpenAI-compatible, Anthropic et Google
  Gemini ; streaming, markdown/KaTeX, blocs de code Shiki, exports, PDF.
- **Flotte d'agents** : 14 adaptateurs (OpenCode, Claude Code, Codex, Gemini…),
  worktrees Git isolés, kanban, diff, merge supervisé.
- **Studio Git & fichiers** : explorateur du dossier de travail, éditeur
  **CodeMirror 6** avec sauvegarde approuvée, viewer de diff unifié ou côte à
  côte (application/rejet de hunk), statut, graphe de branches, blame et
  stash.
- **Sous-agents** : jusqu'à 3 agents parallèles, budget propre, rapport et diff.
- **MCP complet** : stdio, HTTP streamable et SSE ; Playwright pré-configuré,
  outils découverts dynamiquement, approbation obligatoire.
- **Computer Use** : navigation, clic, capture, évaluation JS et lecture de la
  console ; aperçu navigateur intégré et boucle de vérification UI.
- **Tâches d'arrière-plan** : commandes longues sandboxées, Mission Control,
  logs et toasts de fin.
- **Voix** : dictée **Superwhisper** (Omarchy) avec repli whisper-cli, synthèse
  **Piper** avec voix détectée automatiquement, et **mode Conversation** :
  écoute continue avec VAD réglable, envoi automatique au chat, lecture
  phrase par phrase et barge-in (couper la voix en reprenant la parole).
- **Mémoire persistante** : projet, utilisateur et leçons apprises, injectées
  dans le prompt et consultables dans les réglages.
- **Documents & RAG** : bibliothèque locale (PDF, DOCX, PPTX, XLSX, EPUB, HTML,
  Markdown, CSV, texte), découpage par sections, embeddings Ollama/OpenAI ou
  repli local, recherche hybride BM25 + cosinus et citations cliquables.
- **Images & OCR** : génération locale ComfyUI/A1111 ou cloud opt-in
  (OpenAI/Imagen), galerie locale avec envoi au chat et export PNG, outil
  `generate_image`, OCR tesseract (`ocr`, PDF scannés page par page).
- **Automatisations** : déclencheurs **cron**, intervalle, connecteur et
  fichier, file d'attente persistée, historique et exécution avec approbations.
- **Sous-agents configurables** : profils dédiés (modèle, prompt système,
  outils autorisés, budget) et bibliothèque de prompts réutilisables
  importable/exportable en JSON.
- **Import de compétences par URL** : téléchargement contrôlé (`http(s)`,
  512 Kio max, redirections limitées), aperçu puis confirmation.
- **Sécurité** : classification SAFE / WRITE / DESTRUCTIVE / PRIVILEGED, liste
  noire, « Toujours autoriser » révocable et blocage des secrets.
- **UI responsive** : topbar groupée, panneau réductible, 1024→1920 px sans
  débordement ; français et anglais.

## État actuel — v1.23.0

| Domaine | État |
|---|---|
| Chat, providers et contexte Ollama (`num_ctx`) | ✅ |
| Bots Dots, mémoire et checkpoints Git | ✅ |
| Flotte, sous-agents et worktrees | ✅ |
| MCP stdio / HTTP / SSE et Computer Use | ✅ |
| Tâches d'arrière-plan, Mission Control, aperçu | ✅ |
| Dictée Superwhisper et synthèse Piper | ✅ |
| Conversation continue, VAD, barge-in et TTS streaming | ✅ |
| Bibliothèque de documents et RAG hybride | ✅ |
| Images (ComfyUI/A1111/OpenAI/Imagen), galerie et OCR | ✅ |
| Studio : explorateur, éditeur CodeMirror, diff et Git | ✅ |
| Automatisations cron/intervalle/connecteur/fichier | ✅ |
| Profils de sous-agents et bibliothèque de prompts | ✅ |
| Import de compétences par URL | ✅ |
| Sécurité, approbations et secrets | ✅ |
| Interface responsive fr/en | ✅ |

Historique détaillé : [CHANGELOG](docs/CHANGELOG.md).

## Captures

| | |
|---|---|
| ![Accueil](docs/screenshots/hero.png) | ![Chat avec outils](docs/screenshots/chat-tools.png) |
| ![Botothèque](docs/screenshots/bots.png) | ![Sélecteur de modèles](docs/screenshots/models.png) |
| ![MCP](docs/screenshots/mcp.png) | ![Compétences](docs/screenshots/skills.png) |
| ![Flotte d'agents](docs/screenshots/fleet.png) | ![Réglages](docs/screenshots/settings.png) |

Captures réelles prises sur Omarchy (Arch Linux + Hyprland).

## Téléchargement

Dernière release : **[v1.18.2](https://github.com/actionazero/glm-desktop/releases/latest)**

- `glm-desktop-1.18.2-1-x86_64.pkg.tar.zst` — paquet Arch / Omarchy ;
- `GLM-Desktop_1.18.2_amd64.AppImage` — autres distributions ;
- `SHA256SUMS` — empreintes SHA256.

### Arch / Omarchy

```bash
pkexec pacman -U glm-desktop-1.18.2-1-x86_64.pkg.tar.zst
glm doctor           # diagnostic matériel, Ollama, agents et outils
glm doctor benchmark # latence, tok/s, RAM/VRAM
```

### AppImage

```bash
chmod +x GLM-Desktop_1.18.2_amd64.AppImage
./GLM-Desktop_1.18.2_amd64.AppImage
```

## Démarrage rapide

1. Installez le paquet ou l'AppImage.
2. Lancez **GLM Desktop**, choisissez un modèle dans la pastille en haut.
3. Pour un modèle local : `ollama pull qwen2.5:1.5b` puis sélectionnez-le.
4. Ouvrez **Réglages → Modèles** pour ajouter un provider cloud (clé stockée
   dans le trousseau) ou ajuster le contexte Ollama.
5. **Réglages → Voix** : Superwhisper est détecté automatiquement ; Piper est
   utilisé pour la lecture si une voix `.onnx` est installée.
6. **Conversation** (barre latérale ou `Ctrl+Shift+V`) : démarrez l'écoute,
   parlez, GLM transcrit et répond à voix haute. Le silence de fin de parole,
   la sensibilité du VAD, la vitesse et le volume Piper se règlent dans
   Réglages → Voix.

## Conversation vocale (M11)

La vue **Conversation** transforme la dictée ponctuelle en un dialogue mains
libres :

1. **Écoute continue** — un seul `pw-record` capture le micro (16 kHz, mono) ;
   un VAD énergétique réglable découpe les segments et clôt la parole après
   300–2000 ms de silence.
2. **Transcription** — chaque segment part vers Superwhisper (ou le moteur de
   dictée configuré) et la transcription est envoyée automatiquement au chat.
3. **Réponse lue** — Piper lit la réponse **phrase par phrase pendant la
   génération**, sans attendre la fin du message.
4. **Barge-in** — si vous reprenez la parole pendant la lecture, Piper est
   interrompu (processus tué), la file de phrases est vidée et l'écoute reprend.
5. **État permanent** — la topbar affiche Écoute / Réflexion / Parole, la vue
   montre le niveau micro et la transcription en direct.

**Prérequis** : `pipewire-tools` (`pw-record`), `piper` avec une voix `.onnx`,
et Superwhisper (`superwhisper` dans le `PATH`). Un casque est recommandé :
avec des enceintes, le micro peut capter Piper et déclencher un barge-in
involontaire. Les réglages (`voice.*`) vivent dans la base locale, sans secret.

## Studio Git & fichiers (M12)

La vue **Studio** (barre latérale ou `Ctrl+Shift+G`) travaille uniquement dans
le dossier de travail choisi en haut de la fenêtre.

1. **Fichiers** — arborescence paresseuse, recherche par nom et navigation
   clavier (`↑`/`↓`, `←`/`→`, `Entrée`). Les dossiers de build et les secrets
   (`.env`, `.ssh`, clés) ne sont jamais listés ni lus.
2. **Aperçu et édition** — images en data URL, binaires signalés, textes
   ouverts dans **CodeMirror 6** (coloration, pliage, `Ctrl+S`). L'indicateur
   « Modifié » précède une sauvegarde qui passe par le bac à sable des outils
   et une confirmation ; un fichier modifié entre-temps est refusé.
3. **Diff** — vue unifiée ou côte à côte, navigation par hunk, compteur
   `+ajouts −suppressions`. Sur un diff du dossier de travail, chaque hunk
   peut être appliqué ou rejeté après confirmation ; les diffs de la flotte et
   des sous-agents s'ouvrent ici en lecture seule.
4. **Git** — statut porcelain (branche, avance/retard, indexé, non suivi,
   conflits), graphe `git log --graph`, branches locales et distantes, blame
   par fichier et stash (push/pop confirmés).

Depuis le chat, le bouton **Ouvrir dans le Studio** d'un bloc de code crée un
tampon éditable ; il suffit d'indiquer un chemin relatif au dossier de travail
pour l'enregistrer.

## Prérequis

```bash
# Build
sudo pacman -S --needed base-devel rust nodejs pnpm gtk3 webkit2gtk-4.1 \
  libsoup3 bubblewrap wl-clipboard grim slurp tesseract poppler ollama \
  piper pipewire-tools
# Superwhisper (Omarchy) fournit la dictée : superwhisper dans le PATH

# OCR français (optionnel, eng est suffisant par défaut)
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
pnpm test          # vitest (UI)
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

Tout-en-un : `pnpm check` (nécessite `cargo` dans le `PATH`).
Pour construire l'AppImage : `pnpm tauri build --bundles appimage`.
Pour le paquet Arch : `makepkg -si`.

**Génération locale (optionnelle)** : lancez ComfyUI sur
`http://127.0.0.1:8188` (checkpoint dans Réglages → Images) ou Automatic1111
avec `--api` sur `http://127.0.0.1:7860`. Sans ces services, la galerie, l'OCR
et les providers cloud restent utilisables.

## Fonctionnalités

### Chat et providers

- Ollama natif (`/api/chat`), OpenAI-compatible, Anthropic et Google Gemini.
- Streaming token par token, raisonnement repliable, markdown GFM, tableaux,
  KaTeX, blocs de code Shiki, copie et retour à la ligne.
- Sessions SQLite, édition, régénération, branche de conversation, recherche,
  export Markdown / HTML / PDF.
- Sélecteur groupé par provider (local / cloud / personnalisé), recherche,
  épingles, contexte, prix et budget quotidien.
- **Contexte Ollama** : `options.num_ctx` configurable par fournisseur
  (32 768 par défaut) ; agrandissement automatique en cas de contexte dépassé.

### Bots, mémoire et artifacts

- **Botothèque** : bots GLM, Coder et Researcher, personas dédiées, avatars
  procéduraux, bots personnalisés.
- **Mémoire persistante** : mémoire projet, préférences utilisateur et leçons
  apprises ; recherche FTS5, injection dans le prompt, gestion dans les
  réglages.
- **Checkpoints Git** avant modification et restauration en un clic.
- **Artifacts** : HTML, SVG, Mermaid et graphiques dans un panneau latéral
  sandboxé, export HTML / Markdown / PNG.

### Documents et RAG

- **Bibliothèque locale** : ingestion PDF, DOCX, PPTX, XLSX/ODS, EPUB, HTML,
  TXT, Markdown, CSV et code. Extraction du texte et des métadonnées (titre,
  taille, pages/chapitres quand le format le permet), quota de corpus réglable.
- **Découpage** par titres et paragraphes (~800 tokens, chevauchement 15 %),
  avec métadonnées fichier, page et section.
- **Embeddings configurables** : Ollama local (`nomic-embed-text`) par défaut,
  OpenAI-compatible (`text-embedding-3-small`) avec clé lue dans le trousseau,
  et repli local déterministe (tokens/trigrammes) si le provider est
  indisponible. Cache par hash d'extrait et batching.
- **Recherche hybride** BM25 FTS5 + cosinus, fusion RRF, top-k réglable
  (défaut 8). Les vecteurs `f32` sont stockés en BLOB dans SQLite ; sqlite-vec
  reste optionnel et n'est pas requis.
- **Vue Documents** : ajout par dialogue ou glisser-déposer, statut et nombre
  d'extraits, réindexation, suppression, recherche avec sources cliquables et
  consommation du quota.
- **Outil agent `rag_search`** (SAFE) et injection optionnelle des meilleurs
  passages dans le prompt système ; les sources apparaissent dans le journal
  d'outils et sous le message.

### Images, galerie et OCR

- **Génération locale** : **ComfyUI** (workflow txt2img minimal, polling
  `/history`, récupération `/view`) et **Automatic1111**
  (`/sdapi/v1/txt2img`), sans aucun envoi réseau externe.
- **Génération cloud opt-in** : **OpenAI** (`/v1/images/generations`,
  `gpt-image-1` par défaut) et **Gemini/Imagen** (`:predict`,
  `imagen-3.0-generate-002`). Désactivée par défaut, clé lue dans le trousseau,
  approbation demandée à chaque appel d'outil.
- **Outil agent `generate_image(prompt, size)`** : local direct, cloud avec
  approbation. Taille bornée 256–2048 (pas de 64), chemin et provider renvoyés,
  image enregistrée dans la galerie.
- **Galerie** (barre latérale) : grille responsive, prompt, provider,
  dimensions, date, favoris, filtre par provider, export PNG, suppression,
  ouverture et **envoi direct dans le chat**. Les PNG sont nommés par date et
  empreinte dans `~/.local/share/glm-desktop/images/` ; les fichiers déposés
  dans ce dossier sont importés.
- **OCR généralisé** : outil agent `ocr(image_path, lang)` (SAFE, tesseract
  `fra+eng` par défaut, langues repliées sur celles installées). Les PDF scannés
  sans texte sont OCRisés page par page (`pdftoppm`/`pdftocairo`, 200 dpi) puis
  ingérés dans la bibliothèque RAG.
- **Vision des pièces jointes** : les images du composer partent vers le modèle
  multimodal actif, sinon vers `vision.provider`/`vision.model` configuré dans
  Réglages → Images.

### Agents, flotte et MCP

- Flotte de 14 adaptateurs headless avec worktrees Git isolés, kanban, diff,
  merge supervisé et tests avant intégration.
- Sous-agents `spawn_subagent`, `wait_subagent`, `subagent_status`,
  `cancel_subagent` ; vue d'orchestration temps réel.
- Serveur MCP intégré (`glm-desktop --mcp`) et clients stdio / HTTP / SSE.
- Outils MCP soumis à approbation, avec liste noire et blocage des arguments
  référençant un secret.

### Computer Use et arrière-plan

- Playwright MCP pré-configuré : `browser_navigate`, `browser_click`,
  `browser_screenshot`, `browser_evaluate`, `browser_get_console_logs`.
- Captures analysées par le modèle vision actif ou un modèle de secours.
- Vérification UI : serveur local, navigation, capture, console.
- `run_in_background` et `check_background_task` pour les commandes longues.
- **Mission Control** (Ctrl+Maj+T), aperçu navigateur (Ctrl+Maj+U) et toasts.

### Voix

- **Dictée** : Superwhisper d'Omarchy (`transcribe` + `read`), micro sélectionné
  dans Superwhisper, repli whisper-cli ou commande personnalisée.
- **Synthèse** : Piper local, voix `.onnx` détectée dans
  `~/.local/share/glm-desktop/tts/voices/`, bouton de test et lecture
  automatique.
- WAV finalisé proprement avant transcription (SIGINT), messages d'erreur clairs.

### Sécurité et confidentialité

- Classification des outils : SAFE, WRITE, DESTRUCTIVE, PRIVILEGED.
- Approbations ponctuelles, session ou persistantes, révocables.
- Liste noire par défaut pour shell, écritures, réseau et outils MCP.
- Clés API et jetons dans le Secret Service (gnome-keyring / KWallet).
- Blocage des chemins sensibles (`.env`, `.ssh`, `*.pem`, `*.key`).
- Aucune télémétrie ; cloud désactivable globalement.

## Raccourcis

| Raccourci | Action |
|---|---|
| `Ctrl + ,` | Réglages |
| `Ctrl + L` | Composer |
| ``Ctrl + ` `` | Terminal |
| `Ctrl + Shift + P` | Sélecteur de modèle |
| `Ctrl + Shift + M` | MCP |
| `Ctrl + Shift + K` | Compétences |
| `Ctrl + Shift + W` | Recherche web |
| `Ctrl + Shift + C` | Connexions |
| `Ctrl + Shift + F` | Flotte |
| `Ctrl + Shift + G` | Studio |
| `Ctrl + Shift + T` | Tâches / Mission Control |
| `Ctrl + Shift + U` | Aperçu navigateur |
| `Ctrl + Shift + N` | Nouvelle conversation / mission |

Liste complète dans Réglages → Raccourcis.

## Architecture

```
apps/desktop/          Tauri 2 + React 19 (UI + src-tauri Rust)
crates/                glm-core, glm-llm, glm-agents, glm-mcp,
                       glm-memory, glm-voice, glm-tools, glm-avatars
packages/ui            tokens CSS « Graphite Aurora »
packages/shared        types IPC partagés
docs/                  ARCHITECTURE, DESIGN, ADAPTERS, OMARCHY,
                       DECISIONS, PERFORMANCE, CHANGELOG
```

- Rust : providers LLM, outils sandboxés, MCP, SQLite, worktrees, connecteurs,
  sécurité, voix.
- TypeScript : UI React, stores Zustand, i18n fr/en, design system.
- IPC Tauri typé, événements temps réel pour le streaming, les agents et les
  tâches.

## Documentation

- [ARCHITECTURE](docs/ARCHITECTURE.md) — crates, flux de données, IPC
- [DESIGN](docs/DESIGN.md) — design system Graphite Aurora
- [ADAPTERS](docs/ADAPTERS.md) — adaptateurs de CLIs d'agents
- [OMARCHY](docs/OMARCHY.md) — intégration Hyprland, raccourcis, notifications
- [DECISIONS](docs/DECISIONS.md) — choix techniques et arbitrages
- [PERFORMANCE](docs/PERFORMANCE.md)
- [CHANGELOG](docs/CHANGELOG.md)

## Contribuer

Les rapports de bug et suggestions passent par les
[issues](https://github.com/actionazero/glm-desktop/issues). Pour une
contribution : fork, branche, `pnpm check`, puis pull request. Aucun secret ne
doit être commité.

## Licence

[MIT](LICENSE).
