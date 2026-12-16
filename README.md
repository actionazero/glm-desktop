# GLM Desktop

[![CI](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml/badge.svg)](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/actionazero/glm-desktop)](https://github.com/actionazero/glm-desktop/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Assistant IA local pour Linux, pensé pour Omarchy.** Chat multi-providers,
bots compagnons, flotte d'agents de code, MCP, Computer Use, voix, documents,
automatisations — et depuis la 2.0 un **serveur local compatible OpenAI**, une
**CLI étendue** et l'**import de conversations ChatGPT/Claude/GLM**. Interface
Tauri 2 + React 19, sans télémétrie ni compte.

> **Local-first, privé par défaut.** Rien ne quitte la machine sans un provider
> explicitement activé ou une action approuvée. Les clés API et les jetons
> restent dans le trousseau système, jamais dans la base.

![Accueil de GLM Desktop](docs/screenshots/hero.png)

## Nouveautés récentes

- **Consolidation finale 2.11.0** — gouvernance complète (`SECURITY.md` en
  anglais avec périmètre et hors périmètre, `CONTRIBUTING.md` avec guides
  d’extension et process de release, templates de tickets), sauvegarde
  `.glmbackup` étendue aux compteurs **ArtCraft** (`externalTools`,
  `artcraftArtifacts`) avec tests secrets/conflits et round-trip sur copie de
  base réelle, **palette Ctrl+K à 10 sources** (apps et artefacts ArtCraft),
  accessibilité axe-core sans aucune violation sur les 4 vues et piège de
  focus clavier dans les modales/palette, E2E renforcés (streaming contre mock
  OpenAI-compatible local, cycle de vie connecteur 401/réessayer/déconnecter,
  sauvegarde stateful, palette ArtCraft, round-trip réel documenté). Preuves
  dans `docs/CHANGELOG.md`.
- **Intégration native ArtCraft 2.10.0** — les **17 applications Crafting**
  installées (PhotoCraft 0.24.6, VectorCraft 0.25.3, FilmCraft 0.21.1,
  LightCraft 0.23.0, PdfCraft 0.23.2, EffectCraft 0.26.0, AniCraft 0.3.0,
  DesignCraft 0.22.0, FigCraft 0.20.0, TextureCraft 0.7.3, MaterialCraft
  0.5.0, SoundCraft 0.21.0, WordCraft 0.21.0, DeckCraft 0.20.0, CADCraft
  0.21.0, GridCraft 0.20.0, Craft Anything 0.7.0) sont pilotées par leurs
  **serveurs MCP officiels** via le client `glm-mcp` : **Réglages → ArtCraft**
  (grille de cartes, dots d'état, chemins, dossier de la suite et dossier de
  travail configurables, Ouvrir/Arrêter/Logs/Tester, guide par app manquante,
  carte dédiée ArtCraft Studio « non détectée »), rangée d'accès rapide sur
  l'accueil, outils `artcraft__<app>__<outil>` classés
  SAFE/WRITE/DESTRUCTIVE/PRIVILEGED avec **approbation UI obligatoire** pour
  toute écriture/suppression/export, **artefacts** collectés avec provenance
  (fichiers et images inline) et ouverts dans l'app d'origine. Migration
  SQLite **v23** (`external_tools`, `artcraft_artifacts`). Tests réels par app
  sur les 17 apps installées + Vitest + E2E `artcraft.spec.ts`. Distribution :
  paquet Arch local + AppImage. Détails et preuves dans `docs/ARTCRAFT.md` et
  `docs/CHANGELOG.md`.
- **Avatars animés rétablis 2.9.2** — la respiration, le clignement des
  yeux et les états `thinking`/`speaking` sont de retour, mais via des
  **transitions HTML espacées** pilotées par un ordonnanceur unique
  (`dots-inhale`, `dots-blink`, `dots-tick`) sur l’enveloppe `.dot`, sans
  aucune animation SVG interne : le WebProcess reste léger (~2,5 % au repos,
  ~9 % avec une conversation affichée) au lieu des ~45 % qui provoquaient
  gels et crashs. Le réglage Apparence → Animations et
  `prefers-reduced-motion` restent respectés. Détails dans
  `docs/CHANGELOG.md`.
- **Correctifs stabilité et liens 2.9.1** — le crash `WebKitWebProcess`
  venait d’animations CSS **infinies** sur les avatars Dot (SVG) et le halo,
  qui saturaient le WebProcess (~45 % CPU au repos, jusqu’à 1 h 53 de CPU et
  1,9 Go avant gel/crash). Elles sont remplacées par des états statiques et un
  garde-fou de non-régression. Les liens des conversations (Markdown, liens
  nus GFM, résultats web, documentation d’agents) s’ouvrent désormais au clic
  dans le navigateur système via la commande Tauri validée
  `open_external_url` (`xdg-open`, repli `gio open` ; seuls `http(s)` et
  `mailto` sont acceptés). Le titre de fenêtre n’est plus modifié par la liste
  des messages. Détails et preuves dans `docs/CHANGELOG.md`.
- **Maîtrise des données 2.9.0** — **Réglages → Données** : export d’un
  bundle `.glmbackup` (instantané SQLite cohérent par l’API backup + manifeste
  avec compteurs et SHA256 ; réglages, bots, rôles, agents, documents,
  automatisations, prompts) ; option secrets **désactivée par défaut** avec
  avertissement et confirmation explicite. Restauration avec **inspection
  dry-run** (compteurs, conflits, schéma, intégrité), stratégies **Écraser /
  Fusionner / Dupliquer**, confirmation, sauvegarde automatique préalable et
  vérification des compteurs ; sauvegarde automatique avant migrations avec
  rotation des 3 dernières dans `data/backups/` ; **Doctor Données** (taille,
  intégrité SQLite, dernière sauvegarde, intégrité du dernier bundle). Nouvelle
  **palette globale Ctrl+K** unifiée sur 10 sources (conversations, messages,
  documents, bots, compétences, connexions, automatisations, prompts, apps et
  artefacts ArtCraft, sections de réglages) sans nouvel index, groupée, récent
  d’abord et pilotable au clavier. E2E `chat`, `connection`, `backup`, `palette` avec mocks locaux,
  audit **axe-core** sur 4 vues et clavier des modales. Preuves et limites
  dans `docs/CHANGELOG.md`.
- **Distribution et confiance 2.8.0** — release **signée GPG**
  (`ED67AB3D65E2C7A572B9BA4F2D88547EB61A7D92`, clé publique dans
  `packaging/glm-desktop-signing.asc`) : chaque asset et `SHA256SUMS` sont
  accompagnés d’une signature détachée `.asc`. L’updater intégré vérifie en
  plus une signature **Minisign** (clé publique embarquée, clé privée dans le
  Secret Service) avant le SHA256 et l’installation. Gouvernance
  (`SECURITY.md`, `CONTRIBUTING.md`, modèles d’issues), Dependabot groupé et job
  CI d’audit (`cargo audit` + `cargo deny check` bloquants, `pnpm audit`
  informatif) ; identifiant **`io.github.actionazero.GlmDesktop`** aligné
  partout ; distribution paquet Arch local + AppImage. Détail et preuves dans
  `docs/CHANGELOG.md`.
- **Correctif bouton OAuth 2.7.3** — cliquer sur « Connecter avec OAuth »
  sans Client ID / Client secret ne fait plus rien silencieusement : un
  message d'erreur explicite s'affiche sous le bouton, les champs sont
  clairement requis, la configuration non secrète est enregistrée avant
  l'ouverture du navigateur et le secret n'est jamais écrit en base.
- **Retrait du connecteur Obsidian 2.7.2** — le connecteur Obsidian est
  supprimé des Connexions (11 connecteurs restants : Telegram, WhatsApp,
  Discord, Matrix, Gmail, Google Calendar, IMAP/SMTP, Outlook/M365, Notion,
  GitHub, Slack). Plus besoin de garder Obsidian ouvert. La migration SQLite
  v22 nettoie ses données/config et l'app purge son secret du trousseau.
- **Connexions complètes et validées en réel sur Telegram 2.7.0** — les 11
  connecteurs disposent d'états vérifiés en direct (ping/getMe avant
  « Connecté »), de causes d'erreur i18n guidées, des boutons Tester /
  Réessayer / Déconnecter par carte, d'un journal des 5 dernières syncs avec
  nombre d'éléments, d'une reprise automatique avec backoff 30 s → 2 min →
  5 min, d'un onglet Flux cliquable (10 derniers événements actifs), du doctor
  par connecteur et de la lecture Telegram avec offset persisté et
  conversations. Test réel complet : connexion @GLMDeskBot, lecture d'un
  message utilisateur, réponse chat sourcée, envoi réel uniquement après
  approbation explicite (refus vérifié), coupure réseau + reconnexion
  automatique et rate-limit. Détail et preuves dans `docs/CHANGELOG.md`.
