# Presse et kit de lancement — GLM Desktop

Fiche prête à l'emploi pour présenter GLM Desktop sur les sites gratuits, annuaires,
communautés Linux et réseaux professionnels. Les textes sont volontairement factuels :
pas de superlatifs, pas de promesse « meilleur que le cloud », et les mesures locales
sont toujours rattachées à leur configuration matérielle.

## Fiche express

| Champ | Valeur |
|---|---|
| Nom | **GLM Desktop** |
| Accroche FR (< 60 signes) | **Assistant IA local-first pour Linux** |
| Accroche EN (< 60 signes) | **Local-first AI workspace for Linux** |
| Pitch FR (160 signes) | Assistant IA local pour Linux : missions supervisées, flotte de 17 agents CLI, MCP, RAG, voix et Computer Use. Tauri 2 + Rust, MIT. |
| Pitch EN (160 signes) | Local-first AI workspace for Linux: supervised missions, 17 CLI agents, MCP, RAG, voice and Computer Use. Tauri 2 + Rust, MIT. |
| Dépôt | https://github.com/actionazero/glm-desktop |
| Site | https://actionazero.github.io/glm-desktop/ |
| Release | https://github.com/actionazero/glm-desktop/releases/latest |
| Mode d'emploi | https://github.com/actionazero/glm-desktop/blob/main/docs/GLM-Desktop-Mode-d-emploi-complet.pdf |
| Licence | MIT |
| Plateformes | Arch Linux, Omarchy, BigLinux/KDE Plasma (paquet local), AppImage x86_64 (glibc ≥ 2.39) |
| Stack | Tauri 2, Rust, React 19, SQLite v35 |
| Auteur | Action Azero (`actionazero`) |

### Chiffres clés (2.22.11)

- **17 adaptateurs** d'agents CLI dans la Flotte, tous routables et validés par sonde réelle.
- **36 compétences**, **52 outils d'agent**, **9 serveurs MCP**, **18 bots prédéfinis**.
- **676 tests Rust** (24 ignorés), **345 tests front / 76 fichiers**, **40 tests E2E**.
- **Missions internes** : DAG, worktrees Git, reprise après redémarrage, vérification
  déterministe et vérificateur LLM fail-closed.
- **Modèles locaux** : `gemma4:e2b` (planificateur/worker par défaut) et
  `lfm3:1.7b` (chat/planificateur léger), `nomic-embed-text` pour les embeddings.
- **Garde-fou matériel** : paliers VRAM (~60 %) pour éviter de pousser un modèle local
  trop lourd dans les délégations, sous-agents et la Flotte ; planificateur séparable
  du worker.
- **Mesures sur 16 Go RAM / 6 Go VRAM (GTX 1660 Ti)** : planificateur `gemma4:e2b`
  5/5 en 62,8 s ; mission `bug-fix` 1/1 en 212,9 s (193,6 s de mission, verdict LLM
  PASS). Les limites observées reflètent cette configuration, pas le local en général.

### Visuels utilisables

- Logo : `docs/assets/logo.png`
- Capture d'accueil : `docs/screenshots/hero.png`
- Missions : `docs/screenshots/missions.png`
- Flotte / planificateur : `docs/screenshots/settings-fleet.png`
- Couverture du guide : `docs/assets/manuel-cover.png`

---

## Ce qui a déjà été fait sur GitHub

- Description du dépôt mise à jour (2.22.11, 17 adaptateurs, 36 compétences, 52 outils,
  9 serveurs MCP, planificateur local validé).
- Page d'accueil du dépôt : `https://actionazero.github.io/glm-desktop/`.
- Topics ajoutés : `ai`, `ai-assistant`, `local-first`, `local-llm`, `linux`, `tauri`,
  `rust`, `react`, `ollama`, `mcp`, `agents`, `multi-agent`, `privacy`, `self-hosted`,
  `biglinux`, `omarchy`, `desktop-app`, `openai-compatible`.

---

## Plan de diffusion gratuit (priorisé)

