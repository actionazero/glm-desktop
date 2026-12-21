<div align="center">

<img src="apps/desktop/src-tauri/icons/128x128.png" width="96" alt="GLM Desktop" />

# GLM Desktop

**Ton assistant IA local, privé par défaut — pour Linux, Omarchy et BigLinux (KDE Plasma).**

[![CI](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml/badge.svg)](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/actionazero/glm-desktop?color=7c6bff)](https://github.com/actionazero/glm-desktop/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-34d3c8.svg)](LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24c8db.svg)](https://tauri.app/)
[![React 19](https://img.shields.io/badge/React-19-61dafb.svg)](https://react.dev/)

[**⬇️ Télécharger**](https://github.com/actionazero/glm-desktop/releases/latest) ·
[**📘 Mode d'emploi complet (PDF)**](docs/GLM-Desktop-Mode-d-emploi-complet.pdf) ·
[**🌐 Page de l'application**](https://actionazero.github.io/glm-desktop/) ·
[**📚 Documentation**](#-documentation)

</div>

![Accueil de GLM Desktop](docs/screenshots/hero.png)

> **Local-first, privé par défaut.** Rien ne quitte la machine sans un provider
> activé ou une action approuvée. Les clés API et les jetons restent dans le
> trousseau système (Secret Service), jamais dans la base. **36 compétences**,
> **9 serveurs MCP**, **18 bots prédéfinis**, **52 outils d'agent** et **23
> adaptateurs de flotte**.

## ✨ L'essentiel

| | |
|---|---|
| **💬 Chat multi-providers** | Ollama local, OpenAI-compatible, Anthropic, Google Gemini : streaming, raisonnement, Markdown/GFM, code Shiki, Mermaid, pièces jointes, budgets, contexte Ollama réglable et modes d'effort. |
| **🤖 Agents & sous-agents** | Flotte de 23 adaptateurs headless, scheduler de missions internes (`run_mission`) avec worktrees, intégration des dépendances, reprise après redémarrage, vérification déterministe et replanification, vue Missions (tâches, durées, coûts, vérification, rapport) avec guide de première mission, planificateur DAG (`plan_mission`) et vérification explicite (`verify_mission`), routage provider/modèle vérifié, sous-agents à budget strict, bots compagnons (Dots) délégables (`delegate_to_bot`), worktrees Git isolés, Mission Control, benchmark agentique multi-modèles (`--target`), runs répétés (`--repeat`) et dépôts réels (`--repo`). |
| **🔌 MCP & outils** | 9 serveurs MCP préconfigurés (Context7, Sequential Thinking, Memory, Fetch, Git, Time…), MCP stdio/HTTP/SSE, routage d'outils sécurisé (socle + `search_tools`), Computer Use Wayland (wlroots et KDE via ydotool), appels soumis à approbation. |
| **📚 36 compétences intégrées** | SQL, regex, performance web, API REST, Docker, SEO, accessibilité, veille, formation, automatisation CLI, maths, veille technologique… déclenchées par nom, description ou mots-clés. |
| **📄 Documents & RAG local** | PDF, DOCX, PPTX, XLSX/ODS, EPUB, HTML, Markdown, CSV et code : recherche hybride BM25 + embeddings, auto-RAG avec sources, OCR Tesseract, glisser-déposer. |
| **🎙️ Voix & images** | Synthèse Piper locale, dictée Whisper / Superwhisper, conversation continue (VAD), génération ComfyUI/A1111 ou cloud opt-in (OpenAI, Gemini, OpenRouter) avec découverte des modèles. |
| **🖼️ Galerie réseaux sociaux** | 24 formats officiels avec zones sûres, recadrage exact, déclinaisons multi-réseaux en file d'arrière-plan, enrichissement du prompt, guides et exports PNG/JPEG/ZIP. |
| **🧠 Mémoire, coûts & fiabilité** | Rappel sémantique des souvenirs (RRF), tableau de bord des coûts 30 jours (chat, flotte, sous-agents, orchestration), budgets mensuels par provider, fiabilité des adaptateurs et recommandation de mission. |
| **🧩 Studio Git & plugins déclaratifs** | Studio Git (CodeMirror 6, diffs, branches, blame, stash), plugins déclaratifs. |
| **🛡️ Sécurité & confiance** | Approbations révocables, liste noire prioritaire, sandbox `bwrap`, défense anti prompt-injection (`log`/`strict`), cloud désactivable, aucune télémétrie, releases signées GPG et Minisign. |
| **⚡ Palette Ctrl+K** | 9 sources groupées (conversations, messages, documents, bots, compétences, connecteurs, automatisations, prompts, réglages), moins de 100 ms. |
| **🌐 Serveur local & CLI `glm`** | API compatible OpenAI sur `127.0.0.1` (`/health`, `/v1/models`, `/v1/chat/completions`, `/v1/completions`, `/v1/embeddings`) et CLI `glm doctor`, `models`, `chat`, `serve`, `plugins`. |

## 🎯 Périmètre et niveaux de support

- **Cœur validé** : chat multi-provider, missions internes, flotte, Studio Git,
  MCP, compétences, documents/RAG, mémoire, coûts, approbations, sauvegardes,
  Computer Use, CLI et plugins.
- **Étendu** : bots compagnons, connecteurs, automatisations, voix, galerie,
  import/export de conversations et serveur local compatible OpenAI.
- **À revérifier** : les 16 adaptateurs non validés par le registre
  (7/23 validés ; filtre Flotte « Validés (sonde) » et
  `glm doctor agents --deep`), les connecteurs dont une dépendance manque et
  les plugins d'exemple.
- **Retiré** : YouTube/Studio vidéo et ArtCraft depuis la 2.18.1.
- **Mode d'interface** : Réglages → Apparence → Interface (Essentiel/Avancé) ;
  Essentiel masque les vues étendues, Avancé les affiche avec un badge.
- **Modèle local conseillé (16 Go RAM / 6 Go VRAM)** : `qwen3.5:4b` (4,2B,
  Q4_K_M, vision + outils) pour les missions, le planificateur et le worker ;
  `gemma4:e2b` (vision, audio, outils) et `lfm3:1.7b` (chat/outils) en
  complément ; `nomic-embed-text` pour les embeddings. Le 4B passe `bug-fix`
  2/2 et la suite complète **5/5** à 900 s ; le 9B n'est pas retenu pour 6 Go
  de VRAM. Le 0,8B a été retiré des modèles par défaut (capacité 2/5) ; le
  `mmproj-bf16` restant est un projecteur orphelin, non requis. Le doctor et
  le repli de chat choisissent le plus grand modèle qui
  tient dans ~60 % de la VRAM (6 Go → 4B, 12 Go → 9B, 24 Go → 14B,
  32 Go → 32B). Les modèles < 2B (dont `lfm3:1.7b`) sont signalés « chat
  seul » et refusés pour les missions, sauf capacité planificateur validée
  sur les cinq objectifs du benchmark (seuil 3/5).
  Le planificateur peut être séparé du worker (Réglages → Flotte →
  Planificateur) : un planner cloud rapide avec le worker local 4B est validé
  sur `bug-fix` en 141,8 s.

Détail et critères : [docs/MODULES.md](docs/MODULES.md).

## 📸 Captures

| | |
|---|---|
| ![Accueil](docs/screenshots/hero.png) | ![Conversation](docs/screenshots/chat.png) |
| **Accueil — Graphite Aurora** | **Conversation & streaming** |
| ![Palette Ctrl+K](docs/screenshots/palette.png) | ![Botothèque](docs/screenshots/bots.png) |
| **Palette Ctrl+K** | **Botothèque & Dots** |
| ![Connexions](docs/screenshots/connections.png) | ![Réglages](docs/screenshots/settings.png) |
| **Connexions aux services** | **Réglages** |

## 📘 Mode d'emploi complet

<img src="docs/assets/manuel-cover.png" width="170" align="right" alt="Couverture du mode d'emploi GLM Desktop" />

Le guide utilisateur illustré de **37 pages** couvre toutes les capacités de
l'application, du premier lancement aux missions d'agents et à la sauvegarde :

- Découvrir GLM Desktop et l'interface en un coup d'œil
- Converser efficacement, palette Ctrl+K et raccourcis clavier
- Bots compagnons (Dots), 36 compétences intégrées, serveurs MCP
- Connexions aux services, Studio Git, flotte d'agents et sous-agents
- Automatisations, bibliothèque de prompts, documents et RAG
- Images et Galerie, conversation vocale et voix, mémoire, coûts
- Réglages, sécurité, confidentialité, sauvegardes `.glmbackup`
- Import/export, CLI `glm`, dépannage et diagnostic

[**📥 Télécharger le mode d'emploi complet (PDF — 5,6 Mo)**](docs/GLM-Desktop-Mode-d-emploi-complet.pdf)

<sub>Édition décembre 2026 · version du guide 2.16.0 · 37 pages illustrées.</sub>

<br clear="right" />

## 🚀 Installation

### ⚡ Installation en une commande

```bash
curl -fsSL https://raw.githubusercontent.com/actionazero/glm-desktop/main/scripts/install.sh | bash
```

Le script installe automatiquement :

- les dépendances système et les outils de l'application (`git`, `python`,
  capteurs d'écran, OCR, voix, Computer Use…) ;
- **Ollama** et les modèles locaux actuels : `qwen3.5:4b` (missions, planner
  et worker), `gemma4:e2b`, `lfm3:1.7b` et `nomic-embed-text` ;
- **GLM Desktop** (paquet Arch sur Arch/BigLinux/Omarchy, AppImage ailleurs) ;
- l'agent **OpenCode** utilisé par la Flotte ;
- les modèles **Whisper** et **Piper** (dictée et synthèse vocale) ;
- la configuration de l'application : planner `qwen3.5:4b`, embeddings
  `nomic-embed-text`, voix Whisper/Piper, 4B sélectionné par défaut.

Options utiles : `--dry-run`, `--skip-models`, `--skip-voice`, `--skip-agent`,
`--configure-only`, `--version x.y.z`. Les opérations système passent par
`pkexec` (ou `sudo` si `GLM_USE_SUDO=1`). L'AppImage et le paquet actuel
demandent **glibc ≥ 2.39** (Arch, Ubuntu 24.04+, Debian 13+, Fedora 40+) ;
le paquet Arch est le canal recommandé sur BigLinux/Omarchy.

### Installation manuelle

Deux canaux officiels : **paquet Arch local** (Arch, Omarchy, BigLinux/KDE
Plasma) et **AppImage x86_64** (glibc ≥ 2.39). Les releases sont signées GPG
et Minisign.

```bash
# Arch / Omarchy / BigLinux — paquet local
git clone https://github.com/actionazero/glm-desktop.git
cd glm-desktop
makepkg -f --nodeps
pkexec pacman -U glm-desktop-2.22.0-1-x86_64.pkg.tar.zst
glm --version        # glm 2.22.0
glm doctor           # diagnostic matériel, Ollama, agents, outils

# AppImage (depuis la dernière release)
chmod +x GLM-Desktop_2.22.0_amd64.AppImage
./GLM-Desktop_2.22.0_amd64.AppImage
```

### Prérequis

- **Arch / BigLinux** : `base-devel rust nodejs pnpm gtk3 webkit2gtk-4.1 libsoup3`,
  `bubblewrap`, `wl-clipboard`, `tesseract`, `poppler`, `ollama`, `whisper-cpp`,
  `gnome-keyring`.
- **Captures d'écran** : `spectacle` + `xdg-desktop-portal-kde` sur
  **BigLinux/KDE Plasma** ; `grim` + `slurp` + `xdg-desktop-portal-hyprland`
  sur **Omarchy/Hyprland**.
- **Computer Use** : `wtype` + `wlrctl` (AUR) sous Wayland wlroots/Hyprland,
  ou `ydotool` + `ydotoold` sous KDE Plasma/BigLinux.
- **TTS Piper** : `uv tool install piper-tts` (installe `~/.local/bin/piper`)
  ou paquet BigLinux `piper-tts-bin`.
- Guides dédiés : [docs/BIGLINUX.md](docs/BIGLINUX.md) et
  [docs/OMARCHY.md](docs/OMARCHY.md).

### Vérifier les téléchargements

Clé de signature : `166A0B192E8AD055CAFF87104E658590796DC912`
(`Action Azero <actionazero@gmail.com>`, clé publique dans
[packaging/glm-desktop-signing.asc](packaging/glm-desktop-signing.asc)).

```bash
gpg --import packaging/glm-desktop-signing.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS
gpg --verify glm-desktop-2.22.0-1-x86_64.pkg.tar.zst.asc \
  glm-desktop-2.22.0-1-x86_64.pkg.tar.zst
```

L’updater intégré vérifie en plus une signature **Minisign** avec la clé
publique embarquée avant d’accepter un paquet.

## ⚡ Démarrage rapide

1. Lancez GLM Desktop et choisissez un modèle dans la pastille en haut
   (`ollama pull qwen3:8b` pour un modèle local).
2. **Réglages → Modèles & Providers** : ajoutez un provider cloud (clé dans le
   trousseau) ou ajustez le contexte Ollama.
3. **Réglages → Données** : exportez un bundle `.glmbackup` ou restaurez une
   sauvegarde avec dry-run.
4. **Ctrl+K** : palette globale pour retrouver sessions, messages, documents,
   bots, compétences, connecteurs, automatisations, prompts et réglages.

### BigLinux / KDE Plasma

- Wayland natif et identifiant `glm-desktop` aligné sur le `.desktop` (icône et
  nom corrects dans KWin).
- Captures d'écran via **Spectacle** ; `grim`/`wtype`/`wlrctl` (wlroots) ne
  sont pas pris en charge par KWin et renvoient un message explicite.
- Règles de fenêtre KWin, raccourci `Meta+G`, fallback NVIDIA
  `WEBKIT_DISABLE_DMABUF_RENDERER=1` et service Ollama utilisateur : voir
  [docs/BIGLINUX.md](docs/BIGLINUX.md).

## 🗂️ Documentation

- [BIGLINUX](docs/BIGLINUX.md) — intégration KDE Plasma (BigLinux), KWin, Spectacle, Secret Service
- [OMARCHY](docs/OMARCHY.md) — intégration Hyprland, raccourcis, notifications
- [ARCHITECTURE](docs/ARCHITECTURE.md) — crates, flux, serveur local, données, palette
- [MODULES](docs/MODULES.md) — périmètre, niveaux de support et modules retirés
- [PROVIDERS](docs/PROVIDERS.md) — providers, tool-calling, 11 connecteurs
- [ADAPTERS](docs/ADAPTERS.md) — 23 adaptateurs de la flotte
- [COMPUTER_USE](docs/COMPUTER_USE.md) — captures et contrôle Wayland
- [BENCHMARK](docs/BENCHMARK.md) — tâches, métriques et runner du benchmark agentique
- [PLUGIN_GUIDE](docs/PLUGIN_GUIDE.md) — plugins déclaratifs, permissions et exemple
- [PERFORMANCE](docs/PERFORMANCE.md) — mesures réelles et optimisations
- [DESIGN](docs/DESIGN.md) — design system Graphite Aurora
- [PACKAGING](packaging/README.md) — paquet Arch local et AppImage
- [RELEASE](docs/RELEASE.md) — clés, signatures, publication et vérification
- [DECISIONS](docs/DECISIONS.md) — choix techniques
- [CHANGELOG](docs/CHANGELOG.md) — historique des versions et preuves
- [SÉCURITÉ](SECURITY.md) · [CONTRIBUER](CONTRIBUTING.md)

## 🧪 Qualité et sécurité

- **Frontend** : ESLint strict + Prettier, typecheck TypeScript, **321 tests Vitest / 72 fichiers**,
  E2E Playwright déterministes, axe-core WCAG 2/2.1 A/AA (**0 violation** sur les vues auditées).
- **Rust** : `cargo fmt --check`, clippy `-D warnings`, tests unitaires et d'intégration
  (plateforme, Computer Use, updater Minisign, réglages, images, backup…).
- **Sécurité** : politique complète dans [SECURITY.md](SECURITY.md)
  (signalement privé GitHub Security Advisories, délais 72 h / 7 jours) ;
  sandbox `bwrap`, approbations révocables, secrets au Secret Service, zéro télémétrie.
- **Releases** : paquets signés GPG et Minisign, SHA256SUMS vérifiable.

## 🛠️ Développement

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

## 🏗️ Architecture

```
apps/desktop/     Tauri 2 + React 19 (UI + backend Rust)
crates/           glm-core, glm-llm, glm-server, glm-connect, glm-agents,
                  glm-mcp, glm-memory, glm-voice, glm-tools, glm-cli,
                  glm-plugins
packages/ui       tokens Graphite Aurora
packages/shared   types IPC
packaging/        .desktop, clé GPG de signature
docs/             guides, architecture, captures, mode d'emploi PDF, page HTML
```

SQLite **schéma v35** (migrations idempotentes, FTS5, RAG, sauvegarde) ;
secrets dans le Secret Service ; outils sandboxés `bwrap`. Détails :
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## 🌐 Page HTML de l'application

La page vitrine statique se trouve dans [`docs/index.html`](docs/index.html)
(assets dans `docs/assets/` et `docs/screenshots/`) et est publiée via GitHub
Pages à l'adresse **https://actionazero.github.io/glm-desktop/** lorsque
Pages est activé sur le dépôt (branche `main`, dossier `/docs`).

## 📌 Limites connues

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

## 🤝 Contribuer

Issues et suggestions via les modèles GitHub ; lire
[CONTRIBUTING.md](CONTRIBUTING.md), créer une branche, lancer `pnpm check`
puis ouvrir une pull request. Vulnérabilités : signalement privé via
[SECURITY.md](SECURITY.md). Aucun secret ne doit être commité.

## 📄 Licence

[MIT](LICENSE) — Action Azero.