- **Correctif sélection modèle/provider 2.6.1** — l'erreur
  `HTTP 400 Invalid Model Name` survenait quand un `session.model` périmé était
  réappliqué avec le provider courant (ex. `deepseek-flash` envoyé au
  mauvais provider). La sélection est désormais résolue, validée et réparée
  automatiquement au chargement des modèles et avant chaque envoi /
  régénération / édition ; le message d'erreur précise aussi le modèle refusé.
- **Sous-agents spécialisés 2.6.0** — bibliothèque de **10 rôles
  prédéfinis denses** (Développeur senior, Relecteur de code, Ingénieur QA,
  Auditeur sécurité, Refactorisation, DevOps/CI, Documentaliste technique,
  Analyste de données, Chercheur web, Architecte/planificateur) et
  **templates personnalisés** (CRUD dans `subagent_templates`, restauration
  non destructive). Lancement par sélecteur avec recherche, **badge rôle +
  budget strict n/N + outils live + coût**, **parallélisme réglable de 1 à 8**,
  allowlist d'outils et approbations/liste noire appliquées en Rust. La
  migration SQLite unique v19→v20 reste inchangée. Preuves et limites dans
  `docs/CHANGELOG.md`.
- **Botothèque complète 2.5.0** — 12 bots prédéfinis aux personas denses
  (restaurables sans écraser vos modifications), provider/modèle, allowlists
  d'outils et de compétences, mémoire dédiée par bot distincte de la mémoire
  utilisateur, paramètres de génération transmis au backend, voix Piper par
  bot, statistiques, duplication et export/import `glm-bot` v1 sans secret ni
  mémoire. Migration SQLite unique v19→v20 (table `subagent_templates`
  préparée pour les sous-agents spécialisés). Preuves réelles et limites dans
  `docs/CHANGELOG.md` et `docs/MIGRATION_V20.md`.
- **Affichage du témoin des sous-agents corrigé 2.4.1** — le rail flottant du
  chat n’a plus de fond translucide qui laissait voir le texte dessous, ses
  pastilles restent entières (plus de pastille coupée à mi-forme) et les
  points de statut `done`/`queued` ont une couleur cohérente. Couvert par
  `e2e/subagents.spec.ts`.
- **Routage fournisseur/modèle vérifié dans la Flotte 2.4.0** — chaque agent
  routable dispose de sélecteurs fournisseur et modèle persistés, d'une
  injection corrigée et prouvée contre serveur mock (Claude Code, OpenCode,
  Codex, Gemini, Aider, Hermes, DSH), de sélecteurs optionnels pour les agents
  personnalisés et d'un badge fournisseur · modèle sur chaque run du kanban
  (migration SQLite v19). Les 12 agents non routables affichent un badge
  explicite « Routage non supporté par cet agent » avec sources officielles
  dans `docs/ADAPTERS.md`. Détail des preuves dans `docs/CHANGELOG.md`.
- **DSH (DeepSeek Harness) dans la Flotte 2.3.10** — nouvel adaptateur intégré
  `dsh` (24ᵉ) : détection `dsh --version`, commande headless
  `dsh --profile headless --json "{{mission}}"`, parsing NDJSON des événements
  réels (texte, outils, tokens), avatar procédural bleu DeepSeek, hint
  `npm install -g @deepseek-ai/dsh` et documentation. L'authentification reste
  celle de `dsh` (`DEEPSEEK_API_KEY` ou son service de credentials) : aucune
  clé n'est stockée ni codée dans l'adaptateur.
- **Ajout de providers illimité 2.3.9** — un 5ᵉ (ou 6ᵉ, …) provider ne peut
  plus écraser ni désactiver un provider existant. La cause était un
  identifiant fixe `personnalise` réutilisé pour chaque « Personnalisé » avec
  un `ON CONFLICT DO UPDATE` : le backend sépare désormais la création pure
  (`create_provider`, UUID unique par provider personnalisé) de la modification
  (`update_provider`), le compteur « N providers » est affiché, et un test
  d'intégrité UI/Rust verrouille la régression. Détail dans
  `docs/CHANGELOG.md`.