| Priorité | Plateforme | Public | Compte requis | Format conseillé | Statut |
|---|---|---|---|---|---|
| 1 | **LinuxFr.org** | Linux francophone, développeurs | Oui (gratuit) | Journal ou dépêche | Texte ci-dessous |
| 1 | **Hacker News (Show HN)** | Développeurs internationaux | Oui (gratuit) | Show HN court et factuel | Texte ci-dessous |
| 1 | **LinkedIn** | Professionnels, DSI, devs | Oui | Post FR + capture | Texte ci-dessous |
| 2 | **Reddit** r/linux, r/selfhosted, r/LocalLLaMA, r/opensource | Communautés techniques | Oui | Post adapté aux règles du sub | Textes ci-dessous |
| 2 | **Mastodon / Fosstodon**, Bluesky | Communauté libre | Oui | Post court + lien | Texte ci-dessous |
| 2 | **Product Hunt** | Early adopters, pros | Oui | Fiche produit + commentaire | Textes ci-dessous |
| 2 | **Dev.to / Hashnode / Indie Hackers** | Développeurs | Oui | Article retour d'expérience | Plan ci-dessous |
| 3 | **OpenSourceProjects.cc** | Curieux, développeurs | Non (formulaire) | Fiche courte | À soumettre |
| 3 | **Open Source Alternative** | Recherche d'alternatives | Non (formulaire + lien retour) | Fiche courte | Ajouter le lien retour puis soumettre |
| 3 | **Framalibre** | Grand public FR / associations | Oui | Notice neutre | **Éligible après 1 an d'existence** ; notice prête |
| 3 | **LinuxLinks / selfh.st / FOSSHub** | Linux / self-hosting | Formulaire ou email | Pitch court + captures | À envoyer |
| 3 | **Fossy / BuildForPeople / DevHunt** | Open source / makers | Oui (GitHub) | Fiche courte | À soumettre avec ton compte |
| 4 | **AUR** (`glm-desktop` ou `-git`) | Arch / Omarchy / BigLinux | Oui (compte AUR + clé SSH) | PKGBUILD AUR | Fort levier pour les pros Arch |
| 4 | **Flathub** | Tous les bureaux Linux | Oui (PR GitHub) | Manifest Flatpak | Fort levier long terme |
| 4 | **Listes Awesome** (awesome-tauri, awesome-local-ai…) | Développeurs | Oui (PR GitHub) | Une ligne au format de la liste | Attendre un peu de visibilité / vérifier règles |

### Règles à respecter

- **Toujours indiquer que tu es l'auteur** du projet ; ne pas se faire passer pour un
  utilisateur neutre.
- **Ne pas copier-coller le même texte partout** : adapter l'angle et le ton à chaque
  communauté, lire les règles d'auto-promotion (surtout Reddit et Hacker News).
- **Ne pas publier partout le même jour** : commencer par LinuxFr ou Show HN, répondre
  aux retours, puis élargir.
- **Rester factuel sur le local** : préciser la configuration (16 Go RAM / 6 Go VRAM)
  et le garde-fou des paliers VRAM ; ne pas promettre des performances équivalentes au
  cloud sur une petite machine.
- **Ne pas payer** de boosts ni acheter de votes.
- Les sites avec compte se publient **depuis ton compte** (je ne crée aucun compte et
  je ne publie pas à ta place sur ces plateformes).

---

## Textes prêts à publier

### LinuxFr.org — journal / dépêche (FR)

