# GLM Desktop

[![CI](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml/badge.svg)](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/actionazero/glm-desktop)](https://github.com/actionazero/glm-desktop/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Assistant IA local pour Linux, pensé pour Omarchy — et intégré nativement à
la suite ArtCraft.** Chat multi-providers, bots compagnons, flotte d'agents de
code, MCP, Computer Use, voix, RAG, images, automatisations, serveur local
compatible OpenAI, CLI `glm`, sauvegarde complète, palette **Ctrl+K** et
**17 applications ArtCraft pilotées par leurs serveurs MCP officiels**.
Interface **Tauri 2 + React 19**, sans télémétrie ni compte.

> **Local-first, privé par défaut.** Rien ne quitte la machine sans un provider
> activé ou une action approuvée. Les clés API et les jetons restent dans le
> trousseau système (Secret Service), jamais dans la base.

![Accueil de GLM Desktop](docs/screenshots/hero.png)

## L'essentiel

- **Chat multi-providers** — Ollama local, OpenAI-compatible, Anthropic et
  Google Gemini : streaming, raisonnement, Markdown/GFM, code Shiki, Mermaid,
  pièces jointes, budgets, contexte Ollama réglable et modes d'effort.
- **ArtCraft natif** — les 17 apps Crafting détectées et pilotées par leurs
  serveurs **MCP officiels** : lancement/arrêt/logs, outils classés
  SAFE/WRITE/DESTRUCTIVE/PRIVILEGED, approbation UI obligatoire pour toute
  écriture/suppression/export, collecte d'artefacts avec provenance et carte
  dédiée ArtCraft Studio.
- **Données maîtrisées** — bundle `.glmbackup` unique (snapshot SQLite par API
  backup, manifeste + SHA256), secrets exclus par défaut et confirmés
  explicitement, restauration avec dry-run **Écraser / Fusionner / Dupliquer**,
  compteurs vérifiés (ArtCraft inclus), sauvegardes automatiques avant
  migration et Doctor Données.
- **Agents et outils** — flotte de 24 adaptateurs headless, sous-agents
  spécialisés, worktrees Git isolés, MCP stdio/HTTP/SSE, Computer Use,
  automatisations, bibliothèque de prompts et Studio Git.
- **RAG, images et voix** — documents locaux (PDF, Office, EPUB, HTML…),
  recherche hybride BM25 + embeddings, génération locale ComfyUI/A1111 ou cloud
  opt-in, OCR, dictée Superwhisper et synthèse Piper.
- **Sécurité et confiance** — approbations révocables, liste noire prioritaire,
  sandbox `bwrap`, cloud désactivable, aucune télémétrie ; releases signées
  GPG et Minisign ; secrets au trousseau uniquement.
- **Palette Ctrl+K** — 10 sources groupées (conversations, messages, documents,
  bots, compétences, connecteurs, automatisations, prompts, apps et artefacts
  ArtCraft, réglages), sans nouvel index, moins de 100 ms.
- **Qualité mesurée** — `pnpm check` vert : 253 tests Vitest, 487 tests Rust
  passés, 30 tests E2E ; axe-core : **0 violation** sur les 4 vues principales.

## Captures

| | |
|---|---|
| ![Accueil](docs/screenshots/hero.png) | ![Conversation](docs/screenshots/chat.png) |
| ![ArtCraft](docs/screenshots/artcraft.png) | ![Palette Ctrl+K](docs/screenshots/palette.png) |
| ![Botothèque](docs/screenshots/bots.png) | ![Connexions](docs/screenshots/connections.png) |

## Installation

Seuls le **paquet Arch local** et l'**AppImage** sont pris en charge.

```bash
# Arch / Omarchy — paquet local
makepkg -f --nodeps
pkexec pacman -U glm-desktop-2.11.1-1-x86_64.pkg.tar.zst
glm --version        # glm 2.11.1
glm doctor           # diagnostic matériel, Ollama, agents, outils

# AppImage
chmod +x GLM-Desktop_2.11.1_amd64.AppImage
./GLM-Desktop_2.11.1_amd64.AppImage
```

Prérequis Arch : `base-devel rust nodejs pnpm gtk3 webkit2gtk-4.1 libsoup3`,
plus `bubblewrap`, `wl-clipboard`, `grim`, `slurp`, `tesseract`, `poppler`,
`ollama`, `piper`, `pipewire-tools`, `gnome-keyring` (détail dans
[Prérequis](#développement)).

### Vérifier les téléchargements

Clé de signature : `ED67AB3D65E2C7A572B9BA4F2D88547EB61A7D92`
(`Action Azero <actionazero@gmail.com>`, clé publique dans
[packaging/glm-desktop-signing.asc](packaging/glm-desktop-signing.asc)).

```bash
gpg --import packaging/glm-desktop-signing.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS
gpg --verify glm-desktop-2.11.1-1-x86_64.pkg.tar.zst.asc \
  glm-desktop-2.11.1-1-x86_64.pkg.tar.zst
```

L’updater intégré vérifie en plus une signature **Minisign** avec la clé
publique embarquée avant d’accepter un paquet.

## Démarrage rapide

1. Lancez GLM Desktop et choisissez un modèle dans la pastille en haut
   (`ollama pull qwen3:8b` pour un modèle local).
2. **Réglages → Modèles & Providers** : ajoutez un provider cloud (clé dans le
   trousseau) ou ajustez le contexte Ollama.
3. **Réglages → ArtCraft** : vérifiez les apps détectées, configurez les
   dossiers suite/travail, puis **Ouvrir** ou **Tester** une app.
4. **Réglages → Données** : exportez un bundle `.glmbackup` ou restaurez une
   sauvegarde avec dry-run.
5. **Ctrl+K** : palette globale pour retrouver sessions, messages, documents,
   bots, compétences, connecteurs, automatisations, prompts, ArtCraft et
   réglages.

## Fonctionnalités en détail

- **Chat** : sessions SQLite, édition, régénération, branchement, recherche
  hybride, export Markdown/HTML/PDF ; fournisseurs préconfigurés (DeepSeek,
  OpenRouter, Mistral, xAI, Groq, Together, LM Studio, vLLM/llama.cpp,
  Ollama…). Voir [docs/PROVIDERS.md](docs/PROVIDERS.md).
- **ArtCraft** : 17 apps Crafting via CLI/MCP officiels headless avec racines
  confinées, cache d’outils, artefacts (fichiers et images PNG inline) et
  ouverture dans l’app d’origine. Détection, limites et preuves :
  [docs/ARTCRAFT.md](docs/ARTCRAFT.md).
- **Agents** : 24 adaptateurs de flotte, routage fournisseur/modèle vérifié,
  sous-agents à budget strict, MCP, Computer Use, Mission Control, tâches
  d’arrière-plan. Voir [docs/ADAPTERS.md](docs/ADAPTERS.md).
- **Documents et recherche** : RAG hybride local (PDF, DOCX, PPTX, XLSX/ODS,
  EPUB, HTML, TXT, Markdown, CSV, code), `rag_search`, `web_search` DeepSeek
  et `web_fetch` avec anti-SSRF et approbation réseau.
- **Images et voix** : ComfyUI/A1111 local ou cloud opt-in, galerie, OCR
  tesseract ; dictée Superwhisper, Piper, VAD et conversation continue.
- **Données** : bundle `.glmbackup` (compteurs incluant `externalTools` et
  `artcraftArtifacts`), Doctor Données, sauvegardes pré-migration avec
  rotation 3, restauration sécurisée. Voir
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

## Qualité et sécurité

- `pnpm check` : typecheck, **253 Vitest / 58 fichiers**, `cargo fmt --check`,
  clippy `-D warnings`, **487 tests Rust passés / 23 ignorés**, **30 E2E /
  11 fichiers** (mocks locaux déterministes : streaming SSE, connecteurs,
  sauvegarde stateful, palette 10 sources, ArtCraft, axe-core et clavier).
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
# Prérequis Arch / Omarchy
sudo pacman -S --needed base-devel rust nodejs pnpm gtk3 webkit2gtk-4.1 \
  libsoup3 bubblewrap wl-clipboard grim slurp tesseract poppler ollama \
  piper pipewire-tools gnome-keyring
sudo pacman -S --needed tesseract-data-fra   # OCR français (optionnel)

pnpm install
pnpm dev           # UI seule dans le navigateur
pnpm tauri dev     # application complète (Tauri + Wayland)
pnpm check         # typecheck + Vitest + fmt + clippy + tests Rust + E2E
pnpm e2e           # Playwright (Chrome système ou Chromium)
```

Tests réels ArtCraft (si les binaires sont installés) :

```bash
cargo test -p glm-desktop artcraft::tests::real_mcp_smoke_for_installed_apps -- --nocapture
```

Build : `pnpm tauri build --bundles appimage` pour l’AppImage ;
`makepkg -f --nodeps` pour le paquet Arch local.

## Architecture

```
apps/desktop/     Tauri 2 + React 19 (UI + backend Rust)
crates/           glm-core, glm-llm, glm-server, glm-connect, glm-agents,
                  glm-mcp, glm-memory, glm-voice, glm-tools, glm-avatars, glm-cli
packages/ui       tokens Graphite Aurora
packages/shared   types IPC
packaging/        .desktop, clé GPG de signature
docs/             architecture, providers, adapters, ArtCraft, performances, release, changelog
```

SQLite **schéma v23** (migrations idempotentes, FTS5, RAG, sauvegarde) ;
secrets dans le Secret Service ; outils sandboxés `bwrap`. Détails :
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Documentation

- [ARTCRAFT](docs/ARTCRAFT.md) — 17 apps, interfaces MCP, sécurité, artefacts, limites
- [PROVIDERS](docs/PROVIDERS.md) — providers, tool-calling, 11 connecteurs
- [ADAPTERS](docs/ADAPTERS.md) — 24 adaptateurs de la flotte
- [ARCHITECTURE](docs/ARCHITECTURE.md) — crates, flux, serveur local, données, palette
- [PERFORMANCE](docs/PERFORMANCE.md) — mesures réelles v2.11.1
- [DESIGN](docs/DESIGN.md) — design system Graphite Aurora
- [OMARCHY](docs/OMARCHY.md) — intégration Hyprland, raccourcis, notifications
- [PACKAGING](packaging/README.md) — paquet Arch local et AppImage
- [RELEASE](docs/RELEASE.md) — clés, signatures, publication et vérification
- [DECISIONS](docs/DECISIONS.md) — choix techniques
- [SÉCURITÉ](SECURITY.md) · [CONTRIBUER](CONTRIBUTING.md) · [CHANGELOG](docs/CHANGELOG.md)

## Limites connues

- **Canaux pris en charge** : paquet Arch local et AppImage uniquement.
- **ArtCraft Studio** n’est pas installée sur la machine de référence : carte
  « non détectée » + guide, aucun outil simulé ; le mode fenêtre live
  `craft-ai-mcp` reste désactivé tant que le réglage Launcher n’est pas activé
  et confirmé. Les apps communautaires SolidCraft, MailCraft et NoteCraft sont
  hors périmètre des 17 apps ArtCraft. Voir [docs/ARTCRAFT.md](docs/ARTCRAFT.md).
- **Secrets des bundles** : inclus uniquement sur demande explicite, stockés en
  clair dans le ZIP (avertissement et confirmation), non chiffrés ; restauration
  sur second opt-in.
- **API locale** : le serveur relaie `tools`/`tool_choice` mais n’exécute
  jamais d’outil ; `parallel_tool_calls` n’est pas interprété ; l’embedding
  local est lexical, pas un modèle neuronal ; Anthropic refuse
  `temperature` + `top_p` simultanément.
- **E2E** : la suite navigateur utilise des mocks locaux déterministes et ne
  remplace pas les tests Rust/Tauri ni les providers réels ; les tests réels
  ArtCraft nécessitent les binaires installés.
- **Import** : seuls les trois formats documentés sont reconnus ; pièces
  jointes, images et tool calls des exports ne sont pas réimportés.

## Contribuer

Issues et suggestions via les modèles GitHub ; lire
[CONTRIBUTING.md](CONTRIBUTING.md), créer une branche, lancer `pnpm check`
puis ouvrir une pull request. Vulnérabilités : signalement privé via
[SECURITY.md](SECURITY.md). Aucun secret ne doit être commité.

## Licence

[MIT](LICENSE).