- **Tableaux Markdown lisibles dans les colonnes étroites 2.3.8** — la première
  colonne ne se réduit plus à un caractère par ligne (« Éta/pe », « Pa/qu/et ») :
  le tableau s'ajuste à son contenu, les mots restent entiers et seuls les
  jetons longs (empreintes SHA256, identifiants) sont coupés dans leur cellule.
  Couvert par deux tests E2E dans Chrome réel. Détail dans `docs/CHANGELOG.md`.
- **Interface qui ne gèle plus pendant un run d'agent 2.3.7** — les commandes
  Tauri à E/S bloquante (base SQLite, disque, sous-processus) ne s'exécutent
  plus sur le thread principal : c'était la cause du « L'application ne répond
  plus » quand un agent chargeait le processeur. La troncature des sorties de
  run, jusqu'ici quadratique, devient linéaire, et SQLite attend jusqu'à 5 s
  sur base verrouillée au lieu d'échouer aussitôt. Détail dans
  `docs/CHANGELOG.md`.
- **23 adaptateurs d'agents et modèles détectés automatiquement 2.3.6** — le
  registre passe de 14 à 23 : `hermes`, `pi`, `openclaw`, `antigravity`,
  `kimi`, `cursor`, `kiro`, `vibe` et `cline` rejoignent la flotte, avec leur
  commande headless issue de la documentation officielle (`auggie`, ajouté en
  2.3.5, a été retiré en 2.3.6). Dans
  « Gérer les agents », le choix d'un fournisseur lance aussitôt la détection
  des modèles disponibles (`list_provider_models`) et propose un sélecteur ;
  si la détection échoue, la saisie libre reste disponible. Hermes accepte en
  plus un fournisseur arbitraire (`OPENAI_BASE_URL`, `OPENAI_API_KEY`,
  `HERMES_MODEL`).
- **Témoin de budget dans le composer 2.3.4** — la pilule « Continuer
  l'exécution (Réinitialiser le budget) » qui s'affichait en pleine largeur
  sous le champ de saisie disparaît. Le compteur `Itérations : n/N` de la ligne
  méta devient lui-même l'action quand le budget est épuisé avec un bilan
  disponible : chip de 20 px aligné avec le badge de checkpoint et la pill
  modèle, **zéro pixel de hauteur ajoutée**. Le libellé complet reste accessible
  en infobulle et `aria-label`.
- **Endpoints API par agent et flotte activable 2.3.3** — chaque CLI de la
  flotte qui accepte un fournisseur arbitraire (`claude-code`, `opencode`,
  `codex`, `gemini`, `aider`, `goose`, `qwen`) peut désormais pointer vers
  **n'importe quel fournisseur configuré dans l'application** : URL et
  protocole du fournisseur, clé lue dans le trousseau système (jamais en base),
  modèle optionnel — injectés par variables d'environnement ou par la config
  en ligne d'OpenCode. Les agents liés à leur compte (`amp`, `copilot`,
  `droid`, `iflow`, `crush`, `plandex`) sont conservés et signalés « Compte /
  configuration locale ». Un **interrupteur par agent** décide qui appartient à
  la flotte : compteur « N activé(s) », cartes grisées, et la mission ne
  propose que les agents activés.
- **Barre de checkpoint et rail des sous-agents 2.3.2** — la bande
  `Checkpoint créé : … Restaurer l'état avant l'exécution` qui barrait toute la
  largeur au-dessus du composer disparaît : elle devient un **badge discret**
  dans la ligne méta du composer (hash court + bouton Restaurer), sans ajouter
  un seul pixel de hauteur. Le rail des sous-agents, lui, quitte le flux et
  devient une **capsule en verre** flottant en haut à droite de la zone de
  chat ; son popover de détail s'ouvre vers le bas.