> **GLM Desktop : un poste de travail IA local-first pour Linux, en Tauri 2 + Rust**
>
> Je publie GLM Desktop, une application Linux (Omarchy, BigLinux/KDE Plasma, Arch)
> sous licence MIT, pensée pour garder les données et les clés sur la machine.
>
> Le cœur n'est pas un simple chat : les **missions internes** découpent un objectif en
> DAG, exécutent chaque tâche dans un worktree Git, reprennent après redémarrage et
> exigent une vérification déterministe avant le verdict. La **Flotte** orchestre 17
> adaptateurs d'agents CLI headless avec routage de provider/modèle, worktrees isolés
> et suivi du coût réel via un proxy local (`glm-meter`).
>
> Côté local, les modèles sont choisis selon la VRAM disponible : sur une machine
> 16 Go RAM / 6 Go VRAM, `gemma4:e2b` valide le planificateur 5/5 en 62,8 s et corrige
> une mission `bug-fix` en 193,6 s (212,9 s au benchmark). Les paliers VRAM servent de
> garde-fou pour éviter de pousser un modèle trop lourd dans les délégations et la
> Flotte ; le planificateur peut être séparé du worker.
>
> Le reste : 36 compétences, 52 outils, 9 serveurs MCP, RAG hybride BM25 + embeddings,
> voix Piper/Whisper, Computer Use Wayland, sauvegardes `.glmbackup`, CLI `glm` et
> serveur local compatible OpenAI. Le code est couvert par 676 tests Rust, 345 tests
> front, 40 E2E ; les releases sont signées GPG et Minisign.
>
> Dépôt : https://github.com/actionazero/glm-desktop  
> Site : https://actionazero.github.io/glm-desktop/  
> Mode d'emploi PDF : https://github.com/actionazero/glm-desktop/blob/main/docs/GLM-Desktop-Mode-d-emploi-complet.pdf
>
> Je suis preneur de retours de professionnels sur les missions longues, la Flotte et
> les connecteurs. Les limites connues et les résultats détaillés sont dans
> `docs/BENCHMARK.md` et `docs/MODULES.md`.

### Hacker News — Show HN (EN)

> **Show HN: GLM Desktop – local-first AI workspace for Linux (Tauri 2 + Rust)**
>
> I built GLM Desktop, an MIT-licensed Linux desktop AI workspace. The core is a
> persistent mission scheduler: a planner creates a DAG, each task runs in its own
> Git worktree, dependencies are integrated on a mission branch, missions resume
> after restart, and a deterministic test command is required before any LLM verdict
> (fail-closed).
>
> It also includes a fleet of 17 headless CLI agent adapters with isolated worktrees
> and per-run cost metering through a local proxy, 36 built-in skills, 52 tools,
> 9 MCP servers, hybrid RAG, Piper/Whisper voice, Wayland Computer Use, and an
> OpenAI-compatible local server.
>
> Local models are selected with VRAM tiers so the app does not push a model too large
> for the machine into delegations or fleet automation. On a 16 GB RAM / 6 GB VRAM
> box, gemma4:e2b scored 5/5 on the planner benchmark and completed the bug-fix
> benchmark in 212.9s. Those numbers are hardware-specific, not a claim about local
> models in general.
>
> Stack: Tauri 2, Rust, React 19, SQLite. Tests: 676 Rust, 345 frontend, 40 E2E.
> Releases are signed (GPG + Minisign), no telemetry, secrets in Secret Service.
>
> Code: https://github.com/actionazero/glm-desktop  
> Site: https://actionazero.github.io/glm-desktop/  
> PDF manual (FR): https://github.com/actionazero/glm-desktop/blob/main/docs/GLM-Desktop-Mode-d-emploi-complet.pdf
>
> Looking for feedback from Linux professionals using long missions and multi-agent
> workflows. Benchmarks and limitations are documented in the repo.

### Product Hunt (EN)

**Tagline :** Local-first AI workspace for Linux

**Description :**
GLM Desktop turns Linux into a supervised AI workspace: persistent missions with Git
worktrees and deterministic verification, a fleet of 17 CLI agent adapters, local model
VRAM tiers, MCP, RAG, voice, Computer Use and a signed release pipeline — Tauri 2,
Rust, React, MIT, zero telemetry.

**Premier commentaire :**
Hi Product Hunt 👋 I'm the author of GLM Desktop, a local-first AI workspace for Linux
(Arch/Omarchy/BigLinux and AppImage). It is built around supervised missions rather
than a simple chat: DAG planning, isolated worktrees, restart recovery, fail-closed
verification, and a fleet of 17 CLI agents with real cost tracking. Local models are
selected by VRAM tiers so smaller machines stay useful. I'd love feedback from teams
testing long-running missions and agent orchestration. Source and benchmarks:
https://github.com/actionazero/glm-desktop

