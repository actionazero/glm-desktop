# GLM Desktop

[![CI](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml/badge.svg)](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/actionazero/glm-desktop)](https://github.com/actionazero/glm-desktop/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Assistant IA local pour Linux, pensé pour Omarchy et BigLinux (KDE Plasma).** Chat multi-providers,
bots compagnons, flotte d'agents de code, MCP, Computer Use, voix, RAG, images,
automatisations, serveur local compatible OpenAI, CLI `glm`, sauvegarde
complète et palette **Ctrl+K**. Interface **Tauri 2 + React 19**, sans
télémétrie ni compte.

> **Local-first, privé par défaut.** Rien ne quitte la machine sans un provider
> activé ou une action approuvée. Les clés API et les jetons restent dans le
> trousseau système (Secret Service), jamais dans la base.

![Accueil de GLM Desktop](docs/screenshots/hero.png)

## L'essentiel

- **Chat multi-providers** — Ollama local, OpenAI-compatible, Anthropic et
  Google Gemini : streaming, raisonnement, Markdown/GFM, code Shiki, Mermaid,
  pièces jointes, budgets, contexte Ollama réglable et modes d'effort.
- **Données maîtrisées** — bundle `.glmbackup` unique (snapshot SQLite par API
  backup, manifeste + SHA256), secrets exclus par défaut et confirmés
  explicitement, restauration avec dry-run **Écraser / Fusionner / Dupliquer**,
  compteurs vérifiés, sauvegardes automatiques avant
  migration et Doctor Données.
- **Agents et outils** — flotte de 23 adaptateurs headless (23 routables,
  7 validés, sonde réelle `glm doctor agents --deep`), sous-agents spécialisés,
  bots compagnons (Dots) délégables comme sous-agents (`delegate_to_bot`),
  worktrees Git isolés, 11 serveurs MCP préconfigurés dont Context7,
  Sequential Thinking, Memory, Fetch, Git et Time, MCP stdio/HTTP/SSE
  (protocole 2025-06-18), Computer Use Wayland, automatisations, bibliothèque
  de prompts et Studio Git.
- **38 compétences intégrées** — développement, analyse, rédaction/pédagogie,
  déclenchées par correspondance nom/description/mots-clés (SQL, regex,
  performance web, API REST, Docker, SEO, accessibilité, veille, formation,
  automatisation CLI, résolution mathématique, veille technologique, etc.).
- **RAG, images et voix** — documents locaux (PDF, Office, EPUB, HTML…),
  recherche hybride BM25 + embeddings, auto-RAG optionnel en conversation avec
  sources, génération locale ComfyUI/A1111 ou cloud opt-in (OpenAI, Gemini,
  OpenRouter) avec découverte des modèles, OCR, dictée Superwhisper et synthèse
  Piper.
- **Galerie réseaux sociaux** — 24 formats officiels avec zones sûres,
  recadrage exact, déclinaison multi-réseaux en arrière-plan, enrichissement
  du prompt, guides d'affichage et exports PNG/JPEG/ZIP locaux.
- **Mémoire, coûts et fiabilité** — rappel sémantique des souvenirs (RRF),
  tableau de bord des coûts 30 jours avec budgets mensuels par provider,
  fiabilité des adaptateurs et recommandation de mission.
- **Capacités agent YouTube et Studio vidéo** — gestion de chaîne et
  publication YouTube, production de vidéos de présentation avec voix off,
  sous-titres et miniature, et plugins déclaratifs, sans nouvelle interface :
  tout se pilote en conversation, en CLI `glm` ou via MCP.
- **Sécurité et confiance** — approbations révocables, liste noire prioritaire,
  sandbox `bwrap`, défense anti prompt-injection (contenus externes encapsulés,
  politique `log`/`strict`), cloud désactivable, aucune télémétrie ; releases
  signées GPG et Minisign ; secrets au trousseau uniquement.
- **Palette Ctrl+K** — 9 sources groupées (conversations, messages, documents,
  bots, compétences, connecteurs, automatisations, prompts, réglages), sans
  nouvel index, moins de 100 ms.
- **Qualité mesurée** — `pnpm check` vert : 312 tests Vitest / 71 fichiers,
  650 tests Rust passés (24 ignorés), 38 tests E2E / 11 fichiers ; axe-core : **0 violation**
  sur les 14 vues auditées, ESLint strict + Prettier.

## Captures

| | |
|---|---|
| ![Accueil](docs/screenshots/hero.png) | ![Conversation](docs/screenshots/chat.png) |
| ![Palette Ctrl+K](docs/screenshots/palette.png) | ![Botothèque](docs/screenshots/bots.png) |
| ![Connexions](docs/screenshots/connections.png) | ![Réglages](docs/screenshots/settings.png) |

## Installation

Seuls le **paquet Arch local** et l'**AppImage** sont pris en charge.

```bash
# Arch / Omarchy / BigLinux — paquet local
makepkg -f --nodeps
pkexec pacman -U glm-desktop-2.16.11-1-x86_64.pkg.tar.zst
glm --version        # glm 2.16.11
glm doctor           # diagnostic matériel, Ollama, agents, outils

# AppImage
chmod +x GLM-Desktop_2.16.11_amd64.AppImage
./GLM-Desktop_2.16.11_amd64.AppImage
```

Prérequis Arch / BigLinux : `base-devel rust nodejs pnpm gtk3 webkit2gtk-4.1
libsoup3`, plus `bubblewrap`, `wl-clipboard`, `tesseract`, `poppler`, `ollama`,
`whisper-cpp`, `gnome-keyring`, ainsi que `ffmpeg` et `librsvg` pour le Studio
vidéo (TTS Piper via `uv tool install piper-tts` ou le paquet BigLinux
`piper-tts-bin`, `edge-tts` optionnel). Captures d'écran : `spectacle` +
`xdg-desktop-portal-kde` sur BigLinux/KDE Plasma ; `grim` + `slurp` +
`xdg-desktop-portal-hyprland` sur Omarchy/Hyprland. Computer Use clavier et
pointeur : `wtype` + `wlrctl` (AUR) sous Hyprland/wlroots uniquement (non pris
en charge par KWin). Détails : [docs/BIGLINUX.md](docs/BIGLINUX.md) et
[docs/OMARCHY.md](docs/OMARCHY.md) — voir aussi
[Prérequis](#développement).

### Vérifier les téléchargements

Clé de signature : `166A0B192E8AD055CAFF87104E658590796DC912`
(`Action Azero <actionazero@gmail.com>`, clé publique dans
[packaging/glm-desktop-signing.asc](packaging/glm-desktop-signing.asc)).

```bash
gpg --import packaging/glm-desktop-signing.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS
gpg --verify glm-desktop-2.16.11-1-x86_64.pkg.tar.zst.asc \
  glm-desktop-2.16.11-1-x86_64.pkg.tar.zst
```

L’updater intégré vérifie en plus une signature **Minisign** avec la clé
publique embarquée avant d’accepter un paquet.

## Démarrage rapide

1. Lancez GLM Desktop et choisissez un modèle dans la pastille en haut
   (`ollama pull qwen3:8b` pour un modèle local).
2. **Réglages → Modèles & Providers** : ajoutez un provider cloud (clé dans le
   trousseau) ou ajustez le contexte Ollama.
3. **Réglages → Données** : exportez un bundle `.glmbackup` ou restaurez une
   sauvegarde avec dry-run.
4. **Ctrl+K** : palette globale pour retrouver sessions, messages, documents,
   bots, compétences, connecteurs, automatisations, prompts et réglages.

## Capacités agent : YouTube & Studio vidéo

Une phrase dans la conversation suffit : « gère ma chaîne YouTube », « publie
cette vidéo en privé avec une bonne description » ou « génère une vidéo de
présentation professionnelle de 60 à 90 secondes sur … ». L'agent utilise les
compétences intégrées `youtube-manager` et `video-producer` et les serveurs
MCP `glm-youtube` / `glm-studio` ; **aucune nouvelle interface** n'est
ajoutée et les **approbations standard restent inchangées** (publication
privée par défaut, `public`/`publish_at` exigent une confirmation explicite
dans le chat).

- **Prérequis Studio vidéo** : `ffmpeg`/`ffprobe`, `librsvg`
  (`rsvg-convert`) et un moteur TTS — la voix Piper locale de l'application
  (`piper` + voix `.onnx`) est utilisée en priorité, `edge-tts` reste
  optionnel. `glm doctor` affiche l'état des lignes `Studio`.
- **Prérequis YouTube** : créer un projet Google Cloud, activer **YouTube
  Data API v3** et **YouTube Analytics API**, créer un client OAuth de type
  **Application de bureau**, puis lancer
  `glm youtube login --client <chemin/client.json>`. `glm youtube status`
  affiche la chaîne, les scopes et la validité du jeton ; `glm youtube logout`
  supprime les jetons. Le client OAuth et les jetons restent dans le Secret
  Service (jamais en SQLite).
- **CLI utile** : `glm doctor`, `glm youtube status`,
  `glm plugins list|check|install|remove`, `glm mcp serve-youtube`,
  `glm mcp serve-studio`. Formats détaillés :
  [docs/STORYBOARD.md](docs/STORYBOARD.md) et
  [docs/PLUGIN_GUIDE.md](docs/PLUGIN_GUIDE.md).
- **Plugins de capacité** : un dossier `plugin.json` déclaratif ajoute des
  compétences et des serveurs MCP sans recompiler ni toucher à l'interface ;
  exemple fonctionnel `examples/plugin-hello`.

## Fonctionnalités en détail

- **Chat** : sessions SQLite, édition, régénération, branchement, recherche
  hybride, export Markdown/HTML/PDF ; fournisseurs préconfigurés (DeepSeek,
  OpenRouter, Mistral, xAI, Groq, Together, LM Studio, vLLM/llama.cpp,
  Ollama…). Voir [docs/PROVIDERS.md](docs/PROVIDERS.md).
- **Agents** : 23 adaptateurs de flotte, routage fournisseur/modèle vérifié,
  sous-agents à budget strict, MCP, Computer Use, Mission Control, tâches
  d’arrière-plan. Voir [docs/ADAPTERS.md](docs/ADAPTERS.md).
- **Documents et recherche** : RAG hybride local (PDF, DOCX, PPTX, XLSX/ODS,
  EPUB, HTML, TXT, Markdown, CSV, code), `rag_search`, `web_search` DeepSeek
  et `web_fetch` avec anti-SSRF et approbation réseau.
- **Images et voix** : ComfyUI/A1111 local ou cloud opt-in (OpenAI, Gemini, OpenRouter) avec détection des modèles disponibles, galerie et studio réseaux sociaux, OCR tesseract ; dictée Superwhisper, Piper, VAD et conversation continue.
- **Données** : bundle `.glmbackup`, Doctor Données, sauvegardes
  pré-migration avec rotation 3, restauration sécurisée. Voir
  [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
- **Serveur local compatible OpenAI** : `GET /health`, `GET /v1/models`,
  `POST /v1/chat/completions` (JSON/SSE), `POST /v1/completions`,
  `POST /v1/embeddings` (256 dimensions, repli local lexical) ; écoute
  `127.0.0.1`, jeton Bearer optionnel, paramètres d’échantillonnage validés,
  `tools`/`tool_choice` relayés au provider sans jamais exécuter d’outil
  (allowlist explicite, liste noire prioritaire).
- **CLI `glm`** : `doctor`, `doctor benchmark`, `models`, `chat`, `serve`,
  `conversations import|list`, `automations list|run`, `prompts list|export`.
  Voir `glm help`.
- **Import** : ChatGPT (`conversations.json`), Claude (`chat_messages`) et GLM
  Desktop ; aperçu, doublons ignorés, métadonnées source conservées.
- **Studio Git** : explorateur, CodeMirror 6, diff unifié/côte à côte,
  branches, blame et stash ; secrets et dossiers de build exclus.

### Galerie — réseaux sociaux

La Galerie propose un catalogue unique de 24 presets (Instagram, TikTok, YouTube, X, LinkedIn, Facebook, Pinterest, Threads, carrés génériques et Personnalisé) avec recherche, favoris persistés et aperçu au bon ratio. La génération adapte le prompt au réseau (« Adapter au réseau »), applique un recadrage couverture exact avec ancrage et garde-fou d'upscale à 110 %, puis conserve les métadonnées (plateforme, preset, prompt utilisé) par image. Les déclinaisons multi-réseaux passent par une file en arrière-plan (dérivation ou régénération, progression, annulation, reprise silencieuse), avec zones sûres superposables, export PNG/JPEG/ZIP nommé `<plateforme>-<preset>-<slug>` et outil agent `generate_image` acceptant un `preset`.

## Qualité et sécurité

- `pnpm check` : `pnpm lint` (ESLint strict + Prettier), typecheck,
  **306 Vitest / 70 fichiers**, `cargo fmt --check`, clippy `-D warnings`,
  **637 tests Rust passés / 24 ignorés**, **38 E2E / 11 fichiers** (mocks
  locaux déterministes : streaming SSE, connecteurs, sauvegarde stateful,
  palette, galerie réseaux sociaux, axe-core et clavier).
- **Acceptation** : axe-core WCAG 2/2.1 A/AA sur accueil, chat, connexions et
  réglages → **0 violation** ; piège de focus Tab/Shift+Tab dans les modales et
  la palette avec retour au déclencheur.
- **Audits** : `cargo audit` 0 vulnérabilité (2 avertissements « unmaintained »
  tolérés : `chrono`, `ttf-parser`), `cargo deny check` OK,
  `pnpm audit --prod` sans vulnérabilité connue.
- **Sécurité** : politique complète dans [SECURITY.md](SECURITY.md)
  (signalement privé GitHub Security Advisories, délais 72 h / 7 jours,
  périmètre et hors périmètre). Conventions et process de release :
  [CONTRIBUTING.md](CONTRIBUTING.md).

## Développement

```bash
# Prérequis Arch / Omarchy (remplacer grim/slurp par spectacle sous BigLinux/KDE Plasma)
sudo pacman -S --needed base-devel rust nodejs pnpm gtk3 webkit2gtk-4.1 \
  libsoup3 bubblewrap wl-clipboard grim slurp tesseract poppler ollama \
  whisper-cpp gnome-keyring wtype
sudo pacman -S --needed spectacle xdg-desktop-portal-kde   # BigLinux / KDE Plasma
# Computer Use clavier/pointeur (Wayland wlroots/Hyprland uniquement ; X11 et KWin non pris en charge)
yay -S --needed wlrctl                     # pointeur Wayland (AUR)
sudo pacman -S --needed tesseract-data-fra   # OCR français (optionnel)
# TTS Piper : uv tool install piper-tts     # installe ~/.local/bin/piper

pnpm install
pnpm dev           # UI seule dans le navigateur
pnpm tauri dev     # application complète (Tauri + Wayland)
pnpm check         # typecheck + Vitest + fmt + clippy + tests Rust + E2E
pnpm e2e           # Playwright (Chrome système ou Chromium)
```

Build : `pnpm tauri build --bundles appimage` pour l’AppImage ;
`makepkg -f --nodeps` pour le paquet Arch local.

## Architecture

```
apps/desktop/     Tauri 2 + React 19 (UI + backend Rust)
crates/           glm-core, glm-llm, glm-server, glm-connect, glm-agents,
                  glm-mcp, glm-memory, glm-voice, glm-tools, glm-cli,
                  glm-youtube, glm-studio, glm-plugins
                  (le rendu des avatars Dot vit côté UI TypeScript)
packages/ui       tokens Graphite Aurora
packages/shared   types IPC
packaging/        .desktop, clé GPG de signature
docs/             architecture, providers, adapters, performances, release, changelog
```

SQLite **schéma v31** (migrations idempotentes, FTS5, RAG, sauvegarde) ;
secrets dans le Secret Service ; outils sandboxés `bwrap`. Détails :
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Documentation

- [PROVIDERS](docs/PROVIDERS.md) — providers, tool-calling, 11 connecteurs
- [ADAPTERS](docs/ADAPTERS.md) — 23 adaptateurs de la flotte (généré depuis le registre)
- [ARCHITECTURE](docs/ARCHITECTURE.md) — crates, flux, serveur local, données, palette
- [STORYBOARD](docs/STORYBOARD.md) — format storyboard, rendu et sortie du Studio vidéo
- [PLUGIN_GUIDE](docs/PLUGIN_GUIDE.md) — plugins déclaratifs, permissions et exemple
- [PERFORMANCE](docs/PERFORMANCE.md) — mesures réelles et optimisations 2.12
- [DESIGN](docs/DESIGN.md) — design system Graphite Aurora
- [OMARCHY](docs/OMARCHY.md) — intégration Hyprland, raccourcis, notifications
- [BIGLINUX](docs/BIGLINUX.md) — intégration KDE Plasma (BigLinux), fenêtres KWin, captures Spectacle, limites KWin
- [PACKAGING](packaging/README.md) — paquet Arch local et AppImage
- [RELEASE](docs/RELEASE.md) — clés, signatures, publication et vérification
- [DECISIONS](docs/DECISIONS.md) — choix techniques
- [SÉCURITÉ](SECURITY.md) · [CONTRIBUER](CONTRIBUTING.md) · [CHANGELOG](docs/CHANGELOG.md)

## Limites connues

- **Canaux pris en charge** : paquet Arch local et AppImage uniquement.
- **Secrets des bundles** : inclus uniquement sur demande explicite, stockés en
  clair dans le ZIP (avertissement et confirmation), non chiffrés ; restauration
  sur second opt-in.
- **API locale** : le serveur relaie `tools`/`tool_choice` mais n’exécute
  jamais d’outil ; `parallel_tool_calls` n’est pas interprété ; l’embedding
  local est lexical, pas un modèle neuronal ; Anthropic refuse
  `temperature` + `top_p` simultanément.
- **E2E** : la suite navigateur utilise des mocks locaux déterministes et ne
  remplace pas les tests Rust/Tauri ni les providers réels.
- **Import** : seuls les trois formats documentés sont reconnus ; pièces
  jointes, images et tool calls des exports ne sont pas réimportés.

## Contribuer

Issues et suggestions via les modèles GitHub ; lire
[CONTRIBUTING.md](CONTRIBUTING.md), créer une branche, lancer `pnpm check`
puis ouvrir une pull request. Vulnérabilités : signalement privé via
[SECURITY.md](SECURITY.md). Aucun secret ne doit être commité.

## Licence

[MIT](LICENSE).