- **Bandeau des sous-agents compact 2.3.1** — le panneau qui empilait jusqu'à
  trois cartes au-dessus du composer est remplacé par un **rail d'une seule
  ligne** : une pastille par mission (statut + titre tronqué), compteur global
  et bouton Lancer compacts. Le détail (statut, branche, Arrêter, tâche,
  fichiers, raisonnement, logs d'outils, rapport, diff Git) s'ouvre dans un
  **popover flottant** ancré au-dessus du rail, sans pousser le chat. Fermeture
  par clic extérieur, Échap, × ou second clic ; rien ne s'affiche quand aucun
  sous-agent n'est lancé.
- **Recherche web DeepSeek Harness 2.3.0** — outils natifs `web_search` (SAFE,
  lecture seule) et `web_fetch` (approbation réseau, anti-SSRF strict) :
  API DeepSeek Search/Fetch prioritaire, repli SearXNG/Tavily/Brave et
  extraction HTML → Markdown locale, troncature réglable, `fetch_url` conservé
  comme alias déprécié. Les outils sont exposés au serveur MCP
  `glm-desktop --mcp` et transmis automatiquement à l'adaptateur OpenCode via
  `OPENCODE_CONFIG_CONTENT`. Dans le sélecteur de modèles, l'icône Effort et
  la mention discrète du pied du composer restent inchangées.
- **Function calling côté client 2.2.2** — `/v1/chat/completions` accepte le
  tableau OpenAI `tools`, relaie les définitions au provider et renvoie
  `tool_calls` (JSON et SSE) sans **jamais exécuter** l'outil. Le tour suivant
  (`role: "tool"`, `tool_call_id`, `name`) est converti en `Message::tool_result`
  et transmis au provider. Une **allowlist** explicite (`Réglages → Serveur
  local`) et une **liste noire non contournable** (shell, écritures, worktrees,
  captures, sous-agents, connecteurs/MCP) protègent l'API ; sans allowlist, les
  requêtes `tools` sont refusées en 400 `tools_not_enabled`.
- **Conformité OpenAI 2.1.0** — les paramètres d'échantillonnage supportés
  (`temperature`, `top_p`, `max_tokens`, `stop`, `seed`, `presence_penalty`,
  `frequency_penalty`) sont réellement transmis au provider ; un paramètre non
  supporté est refusé en **400 `unsupported_parameter`**, jamais ignoré.
  `/v1/models` expose `context_length` et les capacités `vision`/`tools`/
  `embeddings`, et **`POST /v1/embeddings`** sert le modèle local
  `glm-local/embedding` (256 dimensions, troncature documentée).
- **Suite E2E de layout** — Playwright avec le Chrome système vérifie
  1024×680, 1024×768, 1366×768 et 1920×1080 sur le moteur de rendu réel :
  sessions non écrasées, 13 vues atteignables, onglets du panneau visibles,
  aucun débordement horizontal, pill modèle complète. `pnpm e2e` est intégré à
  `pnpm check` ; la preuve d'échec sur le code 2.0.0 est archivée dans
  `docs/screenshots/e2e-proof-24037df-*.png`.
- **Correctif 2.0.1** — sessions de chat visibles à toute hauteur, sidebar en
  cinq sections avec zones défilantes séparées, onglets du panneau restaurés,
  pill modèle lisible et bannière d'erreur explicite si la base échoue.
- **Serveur local compatible OpenAI** — démarrage depuis **Réglages → Serveur
  local** ou `glm serve`. Écoute `127.0.0.1` uniquement, port configurable
  (8765 par défaut), jeton Bearer optionnel stocké dans le trousseau,
  `/v1/models`, `/v1/chat/completions` (JSON et SSE) et `/v1/completions`.
- **CLI `glm` étendue** — `serve`, `models`, `chat`, `conversations
  import|list`, `automations list|run`, `prompts list|export`, en plus de
  `doctor` et `doctor benchmark`. Sortie `--json` et base alternative `--db`.
- **Import de conversations** — ChatGPT (`conversations.json` avec arbre
  `mapping`), Claude (`chat_messages`) et GLM Desktop. Détection automatique,
  aperçu, confirmation, ordre chronologique, rôles normalisés et **doublons
  ignorés** (même source ou empreinte de contenu).
- **Packaging** — paquet Arch local (`PKGBUILD` racine) et AppImage. Voir les
  limites honnêtes plus bas.
- **Migration SQLite v18** — table `imported_conversations` idempotente, aucun
  secret en base.

## État actuel — v2.11.0

| Domaine | État |
|---|---|
| Chat, providers et contexte Ollama (`num_ctx`) | ✅ |
| Botothèque complète (12 bots, mémoire dédiée, voix, stats, import/export) | ✅ |
| Sous-agents spécialisés (10 rôles, templates, budget strict, parallélisme 1–8) | ✅ |
| Bots Dots, mémoire et checkpoints Git | ✅ |
| Flotte, routage fournisseur/modèle vérifié, sous-agents et worktrees | ✅ |
| MCP stdio / HTTP / SSE et Computer Use | ✅ |
| Tâches d'arrière-plan, Mission Control, aperçu | ✅ |
| Dictée Superwhisper et synthèse Piper | ✅ |
| Conversation continue, VAD, barge-in et TTS streaming | ✅ |
| Bibliothèque de documents et RAG hybride | ✅ |
| Images (ComfyUI/A1111/OpenAI/Imagen), galerie et OCR | ✅ |
| Studio : explorateur, éditeur CodeMirror, diff et Git | ✅ |
| Automatisations cron/intervalle/connecteur/fichier | ✅ |
| Profils de sous-agents et bibliothèque de prompts | ✅ |
| Serveur local compatible OpenAI (paramètres, SSE, embeddings) | ✅ |
| Function calling OpenAI relayé, allowlist et liste noire | ✅ |
| Recherche web DeepSeek (`web_search`/`web_fetch`) et pont MCP OpenCode | ✅ |
| E2E Playwright (layout 4 résolutions, chat SSE, liens, connexions lifecycle, sauvegarde stateful, palette 10 sources, ArtCraft, axe/clavier) | ✅ 30 tests / 11 fichiers |
| Sauvegarde/restauration bundle `.glmbackup`, dry-run, conflits, Doctor Données | ✅ |
| Palette globale Ctrl+K (10 sources dont ArtCraft, clavier, <100 ms) | ✅ |
| Intégration native ArtCraft (17 apps MCP, lancement/arrêt/logs, artefacts, Studio non détecté) | ✅ |
| Accessibilité axe-core (4 vues, aucun critique/bloquant) | ✅ |
| Import ChatGPT / Claude / GLM | ✅ |
| CLI étendue et aide `glm help` | ✅ |
| Packaging Arch local / AppImage | ✅ paquet local `makepkg` + AppImage signés |
| Signature GPG des releases et updater Minisign vérifié | ✅ |
| Gouvernance, Dependabot et audit CI (`cargo audit`, `cargo deny`, npm) | ✅ |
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

## Installation

### Arch / Omarchy — paquet local

```bash
# Paquet construit localement
makepkg -si
glm --version        # 2.11.0
glm doctor           # diagnostic matériel, Ollama, agents et outils
```

`PKGBUILD` à la racine construit depuis le checkout courant et sert aussi de
base à l'AppImage. Voir [packaging/README.md](packaging/README.md).

### AppImage

```bash
chmod +x GLM-Desktop_2.11.0_amd64.AppImage
./GLM-Desktop_2.11.0_amd64.AppImage
```

## Vérifier les téléchargements

Chaque release fournit `SHA256SUMS`, sa signature `SHA256SUMS.asc`, et une
signature OpenPGP détachée `.asc` pour chaque asset. Empreinte de la clé du
projet : `ED67AB3D65E2C7A572B9BA4F2D88547EB61A7D92`.

```bash
gpg --import packaging/glm-desktop-signing.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS
gpg --verify glm-desktop-2.11.0-1-x86_64.pkg.tar.zst.asc \
  glm-desktop-2.11.0-1-x86_64.pkg.tar.zst
```

L’updater intégré vérifie en plus la signature Minisign `.pkg.tar.zst.minisig`
avec la clé publique embarquée avant d’accepter le paquet.

## Démarrage rapide

1. Installez le paquet, l'AppImage ou lancez le binaire.
2. Choisissez un modèle dans la pastille en haut de la fenêtre.
3. Pour un modèle local : `ollama pull qwen3:8b`, puis sélectionnez-le.
4. **Réglages → Modèles & Providers** : ajoutez un provider cloud (clé stockée
   dans le trousseau) ou ajustez le contexte Ollama.
5. **Réglages → Serveur local** : démarrez l'API compatible OpenAI si vous
   voulez brancher un outil externe ; générez un jeton si l'accès doit être
   authentifié. Pour le function calling, cochez explicitement les outils
   exposés puis redémarrez le serveur.
6. **Réglages → Importer des conversations** : choisissez un export ChatGPT,
   Claude ou GLM, vérifiez l'aperçu, confirmez.

## Serveur local compatible OpenAI

L'API est servie par l'application (Réglages → Serveur local) ou en headless :

```bash
glm serve                          # 127.0.0.1:8765, sans jeton
glm serve --port 9123 --token "$(openssl rand -hex 24)"
GLM_SERVER_TOKEN=… glm serve       # jeton via l'environnement
```

- **Écoute uniquement `127.0.0.1`** ; un port occupé est refusé avec un message
  explicite. Arrêt propre (bouton Arrêter, fermeture de l'app, `Ctrl+C`).
- **Authentification optionnelle** : jeton Bearer généré dans l'UI et conservé
  dans le trousseau. Sans jeton, seules les connexions locales sont acceptées.
  Le jeton n'est jamais journalisé ni affiché après sa création.
- **Modèles** : `/v1/models` liste les providers actifs. Chaque entrée donne
  `id`, `context_length`, `local`, les booléens `vision`/`tools`/`embeddings`
  (doublés dans l'objet `capabilities`). L'entrée virtuelle
  `glm-local/embedding` est toujours présente
  (`embedding_dimensions: 256`). Utilisez `provider/model` (par exemple
  `ollama-local/qwen3:8b`) ou le nom nu si le modèle est unique.

### Paramètres d'échantillonnage

Les valeurs sont validées puis **transmises au corps HTTP du provider**. Un
paramètre non supporté par le protocole actif est refusé en **400**, jamais
ignoré.

| Paramètre | Bornes | OpenAI-compatible | Ollama | Anthropic | Gemini |
|---|---|---|---|---|---|
| `temperature` | 0–2 | ✅ | ✅ | ✅ | ✅ |
| `top_p` | 0–1 | ✅ | ✅ | ✅ | ✅ |
| `max_tokens` | entier > 0 | ✅ | ✅ (`num_predict`) | ✅ | ✅ (`maxOutputTokens`) |
| `stop` | chaîne ou ≤ 4 chaînes de ≤ 256 car. | ✅ | ✅ | ✅ (`stop_sequences`) | ✅ (`stopSequences`) |
| `seed` | entier 64 bits | ✅ | ✅ | ❌ 400 | ✅ |
| `presence_penalty` | −2–2 | ✅ | ✅ | ❌ 400 | ✅ |
| `frequency_penalty` | −2–2 | ✅ | ✅ | ❌ 400 | ✅ |

Les valeurs hors bornes renvoient `invalid_parameter_value` avec le nom du
paramètre ; un paramètre supporté par le protocole mais absent du modèle donne
`unsupported_parameter`. Les erreurs gardent la forme OpenAI exacte :

```json
{"error":{"message":"`temperature` doit être compris entre 0 et 2.","type":"invalid_request_error","param":"temperature","code":"invalid_parameter_value"}}
```

### Embeddings

`POST /v1/embeddings` s'appuie sur le repli local du RAG M9 : déterministe,
sans réseau, 256 dimensions normalisées L2. `dimensions` (1–256) tronque le
vecteur puis le renormalise ; `input` accepte une chaîne ou jusqu'à 64 chaînes
(8 192 caractères chacune, 65 536 au total). `encoding_format` n'accepte que
`float`.

### Outils et function calling

Le serveur suit le protocole OpenAI mais **n'exécute jamais un outil**. Il
transmet les définitions autorisées au provider, renvoie les `tool_calls` au
client, puis accepte le tour suivant (`role: "tool"`) pour obtenir la réponse
finale. L'exécution et les approbations restent côté client.

- **Allowlist** : `Réglages → Serveur local → Outils exposés à l'API`, persistée
  dans `settings` sous `server.toolAllowlist` (JSON). Le serveur la lit **au
  démarrage** ; un redémarrage est donc nécessaire après modification.
- **Défaut sûr** : sans allowlist, toute requête contenant `tools` est refusée
  en **400 `tools_not_enabled`**.
- **Liste noire prioritaire** : `run_shell`, `run_command`, `run_in_background`,
  `write_file`, `edit_file`, `remove_worktree`, `rollback_to_checkpoint`,
  `merge_worktree`, `create_worktree`, `spawn_subagent`, `browser_evaluate`,
  `browser_click`, `save_memory`, `screenshot`, `generate_image`, ainsi que
  tout outil `connection_*` (envoi /
  connecteurs) et `mcp__*`. Ces outils ne sont **jamais** exposés, même si la
  base ou un client les demande : 400 `tool_blocked`.
- **Outils web** : `web_search` et `web_fetch` ne sont pas bloqués et peuvent
  être cochés dans l'allowlist ; le serveur les relaie sans jamais les
  exécuter (l'exécution reste côté client).
- **Validation** : `type: "function"`, noms uniques et conformes
  (`[a-zA-Z0-9_-]{1,64}`), `parameters` JSON Schema **objet**, 32 outils et
  64 Kio maximum. Un champ inconnu dans un outil est refusé, jamais ignoré.
  `tool_choice` accepte `auto` et `none` ; `required` et le forçage d'une
  fonction précise renvoient **400 `unsupported_parameter`**.
- **Réponse** : `choices[0].message.tool_calls` (`id`, `type: "function"`,
  `function.name`, `function.arguments` en chaîne JSON) et
  `finish_reason: "tool_calls"`. En SSE : chunks `delta.tool_calls` (index, id,
  type, name, arguments), puis `finish_reason: "tool_calls"` et `[DONE]`.

```bash
# 1) Demander l'outil (allowlist : read_file)
curl http://127.0.0.1:8765/v1/chat/completions \
  -H "Authorization: Bearer $GLM_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "ollama-local/qwen3:8b",
    "messages": [{"role":"user","content":"Lis notes.txt et résume-le."}],
    "tools": [{
      "type": "function",
      "function": {
        "name": "read_file",
        "description": "Lit un fichier texte du dossier de travail.",
        "parameters": {
          "type": "object",
          "properties": {"path": {"type": "string"}},
          "required": ["path"]
        }
      }
    }]
  }'

# → finish_reason: "tool_calls", message.tool_calls[0].id = "call_…"

# 2) Renvoyer le résultat : le client a exécuté read_file
curl http://127.0.0.1:8765/v1/chat/completions \
  -H "Authorization: Bearer $GLM_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "ollama-local/qwen3:8b",
    "messages": [
      {"role":"user","content":"Lis notes.txt et résume-le."},
      {"role":"assistant","content":null,"tool_calls":[{
        "id":"call_…","type":"function",
        "function":{"name":"read_file","arguments":"{\"path\":\"notes.txt\"}"}
      }]},
      {"role":"tool","tool_call_id":"call_…","name":"read_file",
       "content":"Le marsupial bondit."}
    ],
    "tools": [ /* mêmes définitions */ ]
  }'

# → finish_reason: "stop", réponse finale du modèle
```

```bash
# Santé
curl http://127.0.0.1:8765/health

# Modèles (avec jeton)
curl http://127.0.0.1:8765/v1/models \
  -H "Authorization: Bearer $GLM_TOKEN"

# Chat non streamé avec paramètres réellement transmis
curl http://127.0.0.1:8765/v1/chat/completions \
  -H "Authorization: Bearer $GLM_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "ollama-local/qwen3:8b",
    "messages": [{"role":"user","content":"Explique le RAG en trois phrases."}],
    "temperature": 0.2,
    "top_p": 0.8,
    "max_tokens": 256,
    "stop": ["FIN"],
    "seed": 42
  }'

# Chat streamé (SSE, data: … puis finish_reason + usage, [DONE])
curl -N http://127.0.0.1:8765/v1/chat/completions \
  -H "Authorization: Bearer $GLM_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "ollama-local/qwen3:8b",
    "stream": true,
    "messages": [{"role":"user","content":"Bonjour"}]
  }'

# Embeddings (256 dimensions, puis 64)
curl http://127.0.0.1:8765/v1/embeddings \
  -H "Authorization: Bearer $GLM_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"model":"glm-local/embedding","input":["Le marsupial bondit."]}'

curl http://127.0.0.1:8765/v1/embeddings \
  -H "Authorization: Bearer $GLM_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"model":"glm-local/embedding","input":"Bonjour","dimensions":64}'
```

Compatible avec tout client qui accepte un `base_url` OpenAI, par exemple :

```bash
OPENAI_BASE_URL=http://127.0.0.1:8765/v1 \
OPENAI_API_KEY="$GLM_TOKEN" \
  votre-client --model ollama-local/qwen3:8b
```

**Limites de l'API** :

- Les outils ne sont exposés que s'ils figurent dans l'allowlist et ne sont pas
  bloqués. Le serveur ne les exécute pas : un client qui ignore `tool_calls`
  n'obtiendra pas de réponse finale.
- Les rôles `tool` (avec `tool_call_id`) et l'assistant `tool_calls` sont
  transmis au provider. Le rôle historique `function` reste converti en
  contexte utilisateur.
- `parallel_tool_calls` n'est pas interprété ; le provider peut renvoyer
  plusieurs appels, tous relayés avec un `index` croissant.
- Les images data-URL des messages utilisateur sont transmises au provider
  multimodal ; les URL distantes ne sont pas téléchargées.
- L'embedding local est **lexical** (mots + trigrammes hachés), pas un modèle
  neuronal : il sert au RAG local et à la similarité de texte, pas à des
  recherches sémantiques fines.
- Anthropic n'accepte pas `temperature` et `top_p` simultanément ; les deux
  sont transmis tels quels et l'erreur amont est relayée en 502.
- Le streaming renvoie des deltas de texte et de raisonnement séparés ; le
  raisonnement (`thinking`) n'est pas exposé dans les chunks OpenAI.

## CLI `glm`

```bash
glm help
glm doctor                         # diagnostic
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

- Codes de sortie : **0** succès, **1** échec d'exécution (provider, base,
  fichier), **2** usage incorrect.
- `--db <chemin>` utilise une base alternative (tests, dépannage) sans toucher
  à `~/.local/share/glm-desktop/glm.db`.
- `glm chat` et `glm models` lisent la configuration SQLite et les clés du
  trousseau exactement comme l'application.
- `glm automations run` exécute le prompt avec le modèle du profil (ou le
  modèle actif) **sans outils**, journalise l'exécution dans `automation_runs`
  et n'enfile rien pour le démon de l'application.

## Import de conversations

Formats reconnus automatiquement :

- **ChatGPT** : `conversations.json` (arbre `mapping`, `current_node`). Seule la
  branche courante est importée ; les messages `system`, `tool` et les contenus
  non texte sont ignorés.
- **Claude** : `conversations.json` avec `chat_messages` (`sender`, `text` ou
  `content[]`), dates ISO.
- **GLM Desktop** : export JSON existant (`conversations[].session/messages`).

Chaque conversation devient une session locale ; les messages sont remis dans
l'ordre chronologique et normalisés en `user` / `assistant`. Les métadonnées de
source (identifiant, titre, dates, compteur, empreinte) sont conservées dans
`imported_conversations` — sans aucun secret. Un fichier réimporté ne crée
aucun doublon ; l'UI affiche chaque conversation avec un badge « déjà
importée » avant confirmation.

## Packaging

| Canal | Dossier | Notes |
|---|---|---|
| Arch local | `PKGBUILD` racine | build depuis le checkout, paquet local `glm-desktop-2.11.0-1-x86_64.pkg.tar.zst` |
| AppImage | `pnpm tauri build --bundles appimage` | `GLM-Desktop_2.11.0_amd64.AppImage` signée et publiée |

Seuls ces deux canaux sont pris en charge. Voir [packaging/README.md](packaging/README.md).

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
- **Réglage Effort** dans le sélecteur de modèles (icône jauge sur chaque
  ligne, clic pour cycler) : Faible (5 itérations, sans sous-agents), Moyen
  (15, défaut), Max (50, mémoire et checkpoint Git forcés, sous-agents
  autorisés), persisté dans `agent.effort`.

### Bots, mémoire et artifacts

- **Botothèque** : bots GLM, Coder et Researcher, personas dédiées, avatars
  procéduraux, bots personnalisés.
- **Mémoire persistante** : mémoire projet, préférences utilisateur et leçons
  apprises ; recherche FTS5, injection dans le prompt, gestion dans les
  réglages.
- **Checkpoints Git** avant modification et restauration en un clic.
- **Artifacts** : HTML, SVG, Mermaid et graphiques dans un panneau sandboxé,
  export HTML / Markdown / PNG.

### Documents et RAG

- **Bibliothèque locale** : PDF, DOCX, PPTX, XLSX/ODS, EPUB, HTML, TXT,
  Markdown, CSV et code. Extraction du texte et des métadonnées, quota réglable.
- **Découpage** par titres et paragraphes (~800 tokens, chevauchement 15 %),
  avec métadonnées fichier, page et section.
- **Embeddings** : Ollama (`nomic-embed-text`), OpenAI-compatible ou repli
  local déterministe si le provider est indisponible.
- **Recherche hybride** BM25 FTS5 + cosinus, fusion RRF, top-k réglable.
- **Outil agent `rag_search`** (SAFE) et injection optionnelle des meilleurs
  passages dans le prompt système, avec sources cliquables.

### Images, galerie et OCR

- **Génération locale** : ComfyUI et Automatic1111, sans réseau externe.
- **Génération cloud opt-in** : OpenAI (`gpt-image-1`) et Gemini/Imagen,
  désactivée par défaut, approbation à chaque appel.
- **Galerie** : grille, favoris, filtre, export PNG, envoi au chat ; PNG dans
  `~/.local/share/glm-desktop/images/`.
- **OCR** : outil `ocr` (tesseract) et OCR des PDF scannés page par page.

### Agents, flotte et MCP

- Flotte de 24 adaptateurs headless avec routage fournisseur/modèle vérifié, worktrees Git isolés, kanban, diff,
  merge supervisé et tests avant intégration.
- Sous-agents configurables (profil, modèle, prompt, outils, budget) et vue
  d'orchestration temps réel.
- Serveur MCP intégré (`glm-desktop --mcp`) et clients stdio / HTTP / SSE.
  Il expose aussi `web_search` et `web_fetch` (même logique que le chat) ;
  l'adaptateur OpenCode les reçoit automatiquement via `OPENCODE_CONFIG_CONTENT`
  (pont MCP `glm-desktop --mcp`, désactivable dans Réglages → Intégrations).
- Outils MCP soumis à approbation, liste noire et blocage des arguments
  référençant un secret.

### ArtCraft (2.10.0)

- **17 apps Crafting** intégrées nativement via leur serveur **MCP officiel**
  (PhotoCraft, VectorCraft, FilmCraft, LightCraft, PdfCraft, EffectCraft,
  AniCraft, DesignCraft, FigCraft, TextureCraft, MaterialCraft, SoundCraft,
  WordCraft, DeckCraft, CADCraft, GridCraft, Craft Anything), avec racines MCP
  confinées pour les apps qui l'exigent (AniCraft, FigCraft, TextureCraft,
  WordCraft, etc.).
- **Réglages → ArtCraft** : cartes par app (version, dot installée/non
  détectée/en cours, chemin, nombre d'outils MCP), dossier de la suite et
  dossier de travail des artefacts configurables, Ouvrir / Arrêter / Logs /
  Tester, guide d'installation par app manquante et carte dédiée **ArtCraft
  Studio** (non détectée sur cette machine, aucun faux outil).
- **Outils agents** : chaque outil MCP devient `artcraft__<app>__<outil>`
  classé SAFE/WRITE/DESTRUCTIVE/PRIVILEGED ; allowlist, liste noire et budgets
  existants respectés ; **approbation UI obligatoire** pour toute
  écriture/suppression/export (jamais auto-approuvée, même en mode confiance) ;
  préfixe bloqué côté serveur local OpenAI.
- **Artefacts** : collecte des fichiers créés/modifiés et des images PNG
  renvoyées par les MCP dans le dossier de travail, provenance (app, outil,
  chemin, session), liste dans Réglages → ArtCraft et ouverture dans l'app
  d'origine ; résultats visibles dans la session.
- **Documentation et preuves** : [ARTCRAFT.md](docs/ARTCRAFT.md), migration
  SQLite v23, test d'intégration réel par app installée (17 apps), E2E
  `artcraft.spec.ts`. Voir aussi [Limites connues](#limites-connues).

### Recherche web DeepSeek

- `web_search` (SAFE, lecture seule) interroge l'API DeepSeek Search
  (`POST /v1/tools/search`) avec la clé `deepseek` du Secret Service et renvoie
  titre, URL, date, extrait, résumé et score ; repli automatique sur SearXNG,
  Tavily ou Brave si configurés ou si la clé est absente.
- `web_fetch` lit une page publique (API DeepSeek Fetch, sinon extraction
  locale HTML → Markdown) avec troncature stricte (`integrations.webFetchMaxChars`,
  20 000 caractères par défaut). Il demande une approbation réseau et bloque
  les adresses locales/privées (anti-SSRF, y compris via DNS et redirections).
  `fetch_url` reste un alias déprécié.
- Le serveur local n'exécute jamais ces outils : il peut seulement les exposer
  via `server.toolAllowlist` (exécution côté client).

### Computer Use et arrière-plan

- Playwright MCP pré-configuré : navigation, clic, capture, évaluation JS et
  lecture de la console.
- `run_in_background` et `check_background_task` pour les commandes longues.
- **Mission Control** (`Ctrl+Maj+T`), aperçu navigateur (`Ctrl+Maj+U`).

### Voix

- **Dictée** : Superwhisper d'Omarchy, repli whisper-cli ou commande
  personnalisée.
- **Synthèse** : Piper local, voix `.onnx` détectée automatiquement.
- **Mode conversation** : écoute continue, VAD réglable, envoi automatique,
  lecture phrase par phrase et barge-in.

### Données, sauvegarde et palette (2.9.0)

- **Réglages → Données** : export/restauration d’un bundle unique
  `.glmbackup` (ZIP avec `manifest.json`, `glm.db` et `secrets.json`
  optionnel). La base est copiée via l’API backup SQLite (cohérente avec WAL) ;
  le manifeste porte version, schéma, compteurs et empreinte SHA256.
- **Secrets** : exclus par défaut ; leur inclusion exige l’activation du
  commutateur puis une confirmation dédiée (avertissement : secrets en clair).
  À la restauration, un second commutateur (désactivé par défaut) autorise leur
  réécriture dans le trousseau.
- **Restauration** : inspection dry-run avant écriture (intégrité, schéma,
  compteurs, conflits d’identifiants), choix **Écraser** (snapshot SQLite
  complet), **Fusionner** (`INSERT OR IGNORE` sur les tables connues) ou
  **Dupliquer** (nouveaux identifiants pour sessions/messages, bots, rôles,
  agents, prompts, automatisations), confirmation, sauvegarde préalable
  automatique dans `backups/`, vérification des compteurs sur Écraser et
  redémarrage proposé.
- **Sauvegardes automatiques** : avant toute migration future, instantané
  SQLite dans `<data_dir>/backups/glm-pre-migration-vN-….db` avec rotation des
  3 dernières ; rotation identique pour les sauvegardes pré-restauration.
- **Doctor Données** : intégré à Réglages → Données et au dialog Doctor
  (intégrité SQLite, taille, schéma, dernière sauvegarde, sauvegardes
  listées, intégrité du dernier bundle exporté/restauré).
- **Palette Ctrl+K / Cmd+K** : 10 groupes (conversations, messages via
  `search_messages_hybrid`, documents via FTS, bots, compétences, connexions,
  automatisations, prompts, apps et artefacts ArtCraft, sections de réglages) ;
  aucun nouvel index, récent d’abord, filtre insensible aux accents, navigation
  flèches/Entrée/Échap, groupes et état actif accessibles. Budget mesuré
  < 100 ms.

### Automatisations, profils et prompts

- Déclencheurs **cron**, intervalle, connecteur et fichier, file persistée,
  limite de 2 exécutions simultanées, historique et annulation.
- Exécution réelle avec le pipeline LLM + outils et les approbations du chat.
- Bibliothèque de prompts (tags, catégories, favoris) importable/exportable.

### Studio Git & fichiers

- Explorateur du dossier de travail, recherche, éditeur **CodeMirror 6** avec
  sauvegarde approuvée.
- Viewer de diff unifié ou côte à côte, application/rejet de hunk, statut,
  graphe de branches, blame et stash.
- Les secrets (`.env`, `.ssh`, clés) et les dossiers de build sont exclus.

## Sécurité et vie privée

- **Clés et jetons dans le Secret Service** (gnome-keyring / KWallet), jamais
  dans SQLite, les logs ou un fichier de configuration.
- **Serveur local** : boucle locale uniquement, jeton Bearer optionnel,
  comparaison à temps constant. Aucun outil n'est exécuté par le serveur ; seuls
  les outils de l'allowlist et hors liste noire sont exposés (shell, écritures,
  worktrees, captures, sous-agents et connecteurs/MCP toujours bloqués).
- **Classification des outils** : SAFE, WRITE, DESTRUCTIVE, PRIVILEGED.
- **Approbations** ponctuelles, session ou persistantes, révocables ; liste
  noire par défaut pour shell, écritures, réseau et outils MCP.
- **Sandbox** `bwrap` pour les outils qui exécutent du code ; chemins sensibles
  bloqués.
- **Aucune télémétrie** ; cloud désactivable globalement.

## Prérequis

```bash
# Build et exécution (Arch / Omarchy)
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
pnpm test          # vitest (UI)
pnpm e2e           # Playwright, Chrome système, 30 tests (layout, chat SSE, liens, connexions lifecycle, backup, palette ArtCraft, axe/clavier)
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

Tout-en-un : `pnpm check` (nécessite `cargo` dans le `PATH`) ; la suite E2E
est exécutée en dernier.

La suite E2E utilise `/usr/bin/google-chrome-stable` (ou Chromium) détecté sur
le système : aucun navigateur Playwright n'est téléchargé. Les échecs et leurs
captures sont archivés dans `apps/desktop/e2e-artifacts/`. Pour une capture de
référence pendant un passage réussi : `E2E_CAPTURE=1 pnpm e2e`.
Pour construire l'AppImage : `pnpm tauri build --bundles appimage`.
Pour le paquet Arch : `makepkg -si`.

**Génération locale (optionnelle)** : lancez ComfyUI sur
`http://127.0.0.1:8188` ou Automatic1111 avec `--api` sur
`http://127.0.0.1:7860`. Sans ces services, la galerie, l'OCR et les providers
cloud restent utilisables.

## Architecture

```
apps/desktop/          Tauri 2 + React 19 (UI + src-tauri Rust)
crates/                glm-core, glm-llm, glm-server, glm-connect, glm-agents,
                       glm-mcp, glm-memory, glm-voice, glm-tools, glm-avatars, glm-cli
packages/ui            tokens CSS « Graphite Aurora »
packages/shared        types IPC partagés
packaging/             .desktop, clé GPG, polices
docs/                  ARCHITECTURE, DESIGN, ADAPTERS, OMARCHY,
                       DECISIONS, PERFORMANCE, CHANGELOG
```

- Rust : providers LLM, serveur HTTP local, outils sandboxés, MCP, SQLite,
  import, worktrees, connecteurs, sécurité, voix.
- TypeScript : UI React, stores Zustand, i18n fr/en, design system.
- IPC Tauri typé, événements temps réel pour le streaming, les agents et les
  tâches.

## Documentation

- [ARCHITECTURE](docs/ARCHITECTURE.md) — crates, flux de données, serveur local
- [DESIGN](docs/DESIGN.md) — design system Graphite Aurora
- [ADAPTERS](docs/ADAPTERS.md) — adaptateurs de CLIs d'agents
- [OMARCHY](docs/OMARCHY.md) — intégration Hyprland, raccourcis, notifications
- [PACKAGING](packaging/README.md) — paquet Arch local et AppImage
- [ARTCRAFT](docs/ARTCRAFT.md) — intégration native des 17 apps ArtCraft et limites
- [DECISIONS](docs/DECISIONS.md) — choix techniques et arbitrages
- [PERFORMANCE](docs/PERFORMANCE.md)
- [RELEASE](docs/RELEASE.md) — clés, signature, publication et vérification
- [SÉCURITÉ](SECURITY.md) — signalement responsable
- [CONTRIBUER](CONTRIBUTING.md)
- [CHANGELOG](docs/CHANGELOG.md)

## Limites connues

- **Distribution** : seuls le paquet Arch local et l'AppImage sont pris en
  charge.
- **Paramètres d'échantillonnage dépendants du provider** : les pénalités et
  `seed` ne sont pas supportés par tous les protocoles ; ils sont refusés en
  400 plutôt qu'ignorés (tableau ci-dessus). Anthropic refuse la combinaison
  `temperature` + `top_p`, relayée depuis l'amont.
- **Outils via l’API locale** : `tools`/`tool_choice` sont validés et relayés
  au provider (allowlist explicite, liste noire prioritaire, refus par défaut
  `400 tools_not_enabled`/`tool_blocked`), mais le serveur **n’exécute jamais**
  l’outil : l’exécution et les approbations restent côté client.
- **E2E** : la suite couvre le layout, le budget, les sous-agents, les tableaux,
  le chat, les connexions, la sauvegarde/restauration, la palette Ctrl+K et
  l’accessibilité axe dans Chrome système avec des mocks locaux ; elle ne
  remplace pas les tests natifs Tauri ni les providers réels. Elle exige un
  environnement graphique headless fonctionnel.
- **Import** : seuls les trois formats documentés sont reconnus ; les pièces
  jointes, images et tool calls des exports ne sont pas réimportés. Les dates
  absentes retombent sur la date d'import.
- **ArtCraft** : les 17 apps Crafting installées sont intégrées par leur
  serveur MCP officiel headless ; **ArtCraft Studio n'est pas installée** sur
  cette machine (carte dédiée « non détectée » + guide d'installation, aucun
  faux outil). Les apps communautaires (SolidCraft, MailCraft, NoteCraft) ne
  font pas partie des 17 apps ArtCraft. Détail dans `docs/ARTCRAFT.md`.

## Contribuer

Les rapports de bug et suggestions passent par les
[issues](https://github.com/actionazero/glm-desktop/issues) et les modèles
GitHub. Pour une contribution : lire [CONTRIBUTING.md](CONTRIBUTING.md), fork,
branche, `pnpm check`, puis pull request. Les vulnérabilités se signalent en
privé via [SECURITY.md](SECURITY.md). Aucun secret ne doit être commité.

## Licence

[MIT](LICENSE).