### Reddit — r/linux (EN)

**Title:** GLM Desktop – local-first AI workspace for Linux with supervised missions and CLI agent fleet

**Body:**
I've been building GLM Desktop, an MIT-licensed Linux desktop app (Tauri 2 + Rust +
React). It is not just a chat UI: the main feature is a persistent mission scheduler
(DAG, Git worktrees per task, restart recovery, deterministic test verification), plus
a fleet of 17 headless CLI agent adapters with provider/model routing and local cost
metering.

Local models are chosen using VRAM tiers so the app doesn't try to run a too-large
model for delegations or fleet automation. On a 16 GB RAM / 6 GB VRAM machine,
gemma4:e2b validated the planner 5/5 and completed the bug-fix benchmark 1/1 in 212.9s.

Also included: 36 skills, 52 tools, 9 MCP servers, hybrid RAG, Piper/Whisper voice,
Wayland Computer Use, backups, CLI and a local OpenAI-compatible server. Releases are
signed (GPG + Minisign), no telemetry, secrets in Secret Service.

Repo: https://github.com/actionazero/glm-desktop  
Site: https://actionazero.github.io/glm-desktop/

Would appreciate technical feedback and criticism — especially on the mission verifier,
local model tiers and packaging (currently Arch package + AppImage).

### Reddit — r/LocalLLaMA (EN)

**Title:** Local model tiers in a Linux AI workspace — gemma4:e2b / lfm3:1.7b on 6 GB VRAM

**Body:**
I maintain GLM Desktop, a local-first Linux AI workspace. Rather than assuming every
machine can run a large local model, it uses VRAM tiers (~60% budget) and a planner
capability check on five objectives (threshold 3/5).

On a 16 GB RAM / 6 GB VRAM box (GTX 1660 Ti):
- gemma4:e2b: planner 5/5 in 62.8s; bug-fix mission 1/1 in 212.9s with deterministic
  tests and LLM verdict PASS (after hardening the JSON verifier in 2.22.11).
- lfm3:1.7b: planner 4/5 in 204.6s; timed out on the full bug-fix mission.
- Old qwen3.5 models were removed from the default setup; nomic-embed-text handles
  embeddings.

The tiers are a deliberate guardrail so the app doesn't force a too-heavy model into
delegations or automatic fleet runs. Planner and worker can be configured separately
(cloud planner + local worker is supported).

Would be interested in feedback on local model selection and verifier robustness.
Results: https://github.com/actionazero/glm-desktop/blob/main/docs/BENCHMARK.md

### LinkedIn (FR)

> **GLM Desktop 2.22.11 : un poste de travail IA local-first pour Linux**
>
> Je viens de publier GLM Desktop, une application Linux (Arch, Omarchy,
> BigLinux/KDE Plasma, AppImage) sous licence MIT, qui place les missions d'agents
> supervisées au centre :
>
> • missions internes persistantes : planificateur DAG, worktrees Git, reprise après
> redémarrage et vérification déterministe ;
> • flotte de 17 adaptateurs d'agents CLI, routage provider/modèle et coût réel suivi
> localement ;
> • garde-fou matériel : paliers VRAM pour les modèles locaux, afin de ne pas pousser
> un modèle trop lourd dans les délégations ou la Flotte ;
> • 36 compétences, 52 outils, 9 serveurs MCP, RAG hybride, voix Piper/Whisper et
> Computer Use Wayland ;
> • 676 tests Rust, 345 tests front, 40 tests E2E, releases signées GPG et Minisign,
> zéro télémétrie, secrets dans le trousseau système.
>
> Mesures sur 16 Go RAM / 6 Go VRAM (GTX 1660 Ti) : planificateur `gemma4:e2b` 5/5 en
> 62,8 s, mission `bug-fix` 1/1 en 212,9 s avec verdict LLM PASS. Les limites observées
> sont liées à cette configuration matérielle, pas au local en général.
>
> Dépôt : https://github.com/actionazero/glm-desktop  
> Site : https://actionazero.github.io/glm-desktop/
>
> Je cherche des retours de professionnels (devs, DSI, équipes infra) sur les missions
> longues, la Flotte et le packaging Linux. Le mode d'emploi complet de 35 pages est
> disponible dans le dépôt.

### Mastodon / Bluesky (FR)

> GLM Desktop 2.22.11 est sorti : poste de travail IA local-first pour Linux (Tauri 2 +
> Rust, MIT). Missions internes supervisées, flotte de 17 agents CLI, paliers VRAM pour
> les modèles locaux, MCP, RAG, voix et Computer Use. Releases signées, zéro télémétrie.
> Code : https://github.com/actionazero/glm-desktop — retours bienvenus.

### Framalibre — notice neutre (FR, après 1 an d'existence)

> **GLM Desktop** est un logiciel libre (MIT) de type assistant IA local-first pour
> Linux, avec interface graphique Tauri 2 et cœur Rust. Il propose un chat
> multi-providers, des missions internes planifiées en DAG avec worktrees Git et
> vérification déterministe, une flotte d'adaptateurs d'agents CLI, la gestion de
> modèles locaux via Ollama avec paliers VRAM, des serveurs MCP, un RAG documentaire,
> la synthèse vocale Piper, la dictée Whisper et des sauvegardes. Les secrets sont
> stockés dans le Secret Service ; aucune télémétrie n'est émise. Distribution :
> paquet Arch local et AppImage x86_64. Site :
> https://actionazero.github.io/glm-desktop/ — dépôt :
> https://github.com/actionazero/glm-desktop

### Annuaires — fiche courte (FR / EN)

**FR (200 signes max) :**
> GLM Desktop : assistant IA local-first pour Linux. Missions supervisées (DAG,
> worktrees, vérification), flotte de 17 agents CLI, MCP, RAG, voix, Computer Use.
> Tauri 2 + Rust, MIT.

**EN (200 chars max) :**
> Local-first AI workspace for Linux: supervised missions (DAG, worktrees,
> verification), 17-agent CLI fleet, MCP, RAG, voice, Computer Use. Tauri 2 + Rust, MIT.

---

## Ordre de lancement conseillé

1. **Jour 1 — LinuxFr.org** : publier le journal, répondre aux commentaires toute la
   journée. C'est la communauté la plus susceptible de tester en profondeur et de
   signaler les vrais problèmes.
2. **Jour 2 ou 3 — Show HN** (mardi-jeudi, matin heure de Paris) : publier le Show HN,
   rester disponible pour répondre aux questions techniques.
3. **Semaine 1 — LinkedIn + Mastodon/Bluesky** : partager le retour de LinuxFr/HN et
   les chiffres mesurés ; proposer un échange aux professionnels.
4. **Semaine 2 — Reddit** : publier sur un subreddit à la fois (r/linux puis
   r/selfhosted puis r/LocalLLaMA), avec des textes adaptés et en respectant les règles
   d'auto-promotion.
5. **Semaine 2-3 — Annuaires** : OpenSourceProjects.cc, Open Source Alternative (ajouter
   le lien retour dans le README), DevHunt/Fossy/BuildForPeople, LinuxLinks/selfh.st/
   FOSSHub par formulaire.
6. **Ensuite — Product Hunt** : préparer une journée dédiée avec les visuels et le
   premier commentaire ; ne pas le faire en même temps que HN/LinuxFr.
7. **Plus tard (fort impact)** : AUR puis Flathub ; Framalibre après un an d'existence.

### Messages de suivi à préparer

- Remercier les testeurs et corriger rapidement les bugs signalés.
- Publier un court billet « ce que les premiers testeurs ont trouvé » après 2-3
  semaines : c'est ce qui donne envie aux professionnels de tester à leur tour.
- Mettre à jour les captures et le README à chaque release visible.
