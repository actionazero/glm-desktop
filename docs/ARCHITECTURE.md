# Architecture

## Vue d'ensemble

Monorepo pnpm + Cargo. L'UI ne parle jamais directement au réseau ni aux fichiers :
elle passe par des **commandes Tauri** et reçoit des **événements** streamés.

```
UI React → commande Tauri → glm-core
  → routeur (local Ollama / cloud opt-in / agent externe)
  → assemblage prompt (persona + mémoire RAG + outils + skills)
  → glm-llm  ou  glm-agents (adaptateur CLI)
  → événements streamés (token, tool_use, file_change, cost, status)
  → UI (append-only, sans re-render global)
```

La boucle d'outils est bornée à **8 itérations** par message. Tout est persisté :
sessions, traces, coûts, tokens, diffs.

## Crates Rust

| Crate | Rôle | Jalon |
|---|---|---|
| `glm-core` | Domaine : bots, sessions, messages, routage, chemins de données | M0 |
| `glm-llm` | Providers (Ollama, OpenAI-compatible, Anthropic, Google), streaming, tool-calling normalisé | M1 |
| `glm-agents` | Adaptateurs de CLIs, flotte, worktrees git isolés, merge supervisé | M4–M8 |
| `glm-mcp` | Client MCP stdio + **HTTP streamable**, serveur MCP intégré (`--mcp`) | M3–M8 |
| `glm-memory` | SQLite (WAL), FTS5, bots, mémoire, RAG, documents, galerie, profils, prompts, automatisations, import | M1–M14 |
| `glm-voice` | VAD énergétique, phrases, WAV et réglages voix — logique pure | M5 / M11 |
| `glm-tools` | Outils sandboxés via `bwrap` (primitives) | M2 |
| `glm-connect` | Connecteurs applicatifs (16 services), OAuth2/PKCE, capacités, sync et approbations | 2.7 |
| `glm-server` | Serveur HTTP local compatible OpenAI (auth, SSE, échantillonnage, embeddings, function calling relayé), partagé app/CLI | M14–2.2 |
| `glm-cli` | Binaire `glm` : diagnostic, benchmark, serveur, chat, import, prompts, plugins | M6 / M14 / T8 |
| `glm-plugins` | Chargeur déclaratif de plugins de capacité (skills, MCP, bin, permissions) | T8 |

`apps/desktop/src-tauri` est le seul binaire graphique. Il expose les commandes
Tauri et délègue au domaine.

Le périmètre produit (cœur validé, étendu, à revérifier, retiré) est défini
dans [MODULES.md](MODULES.md).

## Données

Tout vit dans `~/.local/share/glm-desktop/` (respect de `XDG_DATA_HOME`) :

```
glm-desktop/
├── glm.db              # SQLite (WAL, FTS5, bots, mémoire, documents, vecteurs)
├── skills/<nom>/SKILL.md
├── plugins/<nom>/      # plugins de capacité déclaratifs (plugin.json, skills, bin)
├── bots/               # packs importés
├── artifacts/          # exports locaux
├── images/             # PNG générés (galerie, noms horodatés + empreinte)
├── voice/              # segments captés et WAV Piper (nettoyés après usage)
└── logs/               # journal d'audit local
```

Aucun secret dans SQLite : keyring Secret Service, sinon vault `age` chiffré.

## IPC

- Commandes : `invoke("app_info")` au démarrage (M0) ; chat, bots, flotte ensuite.
- Événements (constantes dans `packages/shared/src/index.ts`) :
  `chat://token`, `chat://thinking`, `chat://done`, `chat://error`,
  `chat://tool`, `chat://approval`, `fleet://update`, `agent://status`,
  `documents://progress`, `images://generated`, `subagent://update`,
  `automation://run`, `automation://update`.
- Commandes M13 : `subagent_profiles_list`, `subagent_profile_save`,
  `subagent_profile_delete`, `tools_catalog`, `subagent_start`,
  `prompts_list`, `prompt_save`, `prompt_delete`, `prompt_duplicate`,
  `prompts_export`, `prompts_import`, `automations_list`, `automation_get`,
  `automation_save`, `automation_delete`, `automation_set_enabled`,
  `automation_runs_list`, `automation_run_now`, `automation_cancel_run`,
  `automation_preview_cron`, `preview_skill_url`, `import_skill_draft`.
- Commandes M14 : `server_status`, `server_start`, `server_stop`,
  `server_set_port`, `server_generate_token`, `server_clear_token`,
  `server_tools_catalog`, `server_tool_allowlist_get`,
  `server_tool_allowlist_set`, `conversations_preview`,
  `conversations_import`. Aucun nouvel événement : l'import est synchrone et
  l'état du serveur est interrogé à la demande.
- Commandes M12 : `studio_list_dir`, `studio_search_files`,
  `studio_read_file`, `studio_save_file`, `studio_apply_hunk`,
  `studio_git_available`, `studio_git_status`, `studio_git_log`,
  `studio_git_branches`, `studio_git_blame`, `studio_git_stash_list`,
  `studio_git_stash_push`, `studio_git_stash_pop`, `studio_git_diff`.
- Commandes M11 : `voice_conversation_start`, `voice_conversation_stop`,
  `voice_conversation_status`, `voice_interrupt`, `voice_push_transcript`,
  `voice_speak_text`, `voice_speak_push`, `voice_speak_flush`.
  Événements : `voice://state`, `voice://transcript`, `voice://level`.
- Commandes M10 : `images_generate`, `images_list`, `images_providers`,
  `images_models`, `images_delete`, `images_favorite`, `images_export`,
  `images_open`.
- Commandes M9 : `documents_list`, `documents_ingest`, `documents_reindex`,
  `documents_delete`, `documents_search`, `documents_stats`,
  `documents_open_path`, `search_messages_hybrid`.
- Commandes M1 : `list_sessions`, `create_session`, `rename_session`,
  `delete_session`, `list_messages`, `branch_session`, `send_message`,
  `stop_generation`, `regenerate`, `edit_message`, `ollama_models`,
  `export_session`, `list_bots`, `create_bot`, `update_bot`, `delete_bot`,
  `set_session_bot`, `list_memories`, `add_memory`, `delete_memory`,
  `search_memories`, `search_messages`, `hardware_info`, `list_skills`,
  `create_skill`, `delete_skill`, `web_search`, `web_fetch`, `list_mcp_servers`,
  `connect_mcp_server`, `disconnect_mcp_server`, `call_mcp_tool`,
  `save_mcp_server`, `delete_mcp_server`, `ingest_attachment`,
  `list_attachments`, `delete_attachment`, `attachment_text`, `detect_agents`,
  `start_fleet`, `list_agent_runs`, `get_agent_run`, `stop_agent_run`,
  `delete_agent_run`, `paste_clipboard_image`, `save_text_file`, `voice_status`,
  `dictate`, `speak`, `list_providers`, `save_provider`, `delete_provider`,
  `test_provider`, `list_provider_models`, `list_all_models`, `get_settings`,
  `set_setting`, `db_stats`, `run_doctor`, `run_benchmark`, `export_data`,
  `purge_attachments`, `cleanup_fleet_worktrees`, `resolve_tool_approval`,
  `list_tool_calls`, `propose_fleet_merge`, `apply_fleet_merge`,
  `cleanup_fleet_merge`, `export_artifact_png`, `export_conversation_pdf`,
  `resolve_mention_path`.
- Streaming : channels Tauri, append-only côté UI (pas de re-render global).


## Plugins déclaratifs (T8.9)

`glm-plugins` charge des plugins de capacité sans exécuter de code au
chargement : manifeste strict `plugin.json`, permissions mappées vers les
scopes d'approbation existants, skills avec frontmatter `plugin: <nom>`,
serveurs MCP avec `bin/` injecté dans `PATH`. CLI `glm plugins
list|check|install|remove` ; guide dans `docs/PLUGIN_GUIDE.md`.

La permission `gallery` active la Galerie réseaux sociaux (module optionnel
hors du cœur) : sans plugin la déclarant, la vue Galerie et sa section de
réglages restent masquées. L'exemple `plugins-optionnels/gallery` fournit le
manifeste, la compétence d'activation et le bundle UI ; `plugins.galleryEnabled`
est synchronisé à l'enregistrement/la désinstallation des plugins.

### UI de plugin dynamique (Galerie extraite)

- **Source** : `plugins-ui/gallery/` (package pnpm `@glm/plugin-gallery-ui`)
  contient `GalleryView`, `SettingsImages`, `SocialPresetPicker`,
  `DeclineDialog`, le store `gallery`, `imageJobs`, `useImageGenerationConfig`,
  `lib/images`, `lib/socialPresets` et `gallery.css`. Il est compilé en module
  ES autonome (React/ReactDOM inclus, CSS extrait) vers
  `plugins-optionnels/gallery/ui/build/`.
- **Manifeste** : `ui.entry`, `ui.css` et `ui.views` (id, titres fr/en, icône,
  `settings`) sont validés par `glm-plugins` (chemins relatifs, fichiers
  existants, 8 Mo max, vues uniques).
- **Chargement** : commandes Tauri `plugin_ui_views` (métadonnées des vues) et
  `plugin_ui_bundle(plugin, view)` (JS + CSS). Le front injecte le CSS puis
  importe le bundle via un Blob URL ESM (`script-src 'self' blob:` dans la CSP)
  et appelle `mount(container, host)` ; `host` fournit locale, dictionnaires
  i18n, `setView`, `attachFile`, provider/modèle actifs et, pour les réglages,
  `providers`, `get`, `update`, `imageProviderId`. `update(host)` propage les
  changements sans remonter l'interface ; `unmount()` nettoie le root React.
- **Hôte** : `PluginSlot` monte les vues `images` (App) et `images` settings
  (SettingsView) uniquement quand la vue est déclarée par un plugin installé.
  En développement/E2E sans backend, Vite sert le bundle compilé sur
  `/@glm-plugin/gallery.{js,css}` ; les tests Vitest enregistrent le module via
  `registerPluginModuleForTests`. Le cœur ne contient plus de composant Galerie.

Les capacités YouTube et Studio vidéo introduites en 2.14.0, ainsi que
l'intégration ArtCraft, ont été retirées de l'application. La migration SQLite
**v35** supprime leurs tables, leurs serveurs MCP et leurs réglages résiduels.

## Connecteurs applicatifs (2.7)

`crates/glm-connect` est indépendant du Secret Service : il reçoit un jeton ou
un mot de passe déjà résolu par l'application et ne journalise jamais de
secret. Onze services sont enregistrés (Telegram, WhatsApp, Discord, Matrix,
Gmail, Google Calendar, IMAP/SMTP, Outlook/M365, Notion, GitHub, Slack ;
Obsidian a été retiré en 2.7.2). Chaque `ConnectorId` déclare sa catégorie
(`messaging`, `email-calendar`, `productivity`), son type
d'authentification (`token`, `oauth2`, `password`, `gateway`), ses capacités
(`read_messages`, `send_message`, `list_channels`, `read_events`,
`create_event`, `search_notes`, `read_note`, `create_page`, `list_repos`,
`read_issues`, `create_issue`) et son URL par défaut.

```
Connexions (UI Réglages)
  → connection_set_token / connection_set_password / OAuth loopback PKCE
       → Secret Service (glm-desktop / connection/<id>) + ping live (getMe, /user, /me, IMAP)
       → status connected | error (error_code stable) | needs_auth
  → boucle Tokio de fond (première passe ~2 s, puis connections.interval 30–900 s)
       → sync par service : events / logs / conversation_conversations
       → backoff 30 s → 2 min → 5 min (connections.retry_count/next_retry_at)
       → connection_logs (kind, items, niveau, message) + connection_events
  → outils connection_<id>_<capacité> (lecture seule par défaut)
       → envoi : toggle « permettre l'envoi » + approbation obligatoire à chaque appel
```

Les lectures sont SAFE ; les écritures (envoi de message, création d'événement
ou d'issue/page) exigent l'approbation de l'utilisateur, même en mode
confiance. Le flux Telegram persiste son offset, les erreurs 401/403/429 et
réseau sont classées (`auth`, `rate_limit`, `network`, `api`, `denied`,
`dependency`, `pairing`), et `glm doctor` ajoute une section Connexions avec
l'action corrective adaptée. Les secrets restent dans le Secret Service et
sont purgés au retrait d'un connecteur (migration SQLite v22 pour Obsidian).

## Documents et RAG (M9)

La migration SQLite v15 ajoute `documents`, `document_chunks`,
`document_chunks_fts` (FTS5 avec triggers) et `embedding_cache` (clé
`content_hash` + `model`). Toutes les créations sont idempotentes
(`IF NOT EXISTS`). Aucun secret n'est stocké : les clés OpenAI restent dans le
Secret Service.

```
fichier → attachments::extract_with_meta (PDF/DOCX/PPTX/XLSX/EPUB/HTML/TXT/MD/CSV)
        → chunk_document (~3 200 car., chevauchement 15 %, page/section)
        → embed_hashed (cache hash+modèle, lots de 32)
        → document_chunks (texte + BLOB f32 little-endian)
```

- **Embeddings** : Ollama `/api/embed` (repli `/api/embeddings`), OpenAI
  `/v1/embeddings`, ou repli local déterministe (`local-hash-256` : mots et
  trigrammes hachés, normalisés L2) si le provider échoue. Le modèle réellement
  utilisé est inscrit sur chaque extrait et sur le document.
- **Vecteurs** : `sqlite-vec` n'est pas requis. Les BLOB `f32` sont relus en
  Rust et comparés par cosinus.
- **Recherche** : BM25 FTS5 et classement cosinus fusionnés par Reciprocal Rank
  Fusion (`k = 60`), top-k par défaut 8. `search_messages_hybrid` applique le
  même principe aux messages à partir des candidats BM25, sans modifier
  `search_messages`.
- **Ingestion** : une seule file sérialisée (`AppState::documents_lock`), un
  événement `documents://progress` par document (`indexing`, `ready` ou
  `failed`). Le quota (`documents.quotaMb`, 512 Mo par défaut) est vérifié
  avant extraction.
- **Agent** : `rag_search(query, top_k)` est classé SAFE, en lecture seule. Ses
  résultats citent `nom · page/section`, un score et `Fichier : <chemin>`, ce
  qui permet à l'UI d'afficher des puces de sources cliquables. L'injection
  automatique dans le prompt (`documents.inject`) ajoute 4 passages BM25.

## Images, galerie et OCR (M10)

La migration SQLite v16 ajoute la table `images` (métadonnées uniquement :
`id`, `path`, `prompt`, `provider`, `model`, `width`, `height`, `bytes`,
`favorite`, `created_at`) avec index sur la date et le provider. Le PNG reste
sur disque, dans `~/.local/share/glm-desktop/images/`, nommé
`AAAAMMJJ-HHMMSS-<empreinte>.png`.

```
prompt → images::ImageConfig::load (réglages + provider/clé Secret Service)
       → ComfyUI (/prompt + /history + /view) | A1111 (/sdapi/v1/txt2img)
       | OpenAI (/v1/images/generations) | Gemini-Imagen (:predict)
       | OpenRouter (/api/v1/images, modèles /api/v1/images/models)
       → normalisation PNG (conversion JPEG/WebP/GIF via crate image)
       → images/ + ligne SQLite
```

- **Providers locaux** : ComfyUI construit un workflow txt2img minimal et
  attend la fin via `/history/<prompt_id>` (400 ms, délai réglable) ; A1111
  appelle `txt2img` et décode les images base64. Aucun secret n'est requis.
- **Découverte des modèles** : `images_models` interroge le provider actif
  (`object_info/CheckpointLoaderSimple` pour ComfyUI, `sdapi/v1/sd-models`
  pour A1111, `/v1/models` pour OpenAI, `/v1beta/models` pour Gemini/Imagen,
  `/api/v1/images/models` pour OpenRouter) et alimente la sélection des
  modèles dans Réglages → Images (datalist + rafraîchissement + erreurs).
  OpenRouter est distingué d'un provider OpenAI-compatible générique par son
  identifiant/hôte ; ses réponses binaires sont converties en PNG.
- **Providers cloud** : OpenAI, Gemini/Imagen et OpenRouter exigent `images.cloudEnabled`
  (désactivé par défaut), le cloud global autorisé et une clé lue dans le
  Secret Service. Chaque appel d'outil cloud passe par l'approbation ; un
  provider local est exécuté directement (verdict SAFE).
- **Outil `generate_image(prompt, size)`** : taille bornée 256–2048 et
  arrondie au pas de 64, retourne chemin + provider + modèle et émet
  `images://generated`. L'image n'est pas rattachée automatiquement à la
  conversation pour éviter les renvois ; l'UI l'envoie depuis la Galerie.
- **Galerie** : liste filtrable par provider, import des PNG déposés
  manuellement, favoris, export, suppression et envoi au composer
  (`attachFile`). Les miniatures passent par le protocole `asset:` limité à
  `$APPDATA/glm-desktop/images/**` et `$HOME/.local/share/glm-desktop/images/**`
  (feature `protocol-asset`).
- **OCR** : `attachments::ocr_image_file` (tesseract) valide les langues contre
  `tesseract --list-langs` et se replie sur celles installées. L'outil
  `ocr(image_path, lang)` est SAFE. Pour un PDF sans couche texte,
  `attachments::ocr_pdf_pages` rend chaque page à 200 dpi avec
  `pdftoppm`/`pdftocairo`, l'OCRise, puis M9 ingère le texte obtenu.
- **Vision** : `commands::vision_route` conserve le modèle actif s'il est
  multimodal, sinon utilise `vision.provider`/`vision.model` ; la route est
  appliquée à l'envoi, la régénération, l'édition et la reprise.

## Voix conversationnelle (M11)

`apps/desktop/src-tauri/src/conversation.rs` orchestre les processus audio ;
`crates/glm-voice` contient la logique pure (VAD, phrases, WAV, réglages).

```
mode conversation
  ├─ fil de capture : pw-record --raw s16 16 kHz mono (micro Superwhisper)
  │    └─ trames 20 ms → EnergyVad (seuil RMS réglable, pré-roll 300 ms)
  │         ├─ fin de parole (300–2000 ms) → WAV segment
  │         │    └─ fil de transcription (Superwhisper) → voice://transcript
  │         └─ pendant « Parole » : VAD de barge-in (×2,5) → kill Piper/aplay
  ├─ fil de lecture : file de phrases → piper (WAV) → aplay (PID publié)
  └─ état partagé : écoute / réflexion / parole → voice://state + voice://level
```

- **Capture** : un seul `pw-record` reste ouvert pendant le mode ; le pré-roll
  conserve 300 ms avant l'attaque. La transcription tourne dans un fil séparé
  et les trames reçues pendant « Réflexion » sont jetées, ce qui évite de
  remplir le tampon PipeWire.
- **Lecture streaming** : l'UI pousse chaque delta de génération via
  `voice_speak_push` (autoRead ou mode conversation). Le backend accumule et
  émet les phrases complètes ; `voice_speak_flush` lit le reliquat.
  `store/voice.ts` s'abonne au store chat, sans dépendance inverse.
- **Barge-in** : `VoiceEngine::interrupt_playback` incrémente la génération,
  vide la file et tue le PID courant (`SIGTERM`, puis `SIGKILL`). Le fil de
  lecture vérifie sa génération avant chaque phrase et toutes les 30 ms pendant
  `aplay`. L'UI reçoit `barge_in: true` et n'envoie plus les tokens restants de
  ce message à Piper.
- **Réglages** (table `settings`, aucun secret) : `voice.vadSensitivity`,
  `voice.silenceMs`, `voice.lengthScale`, `voice.volume`, `voice.bargeIn`,
  `voice.autoRead`, `voice.conversationAutostart`, `voice.piperVoice`,
  `voice.sttProvider`, `voice.whisperModel`, `voice.sttCommand`. Ils sont
  bornés par `glm_voice::VoiceSettings::sanitized`. La vitesse et le volume
  Piper sont relus à chaque phrase ; le VAD et le silence s'appliquent au
  prochain démarrage de l'écoute (redémarrer le mode après modification).
- **Choix VAD** : énergétique plutôt que Silero (`ort` + modèle lourd) ;
  documenté dans le CHANGELOG. La limite principale reste l'écho des
  haut-parleurs, d'où un seuil de barge-in plus élevé et la recommandation
  d'un casque.

## Studio Git & fichiers (M12)

La vue **Studio** réunit l'explorateur, l'éditeur et Git autour du dossier de
travail (`workspace.workingDir`). `apps/desktop/src-tauri/src/studio.rs`
contient la logique testable ; `commands_studio.rs` expose les commandes
Tauri ; `store/studio.ts` centralise l'état côté UI.

```
Studio
  ├─ Fichiers : studio_list_dir (paresseux) + studio_search_files
  │    └─ studio_read_file → texte | image (data URL) | binaire
  ├─ Éditeur CodeMirror 6
  │    └─ studio_save_file(approved) → Sandbox::write_text (glm-tools)
  ├─ Diff : parseur unifié côté UI (lib/diff.ts)
  │    └─ studio_apply_hunk(approved) → vérification puis écriture
  └─ Git : status / log --graph / branches / blame / stash / diff
       └─ stash push|pop et apply hunk : approved: true obligatoire
```

- **Périmètre** : `Workspace::open` lit le dossier de travail (repli `$HOME`)
  et le canonicalise. `Workspace::resolve` refuse les chemins absolus, `..`,
  le dossier `.git`, les secrets `glm_tools::security::is_sensitive_path` et
  les liens symboliques hors racine. Les dossiers de build sont ignorés
  (`.git`, `node_modules`, `target`, `dist`, `.venv`, `__pycache__`, `.next`,
  `.turbo`). Git n'est proposé que si le dossier de travail est **la racine**
  du dépôt (`git rev-parse --show-toplevel`) : un sous-dossier serait renvoyé
  avec des chemins relatifs à la racine du dépôt, hors du périmètre validé.
- **Git sans shell** : `tokio::process::Command` avec `git -C <dir> -c
  core.quotePath=false <args>`, environnement minimal (`PATH`, `HOME`,
  `LANG`, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `GIT_PAGER=cat`),
  `kill_on_drop` et timeout de 15 s. Aucun argument n'est interpolé dans une
  chaîne de shell. `--src-prefix=a/ --dst-prefix=b/` normalise les diffs même
  si `diff.mnemonicPrefix` est activé.
- **Diff et secrets** : `filter_sensitive_diff` retire toute section
  `diff --git` dont la cible est sensible avant de renvoyer le texte à l'UI.
  `parse_status` ignore de la même façon les fichiers sensibles.
- **Hunk** : `studio_apply_hunk` reçoit `oldStart`/`newStart`, les lignes
  attendues et les lignes de remplacement. Il localise la séquence exacte
  (position du hunk, puis ±200 lignes), refuse une correspondance absente ou
  ambiguë, puis écrit le fichier avec le style de fin de ligne d'origine.
  `direction: "revert"` inverse la substitution, ce qui implémente le rejet.
- **Écritures** : `studio_save_file` et `studio_apply_hunk` exigent
  `approved: true` ; l'UI n'envoie cette valeur qu'après un `ConfirmDialog`.
  Le stash suit le même contrat. Aucun `git reset --hard`, aucun force push,
  aucun commit ni merge n'est exposé.
- **Éditeur** : `lib/codemirror.ts` crée l'`EditorView` (numéros de ligne,
  historique, pliage, thème Graphite Aurora par tokens CSS) ; les langages
  sont chargés en `import()` dynamique depuis `lib/editorLang.ts`. La
  sauvegarde compare le `mtime` reçu à l'ouverture pour refuser d'écraser un
  fichier modifié entre-temps.
- **Ouverture depuis le chat et la flotte** : un bloc de code du chat appelle
  `openFromChat` (tampon sans chemin, nom proposé par langage) ; les diffs de
  `FleetView` et `SubagentPanel` appellent `openDiff` en lecture seule et
  basculent la vue sur Studio.

## Boucle d'outils (M8)
À chaque tour, le backend construit `Vec<ToolDefinition>` depuis un registre
commun : outils intégrés (lecture/écriture/listage, shell sandboxé, web, capture),
outils des serveurs MCP connectés (`mcp__<serveur>__<outil>`) et compétences
locales (`skill__<id>`). Les quatre protocoles traduisent ce schéma dans leur
format natif et normalisent les appels en `ChatEvent::ToolCall`.

`chat::start_generation` boucle selon le niveau d'effort (5, 15 ou 50
itérations d'outils réussies ; plafond technique `4 × budget + 20`
tentatives) :

1. stream du tour (tokens/thinking affichés, usage cumulé) ;
2. si le modèle demande des outils, chaque appel passe par
   `tools::approval_required`, décision partagée avec les sous-agents et
   prioritaire sur le drapeau générique de l'outil selon la classe de sécurité ;
   shell, web, écriture et outils MCP émettent `chat://approval` et attendent
   la décision (`resolve_tool_approval`, timeout 300 s, refus par défaut) ;
3. exécution, persistance dans `tool_calls`, événement `chat://tool`, puis ajout
   d'un message `assistant` (tool_calls) + `tool` (résultat) dans la conversation ;
4. lorsque tous les appels d'un tour sont des lectures sans état, sans
   approbation ni liste noire (`read_file`, recherche, RAG, `web_search`,
   statut de tâche ou de sous-agent…), ils partent en parallèle via `JoinSet`,
   puis leurs résultats sont réassemblés dans l'ordre des appels. Tout lot
   mixte, stateful ou soumis à approbation reste séquentiel ;
5. nouvel appel au provider. Le coût et les tokens sont cumulés sur tous les
   tours et persistés sur le message assistant.

Le budget d'historique est dérivé de la fenêtre du modèle réellement ciblé
(`contextLength` transmis par l'UI, bot compris) par
`PromptBudget::for_context_window` : une réserve de 24 000 tokens couvre le
prompt système, les définitions d'outils et la génération, le reste est alloué à
l'historique dans la limite de 32 000 tokens et 128 messages, avec repli sur
6 000 tokens et 40 messages lorsque la fenêtre est inconnue. Pour Ollama, la
fenêtre native est plafonnée par le `num_ctx` configuré (défaut 32 768) ; les
autres providers locaux sont plafonnés à 32 768.

## Missions multi-étapes dans le chat

Le planificateur DAG de la flotte est rendu accessible au chat principal :

- `plan_mission(mission, constraints)` appelle
  `fleet_planner::plan_mission_with_provider` avec les rôles de sous-agents
  disponibles (`subagent_templates`, repli sur `SUBAGENT_ROLE_PRESETS`) et
  renvoie le plan JSON, les rôles utilisés et l'ordre topologique ;
- le modèle exécute les tâches avec `spawn_subagent` (`template = agent_id`)
  et `wait_subagent` dans un worktree de mission, en respectant `depends_on` ;
- `verify_mission(mission, acceptance, subagent_ids, worktree_path, notes)`
  rassemble les rapports/diffs des sous-agents, le diff Git du worktree et les
  notes de tests, puis appelle un vérificateur LLM distinct. Le verdict est
  fail-closed : un constat bloquant ou un élément manquant force `passed=false`.

Le mode automatique et persistant est fourni par `mission_runtime` :

- `run_mission(mission, acceptance, verify_command?, constraints?)` lance le
  même planificateur DAG, crée un worktree d'intégration et enregistre l'état
  JSON de la mission dans la table `missions` (schéma SQLite v34). Le scheduler
  exécute en parallèle toutes les tâches prêtes dont les dépendances sont
  intégrées, dans la limite de `subagents::mission_parallel` : plafond global
  des sous-agents (1–8, défaut 4) moins `subagents.missionReserve` (défaut 1,
  au moins un créneau pour la mission) pour ne pas affamer le chat ; en mode
  automatique (`missions.maxParallel` absent/0), `mission_vram_cap` plafonne en
  plus selon la VRAM NVIDIA mise en cache (`nvidia-smi`) : 1 tâche < 6 Go,
  2 jusqu’à 12 Go, 3 jusqu’à 24 Go, aucun plafond au-delà ou sans GPU. Une
  valeur explicite `missions.maxParallel` reste prioritaire. Un `JoinSet`
  pilote les tâches en vol et recolte leurs résultats ; `mission_cancel` passe
  une mission active en `canceled`, annule ses sous-agents et notifie l'UI ;
- la persistance SQLite des états de mission est sérialisée par `persist_lock`
  hors du verrou mémoire `missions` : les mutations et lectures concurrentes ne
  sont plus bloquées pendant l'écriture disque, et un compteur de version par
  mission empêche qu'une écriture ancienne écrase un état plus récent.
- chaque tâche reçoit son propre worktree, créé depuis le HEAD courant de la
  branche d'intégration. Le sous-agent travaille dans ce worktree avec le rôle
  du plan. À la fin, le diff complet est appliqué au worktree d'intégration
  (`git apply --3way`) puis commité avec un marqueur mission/tâche stable sous
  un verrou par mission qui sérialise aussi la création des worktrees et la
  persistance des états ; les tâches dépendantes ne démarrent qu'une fois leurs
  dépendances intégrées et voient donc leurs changements. Le worktree de tâche
  reste disponible pour inspection. En cas d'échec, les tâches déjà en vol se
  terminent avant l'unique replan ;
- l'état est persisté à chaque transition. Au démarrage,
  `MissionManager::restore` recharge `missions` puis `resume_pending` relance
  les missions actives. Un sous-agent `queued`/`running` est restauré comme
  `interrupted` par `SubagentManager` et repris dans son worktree avec
  `resume_task_text` (deux reprises au maximum). L'intégration est idempotente
  grâce aux marqueurs de commit : un crash entre l'application du diff et la
  sauvegarde de l'état ne duplique pas le commit ;
- la cible provider/modèle active au lancement est enregistrée avec la mission.
  Les sous-agents et le vérificateur la réutilisent après redémarrage, sauf
  lorsqu'un rôle impose sa propre cible provider/modèle ;
- après la dernière tâche, le HEAD et le diff consolidé de la branche
  d'intégration sont enregistrés. Une mission qui modifie des fichiers doit
  fournir `verify_command` ou `fleet.testCommand` avant de démarrer. La
  commande est exécutée dans le worktree d'intégration et son code de sortie
  est conservé. Un échec déclenche un replan unique (refusé si l'échec vient
  d'une approbation refusée) ; s'il reste en échec, la mission passe `failed`
  sans verdict LLM. En cas de succès, les rapports, le diff intégré, la sortie
  et le code alimentent le vérificateur LLM fail-closed ;
- `mission_status`, `wait_mission` et `list_missions` exposent la progression,
  le rapport final et les missions reprises. La fin d'une mission émet
  `mission://update` et utilise la notification opt-in existante. La branche
  d'intégration n'est jamais fusionnée automatiquement dans la branche de
  l'utilisateur : le rapport indique le worktree et la branche à inspecter ;
- la persistance `missions` est incluse dans les sauvegardes et les fusions de
  restauration. La reprise après redémarrage relance en parallèle les tâches
  `running` restaurées (sous-agents `interrupted` repris dans leur worktree),
  puis les tâches prêtes suivantes à mesure que des créneaux se libèrent.
- les appels du planificateur, du vérificateur et du replan sont enregistrés
  dans `orchestration_calls` (schéma v34) et les coûts par mission sont
  exposés dans `mission_cost`, la vue Missions et le tableau de bord ;
- la vue Missions (`commands_missions`) lit `missions_list` et
  `mission_detail` : objectif, progression, tâches, timestamps, worktree,
  coût/jetons, vérification déterministe, relecture LLM, replans et rapport.
  Elle se rafraîchit sur `mission://update`.

Tous les outils de mission (`run_mission`, `mission_status`, `wait_mission`,
`list_missions`, `plan_mission`, `verify_mission`) sont retirés des sous-agents
(pas de récursion) ; l'effort faible les masque aussi.

Le registre d'outils applique un socle toujours exposé (fichiers, index de
code, shell, web, RAG, mémoire, sous-agents, missions, worktrees) et charge le
reste à la demande via `search_tools` : recherche hybride **BM25** (nom
pondéré ×3, description, synonymes bilingues, IDF et normalisation de
longueur) + **embeddings sémantiques** du moteur configuré
(`EmbeddingConfig::load` : `nomic-embed-text` via Ollama par défaut, cache
SQLite `embedding_cache` partagé avec les documents, seuil cosinus 0,08),
fusionnés par RRF avec priorité absolue au nom exact. Le chemin asynchrone
(`search_tools_semantic`) utilise le provider configuré et retombe sur
l'embedding local déterministe (`glm_memory::local_embedding`) si le provider
est absent ou échoue ; schémas retournés, outils ajoutés aux tours suivants.
Le filtrage par rôle et par effort reste appliqué avant la recherche ;
`agent.toolRouting`, `agent.toolRoutingSemantic`,
`GLM_DISABLE_TOOL_ROUTER` et `GLM_DISABLE_SEMANTIC_TOOL_ROUTER` permettent de
revenir au catalogue complet ou au routage local.

### Index de code Tree-sitter

`code_index` (`apps/desktop/src-tauri/src/code_index.rs`) parcourt un dépôt
(Rust, Python, JavaScript/TypeScript/TSX, Go, Java, Ruby, C, C++, Bash ;
fichiers ≤ 512 Ko, 2 000 fichiers max, dossiers générés ignorés) et analyse chaque source avec Tree-sitter :
symboles (fonctions, méthodes, classes, structures, traits, interfaces, types,
constantes, modules, macros), imports et appels. Les tables `code_files`,
`code_symbols`, `code_imports` et `code_calls` (migration SQLite v37) sont
remplacées par fichier de façon incrémentale via `mtime`/taille ; les fichiers
supprimés sont retirés. `code_search` interroge symboles, imports, appelants
et appelés sans relire les fichiers entiers et déclenche une indexation
automatique si le dépôt Git courant n'a encore aucun fichier indexé ; le corpus
texte reste couvert par le RAG classique.

### Leçons de missions par dépôt

Quand la vérification déterministe (`verify_command` / `fleet.testCommand`)
échoue, `MissionState.failure_lesson` mémorise la commande, un extrait d'erreur,
la signature et les tâches déjà présentes. Si le replan unique conduit à une
mission `done`, `finish_mission` extrait une règle courte (échec + résumé des
tâches de correction) et l'enregistre dans `mission_lessons` (migration v37)
pour le dépôt. `plan_with_provider` et `replan_for_mission` réinjectent les
5 dernières leçons du dépôt dans le prompt du planificateur (bloc signalé
comme donnée non fiable).

## Virtualisation (M8)

La liste utilise `@tanstack/react-virtual` avec des hauteurs dynamiques
(`measureElement`). Seules les lignes du viewport et l'overscan sont montées
(≈ 13–16 lignes pour 500 messages). Le conteneur de défilement reste
`.chat-scroll` ; l'auto-scroll suit la fin tant que l'utilisateur n'est pas
remonté, et l'ouverture d'une session longue recolle au dernier message après
mesure des hauteurs réelles.

## Merge de flotte (M8)

`propose_fleet_merge` crée une branche `glm/integration-<horodatage>` dans un
worktree dédié, applique les diffs `--3way` des exécutions terminées, signale
les conflits et lance la commande de test configurée
(`fleet.testCommand`, ex. `pnpm test`). `apply_fleet_merge` refuse tant que des
conflits subsistent ou que les tests échouent, puis commite sur la branche
d'intégration. La branche courante de l'utilisateur n'est jamais modifiée ;
l'approbation passe par une confirmation explicite dans l'UI.

## Outils web natifs (2.2+)

```
DeepSeek Search / Fetch (clé Secret Service `deepseek`)
        │  prioritaire
        ▼
glm-tools::web ── repli ──▶ SearXNG → Tavily → Brave (recherche)
        │                    extraction HTML → Markdown directe (lecture)
        ├─▶ apps/desktop tools.rs (`web_search` SAFE, `web_fetch` outbound + alias `fetch_url`)
        ├─▶ commands_web.rs (WebDialog)
        └─▶ glm-mcp serve_stdio (`glm-desktop --mcp`) ← OPENCODE_CONFIG_CONTENT (glm-agents)
```

- `web_search` : titre, URL, date, extrait, résumé, score, site, autorité ;
  requête tronquée à 128 caractères pour l'API DeepSeek.
- `web_fetch` : validation anti-SSRF avant toute requête (schémas http(s),
  identifiants refusés, localhost/`.local`/`.internal`, IP privées/loopback/
  link-local/réservées, DNS résolu et épinglé, redirections bornées et
  revalidées, HTTPS→HTTP refusé), contenu limité à 3 Mio puis tronqué à
  `integrations.webFetchMaxChars` (défaut 20 000, bornes 500–200 000).
- `glm-server` n'exécute toujours aucun outil : `web_search` et `web_fetch`
  sont uniquement éligibles à `server.toolAllowlist`.
- Le pont OpenCode injecte `OPENCODE_CONFIG_CONTENT` avec le serveur MCP local
  `glm-desktop` (`glm-desktop --mcp`) ; `integrations.opencodeWebBridge=false`
  le désactive.

## MCP HTTP (M8)

Le client `McpHttpClient` parle JSON-RPC 2.0 en POST, gère l'en-tête
`Mcp-Session-Id` et accepte les réponses JSON ou SSE. Le délai d'attente est
réglable (`integrations.mcpTimeoutSec`, 1–600 s) et appliqué au client HTTP.

## Exports (M8)

Les PDF et PNG passent par Chrome/Chromium headless local
(`--print-to-pdf`, `--screenshot`) sur un HTML généré côté Rust, supprimé après
usage. Aucun service distant n'intervient.

## Démarrage

1. `main.rs` → `glm_desktop_lib::run()`.
2. Tauri force `GDK_BACKEND=wayland` si `WAYLAND_DISPLAY` est présent et que
   l'utilisateur n'a rien imposé (Hyprland/Omarchy et KDE Plasma/BigLinux).
3. La fenêtre charge l'UI Vite (dev) ou `dist/` (production).
4. L'UI applique le thème persistant, appelle `app_info`, affiche le shell.

## Sécurité

- Sandbox `bwrap` pour tout outil exécutant du code ; réseau coupé sauf outil web.
- Chemins hors du répertoire personnel interdits par défaut.
- Permissions par bot (allowlist d'outils) ; shell/web/fichiers derrière approbation.
- Protocole `asset:` activé uniquement pour le dossier de la galerie
  (`$APPDATA` ou `$HOME/.local/share/glm-desktop/images/**`) : la webview ne
  peut pas lire d'autres fichiers locaux par ce canal.
- Génération d'images cloud désactivée par défaut (`images.cloudEnabled`), et
  approbation demandée pour chaque appel d'outil cloud.
- Agents CLI confinés au dépôt choisi ; confirmation avant le premier appel d'un
  serveur MCP.

## Automatisations, profils et prompts (M13)

La migration SQLite v17 ajoute cinq tables idempotentes :
`subagent_profiles` (nom unique `COLLATE NOCASE`, provider/modèle optionnels,
prompt système, outils JSON, budget, température, actif, ordre), `prompts`
(titre, contenu, tags JSON, catégorie, favori), `automations` (prompt, profil,
déclencheur typé en JSON, curseur, prochaine exécution), `automation_runs`
(historique : statut, durée, résumé, erreur) et `automation_queue` (file
persistée, unicité `(automation_id, scheduled_for)`). Aucun secret n'y est
stocké.

### Délégation aux bots compagnons (Dots)

Le prompt système de chaque conversation liste les bots compagnons actifs
(identifiant, nom, résumé de persona) et invite le modèle à déléguer les
volets spécialisés via l'outil `delegate_to_bot(bot, task)`. L'outil résout le
bot par identifiant ou nom, refuse l'auto-délégation et lance le bot comme
sous-agent via `subagents::spawn_bot` : persona, modèle/provider éventuel,
paramètres d'échantillonnage, allowlist d'outils/compétences, mémoires du bot
et budget propre sont appliqués. Le bot suit ensuite le cycle standard des
sous-agents (`wait_subagent`, `subagent_status`, `cancel_subagent`, rail et
rapport), avec un avatar Dot dans l'interface ; son identité est portée par le
`template_id` synthétique `bot:<id>` (aucun schéma SQLite supplémentaire). Les
missions terminées alimentent aussi les statistiques du bot. Un sous-agent ne
peut jamais relancer `delegate_to_bot` ni `spawn_subagent`.

### Profils de sous-agents

```
profil (prompt, provider/modèle, outils, budget)
  → subagents::spawn(profile_id)
  → definitions() filtrées par la liste d'outils du profil
  → provider.chat(model, prompt système du profil + consigne worktree, …)
  → mêmes approbations / diff filtré / worktree isolé que M7
```

Les profils sont distincts des agents CLI de la Flotte : ils ne lancent aucun
binaire. La température du profil est persistée et validée, mais le chemin des
profils appelle encore `Provider::chat` sans options : elle n'est pas transmise
à ce jour (le serveur OpenAI local, lui, transmet bien les options via
`chat_with_options`).

### Démon de planification

`AutomationManager::spawn_daemon` démarre une tâche tokio au `setup()` Tauri :

```
toutes les 15 s
  plan_triggers
    cron/intervalle → si next_run_at ≤ maintenant : enqueue + next depuis maintenant
    connecteur      → événements > curseur {at}, matching connexion + type
    fichier         → photo chemin→mtime:taille, diff, debounce 2 s, exclusions
  drain_queue (max 2 exécutions simultanées)
    → automation_runs (running) → boucle LLM + outils, approbations du chat
    → résumé tronqué (8 000 car.), statut done/failed/stopped, événements Tauri
```

Au démarrage, les exécutions `running`/`queued` sont marquées interrompues et
la file existante est rejouée. Une erreur de planification est journalisée
(`AUTOMATIONS_PLAN_ERROR`) sans arrêter la boucle. La veille fichier est une
scrutation (pas d'inotify), plafonnée à 4 000 entrées par photo.

### Import de compétences

`preview_skill_url` télécharge en streaming (timeout 10 s, 512 Kio,
redirections limitées à 3), refuse les schémas non http(s), les identifiants
dans l'URL, le binaire et le non-UTF-8, puis valide un `SKILL.md` ou un
manifeste JSON mono-fichier. `import_skill_draft` réécrit un `SKILL.md` dans
`skills/<id>/` avec identifiant unique ; rien n'est écrit avant la
confirmation explicite de l'utilisateur.

## Serveur local et import (M14)

Le même serveur `glm-server` est exposé sans interface par `glm serve`
(voir `docs/HEADLESS.md`) : unité systemd utilisateur
`packaging/glm-desktop-server.service`, plusieurs jetons via `--token` répété
ou `GLM_SERVER_TOKENS` (rotation sans coupure), TLS optionnel PEM
(`--tls-cert`/`--tls-key`), écoute loopback et accès distant par tunnel SSH.
Côté axum, les écoutes HTTP et HTTPS partagent un type d'adresse local
`PeerAddr` (contrainte d'orphelinage de `Connected`) et le listener TLS
enveloppe `TcpListener` + `tokio-rustls` avec ALPN HTTP/1.1.

Le crate `glm-server` expose un serveur HTTP/HTTPS local (axum, `127.0.0.1`
uniquement) partagé par l'application (`Réglages → Serveur local`, HTTP et
jeton unique) et la CLI (`glm serve`, multi-jetons et TLS PEM optionnels). Il ne dépend pas de Tauri : le backend est un trait réalisé deux
fois, une fois avec la base + le trousseau de l'application, une fois par la
CLI.

```
Backend (trait)                     glm-server
  ├─ DesktopBackend (app)             ├─ GET  /health          (public)
  │    DB + secrets + providers        ├─ GET  /v1/models      (Bearer/local)
  └─ CliBackend (glm serve)            ├─ POST /v1/chat/completions
       DB + secret-tool                │     JSON | SSE data: + [DONE]
                                       ├─ POST /v1/completions (pont)
                                       └─ POST /v1/embeddings  (RAG M9 local)
```

- **Écoute** : `TcpListener::bind("127.0.0.1", port)`, port par défaut 8765
  (`server.port`), refus explicite `ServerError::PortInUse` si occupé, arrêt
  propre via `CancellationToken` + `with_graceful_shutdown`.
- **Authentification** : jeton Bearer optionnel, généré par
  `glm_server::generate_token()` et stocké dans le trousseau (`server-token`),
  jamais en SQLite ni dans les logs. La comparaison est à temps constant sur
  les octets. Sans jeton, `authorize` refuse toute adresse non locale (défense
  en plus de l'écoute sur la boucle locale).
- **Modèles** : `/v1/models` interroge les providers activés (délai 8 s),
  expose `provider/model`, `owned_by`, `context_length`, `local` et
  `capabilities {vision, tools, embeddings}` reflétant les `ModelInfo` réels
  (Ollama `capabilities`/`details`, OpenRouter `architecture`/
  `supported_parameters`). L'entrée `glm-local/embedding` est toujours ajoutée
  (`embedding_dimensions: 256`). Un client peut envoyer l'identifiant complet
  ou le nom nu ; le backend nu cherche le modèle chez les providers, local
  d'abord.
- **Chat** : messages `system`/`user`/`assistant`, `tool` (avec
  `tool_call_id`) et assistant `tool_calls`. Le rôle historique `function`
  reste converti en contexte utilisateur. Les images data-URL sont transmises
  au provider. Les options d'échantillonnage sont validées côté serveur (bornes)
  puis côté backend (capacités du protocole) et transmises au corps HTTP du
  provider ; un paramètre non supporté renvoie 400. Le serveur **n'exécute
  aucun outil** : voir la section Function calling ci-dessous.
- **Embeddings** : `POST /v1/embeddings` valide `input` et `dimensions`, puis
  appelle `Backend::embeddings` ; les backends app/CLI délèguent à
  `glm_memory::local_embedding` (`local-hash-256`, 256D, L2). Le serveur
  tronque à `dimensions` et renormalise, estime `prompt_tokens` (4 car./token)
  et renvoie `object: "list"`, `data[].index`, `usage`.
- **Erreurs** : `{"error":{"message","type","param","code"}}` avec 400
  (`invalid_parameter_value`, `unsupported_parameter`, JSON invalide), 401
  (jeton), 403 (non local sans jeton), 404 (`model_not_found`), 429
  (`rate_limit_error`/`rate_limit_exceeded`) et 502 (`upstream_error`).
- **App** : `ServerManager` garde le `RunningServer` sous verrou ; l'état
  (`running`, `port`, `url`, `authRequired`, `tokenHint`) est calculé à la
  demande. Le serveur est arrêté à la fermeture de la fenêtre.
- **Import** : la migration SQLite v18 ajoute `imported_conversations`
  (`source`, `source_id`, `session_id`, titre, compteur, empreinte FNV-1a,
  date) avec index unique `(source, source_id)`. `glm_memory::import` détecte
  ChatGPT (`mapping`/`current_node`, branche courante, ignore système/tool),
  Claude (`chat_messages`, `sender`, dates ISO) et GLM Desktop
  (`conversations[].session/messages`). Les messages sont normalisés en
  `user`/`assistant`, remis dans l'ordre et insérés dans une transaction. Un
  doublon est reconnu par `(source, source_id)` **ou** par empreinte de
  contenu, donc un réimport du même fichier n'ajoute rien. L'UI Réglages
  affiche un aperçu (titre, messages, date, badge doublon) et demande une
  confirmation avant l'écriture.
- **CLI** : `glm serve`, `glm models`, `glm chat`, `glm conversations
  import|list`, `glm automations list|run`, `glm prompts list|export`, avec
  `--json` et `--db <chemin>` pour les bases temporaires. `glm automations run`
  exécute le prompt avec le modèle du profil (sans outils) et journalise le
  résultat dans `automation_runs`.

## Function calling relayé (2.2)

```
Client OpenAI ── tools[] ──▶ glm-server
                               ├─ validation stricte (32 outils / 64 Kio,
                               │   type function, JSON Schema objet, noms uniques)
                               ├─ liste noire prioritaire (shell, écritures,
                               │   worktrees, captures, sous-agents,
                               │   connection_*, mcp__*) → 400 tool_blocked
                               ├─ allowlist server.toolAllowlist → sinon
                               │   400 tool_not_allowed / tools_not_enabled
                               └─ Backend::chat(model, messages, tools, …)
                                    └─ Provider::chat_with_options → HTTP provider

Provider ── ChatEvent::ToolCall(id, name, arguments) ──▶ glm-server
                               ├─ JSON : choices[0].message.tool_calls
                               │        finish_reason = "tool_calls"
                               └─ SSE  : delta.tool_calls (index, id, type,
                                         name, arguments) puis finish_reason
                                         "tool_calls" et [DONE]
```

- **Aucune exécution serveur** : `glm-server` ne connaît ni `Sandbox` ni le
  registre d'outils de l'application. Il ne fait que valider et relayer.
- **Allowlist** : `glm_server::tool_policy` centralise la clé
  `server.toolAllowlist`, le parsing défensif (JSON corrompu = liste vide), la
  sérialisation et la liste noire. `parse_tool_allowlist` retire les outils
  bloqués même si SQLite a été modifiée à la main ; `router` refiltre à la
  construction de l'état ; `parse_tools` revalide à chaque requête. L'app
  intersecte en plus la liste persistée avec le registre courant au démarrage
  (`effective_allowlist`), donc un outil MCP déconnecté n'est pas relayé.
  Trois couches indépendantes, la liste noire gagne toujours.
- **`tool_choice`** : `auto` et `none` sont supportés (`none` retire les
  définitions du corps provider) ; `required` et l'objet fonction renvoient
  400 `unsupported_parameter`, jamais un silence.
- **Tour suivant** : `WireMessage` accepte `tool_call_id`, `name`,
  `tool_calls` ; les messages sont convertis en `Message::tool_result` /
  `Message::assistant_tool_calls`, donc le provider reçoit le round-trip
  standard. Un `role: "tool"` sans `tool_call_id` est refusé en 400.
- **UI** : `server_tools_catalog` ne liste que les outils éligibles du registre
  (`tools::definitions`), `server_tool_allowlist_get/set` lit et écrit la table
  `settings`. La liste est lue au démarrage du serveur : l'UI affiche qu'un
  redémarrage est nécessaire.
- **Tests** : sockets réels + backend mock dans `glm-server/src/tests.rs`
  (JSON et SSE golden, round-trip `role=tool`, 400 allowlist/blacklist/malformés,
  `tool_choice`) et tests de la politique dans `tool_policy.rs`.

## Décodage spéculatif et cache KV Ollama

`SamplingOptions` transporte `keep_alive` et `draft_num_predict` (capacités
Ollama uniquement ; les autres protocoles les refusent explicitement).
`commands_providers::provider_config` lit les réglages : `ollama.keepAlive`
(défaut `30m`, surcharge par provider `ollama.keepAlive.<id>`),
`ollama.speculativeEnabled` (défaut vrai), `ollama.speculativeDraftModel`
(défaut `lfm3:1.7b`) et `ollama.speculativeDraftTokens` (défaut 4, max 16). Le
modèle brouillon peut être un nom de modèle Ollama (son blob `FROM` est extrait
de `/api/show`) ou un chemin GGUF local.

Au démarrage de l'application, `speculative::prepare_aliases` (tâche de fond)
interroge `/api/tags`, ignore les modèles d'embedding, le brouillon et les
alias `glm-spec-*`, puis crée pour chaque modèle de chat un dérivé déterministe
`glm-spec-<base>-<draft>-d<tokens>` en reprenant son Modelfile, en remplaçant
`DRAFT`/`PARAMETER draft_num_predict` et en appelant `ollama create`
(vérification préalable via `/api/show`). La table `{ base → alias }` est
stockée dans `ollama.speculativeAliases` ; `provider_config` la transmet à
`OllamaProvider`, qui substitue le modèle sans requête supplémentaire au moment
du chat. En cas d'échec de préparation, le modèle de base est utilisé
(trace `SPECULATIVE_DECODING alias ignoré`). Le `keep_alive` maintient le
modèle et le cache KV/prompt chaud entre les tours d'une même mission ; pour le
runner MLX, le cache conversation disque d'Ollama reste contrôlé par
`OLLAMA_KV_CACHE_POLICY` / `OLLAMA_KV_CACHE_DISK_*`.

## Options d'échantillonnage (2.1)

```
glm-server (validation des bornes)
  → Backend::chat(model, messages, tools, SamplingOptions, cancel)
      ├─ DesktopBackend / CliBackend : résolution provider
      │    → SamplingCapabilities::for_protocol(protocol)
      │    → first_unsupported() → ChatError::UnsupportedParameter (400)
      └─ Provider::chat_with_options(model, messages, tools, options, cancel)
           ├─ OpenAI-compatible : temperature, top_p, max_tokens, stop, seed,
           │                      presence_penalty, frequency_penalty
           ├─ Ollama            : options.temperature/top_p/num_predict/stop/
           │                      seed/presence_penalty/frequency_penalty
           ├─ Anthropic         : max_tokens, temperature, top_p,
           │                      stop_sequences
           └─ Gemini            : generationConfig (temperature, topP,
                                  maxOutputTokens, stopSequences, seed,
                                  presencePenalty, frequencyPenalty)
```

`Provider::chat` reste l'entrée historique et délègue à
`chat_with_options(..., SamplingOptions::default())` : le chat desktop, les
outils, les automatisations et les profils ne changent pas de comportement.
Les tests vérifient le **corps HTTP construit** (pas seulement l'acceptation
de la requête) pour chaque protocole.

## Suite E2E de layout (2.1)

`apps/desktop/e2e/layout.spec.ts` tourne dans Chrome système via Playwright
(`playwright.config.ts`, `webServer` Vite sur 4173). Elle ne dépend pas de
jsdom : le moteur calcule réellement les boîtes flex.

```
pnpm e2e
  → vite --host 127.0.0.1 --port 4173
  → 4 tests (1024×680, 1024×768, 1366×768, 1920×1080)
       seed ?e2e=1 (window.__glmE2E, jamais exposé hors de ce mode)
       .sidebar-sessions visible et hauteur ≥ 96 px
       13 entrées .sidebar-nav-item : scrollIntoView, clic, aria-current,
         boîte dans la fenêtre, aucune vue rognée
       panneau ouvert : 4 onglets + libellés de largeur > 0
       documentElement.scrollWidth ≤ clientWidth
       pill modèle : nom complet (texte + title)
       échec → screenshot + trace dans apps/desktop/e2e-artifacts/
```

La preuve anti-régression a été exécutée sur l'ancien commit `24037df` dans un
worktree temporaire : les 4 tests échouent (sessions à 16 px, `.sidebar-nav`
absent), puis passent sur le code 2.1.0. `pnpm e2e` est la dernière commande de
`pnpm check`.


## Données, sauvegarde et restauration (2.9)

```
Réglages → Données
  ├─ Exporter (phrase secrète age ≥ 8 caractères, ou destinataire public age1… configuré) :
  │    Db::backup_to (API backup SQLite) → glm.db
  │    manifest.json (format/version 2, schema, counts, sha256, includesSecrets, encrypted)
  │    [+ secrets.json si option explicite confirmée] → ZIP interne
  │    → chiffrement age (scrypt ou X25519 destinataire, flux) → .glmbackup (en-tête age-encryption.org/v1)
  ├─ Inspecter (dry-run) : détecte age vs ancien ZIP, déchiffre en mémoire/temp,
  │    vérifie manifeste/SHA256, ouvre la copie
  │    (PRAGMA integrity_check, user_version, compteurs, conflits d'ID)
  └─ Restaurer : sauvegarde préalable backups/glm-pre-restore-*.db (rotation 3)
       ├─ overwrite : Backup SQLite source → connexion vivante + migration
       │              éventuelle si schéma plus ancien
       ├─ merge     : INSERT OR IGNORE table par table (intersection colonnes)
       └─ duplicate : mêmes tables non-utilisateur + nouveaux UUID pour
                      sessions/messages, bots, rôles, agents, prompts, automatisations
       puis secrets reconnus (si confirmé), contrôle des compteurs, Doctor Données
```

`crates/glm-memory/src/backup.rs` porte la logique SQLite testable (snapshot
`rusqlite::backup::Backup`, inspection, restauration, rotation des 3
sauvegardes pré-migration déclenchée dans `Db::open` avant toute migration).
`apps/desktop/src-tauri/src/backups.rs` gère l’archive ZIP interne, le
chiffrement/déchiffrement **age** (phrase secrète scrypt ou destinataire
X25519 `age1…`, `age = 0.13` avec feature `legacy` pour X25519, flux
`Encryptor`/`Decryptor`, refus des phrases trop courtes, erreurs distinctes
phrase manquante/incorrecte), le manifeste (v2), les comptes de secrets connus
(jamais `signing/*`), les commandes
`export_backup`/`backup_inspect`/`backup_restore`/`backup_age_identity_*`/`data_doctor`
et les tailles maximales. Le déchiffrement choisit scrypt ou X25519 selon
l’en-tête age : pour un destinataire, il utilise la clé privée fournie
(`AGE-SECRET-KEY-1…` dans le champ phrase secrète) et/ou l’identité stockée
dans le Secret Service (`backup/age-identity`) ; une sauvegarde automatique
`glm-auto-backup-*` chiffrée par phrase secrète utilise en repli la phrase de
secours du trousseau. Les anciens bundles ZIP v1 non chiffrés restent
inspectables et restaurables ; le Doctor vérifie l’intégrité d’un bundle chiffré
par l’empreinte SHA256 du fichier enregistrée à l’export
(`backup.lastExportSha256`). Les secrets ne sont inclus que sur demande
explicite, chiffrés avec le reste de l’archive, et restent hors SQLite ; aucune
clé de signature n’est exportée. L’identité age est stockée dans le Secret
Service et sa clé privée n’est révélée que sur demande explicite de
l’utilisateur (pour un usage externe `age -d -i`).

## Palette globale Ctrl+K (2.9)

`commands_palette.rs::build_palette` interroge les tables existantes sans
créer d’index : `sessions`, `messages_fts` + embeddings locaux
(`search_messages_hybrid`), `document_chunks_fts` (documents), `bots`,
`skills/`, `connections`, `automations`, `prompts` et une table statique de
sections de réglages (fr/en), soit **9 groupes**. Chaque groupe est limité
(8 éléments, 16 connecteurs), récent d’abord à vide ; les messages renvoient
`sessionId` et `messageId`. Côté UI, `Palette.tsx` est un dialogue modal accessible
(`combobox`/`listbox`, `aria-activedescendant`), navigable aux flèches,
Entrée, Home/End, Échap et Tab, avec marge de 35 ms et budget mesuré
(< 100 ms dans les tests Rust). En aperçu navigateur/E2E, `lib/palette.ts`
filtre le jeu local `window.__glmE2E.paletteGroups` (aucun service externe).

## Accessibilité (2.9)

`e2e/accessibility.spec.ts` exécute axe-core (WCAG 2 A/AA, 2.1 A/AA) sur
l’accueil, un chat avec messages, les connexions et les réglages, imprime le
résumé des violations (dernier passage : 0 violation) et vérifie le clavier
des modales (Doctor, confirmation, palette) : focus initial, piège de focus
Tab/Shift+Tab (`lib/focusTrap.ts`), fermeture par Échap et retour du focus au
déclencheur. Les violations critiques/sérieuses doivent être nulles ; les
contrastes du thème sombre/clair ont été ajustés (`--text-3`) et les noms
accessibles des boutons illustrés complétés (texte visible inclus, `sr-only`
pour le sélecteur de langue).

## Commandes Rust réservées CLI / serveur (T3.3)

Les commandes Tauri suivantes restent exposées au backend mais ne sont pas
appelées directement par l'interface React ; elles sont réservées aux
intégrations CLI/serveur, aux flux internes ou à la compatibilité :

| Commande | Raison |
|---|---|
| `attachment_text` | extraction texte brute d'une pièce jointe, utilisée par les pipelines d'ingestion/CLI ; l'UI passe par `list_attachments`/`ingest_attachment`. |
| `automation_get` | lecture d'une automatisation isolée réservée au CLI `glm automations` ; l'UI utilise `automations_list`. |
| `background_running` | interrogation rapide d'état pour scripts/MCP ; l'UI consomme `background_list` et les événements `background://update`. |
| `bot_stats` | statistique d'un bot isolé (compatibilité) ; l'UI agrège via `bot_stats_list`. |
| `connection_get` | détail d'un connecteur pour CLI/serveur ; l'UI utilise `connections_list`. |
| `polkit_agent_available` | sonde interne de disponibilité polkit utilisée par l'updater/CLI, pas par une vue. |
| `search_messages` | recherche FTS5 héritée conservée pour compatibilité ; l'UI et la palette utilisent `search_messages_hybrid`. |
| `user_memory_set_enabled` | bascule d'activation utilisée par les scripts/CLI ; l'UI passe par `user_memory_upsert`/`user_memory_delete`. |
| `voice_push_transcript` | injection de transcript réservée au flux voix interne (mode conversation). |
| `voice_speak_text` | synthèse vocale directe réservée au CLI/serveur ; l'UI passe par `speak`/le flux Piper. |

`search_messages_hybrid` (sidebar + palette), `delete_mcp_server` (McpView),
`restore_builtin_skill` (SkillsView) et `get_agent_run` (bouton Actualiser de
la flotte) sont désormais câblés côté UI.


## Durcissement 2.24.0

- **Catalogue local** : la clé Minisign du catalogue est alignée sur la nouvelle
  clé `261A6BEF927A2A7B` et les 7 entrées de `catalog/index.json` sont
  re-signées (l'ancienne clé privée n'était plus disponible).
- **Missions** : annulation (`mission_cancel`) et créneaux réservés hors
  missions (`subagents.missionReserve`, défaut 1).
- **Réglages** : interrupteur de routage sémantique et section « Performance
  locale (Ollama) » (`keep_alive`, décodage spéculatif, modèle brouillon,
  jetons) dans Réglages → Général.
- **Tests** : pool Vitest `vmThreads` et timeouts 30 s ; tests live ignorés
  `nomic-embed-text` et alias spéculatif ; test unitaire du masquage Galerie.


## Sauvegardes automatiques et durcissement complémentaire (2.24.0)

- **Chiffrement par destinataire age** : `backup.recipient` (clé publique
  `age1…`, optionnelle) active le chiffrement X25519 pour l’export manuel et
  les sauvegardes automatiques. Commandes `backup_age_identity_get`,
  `backup_age_identity_generate`, `backup_age_identity_export` et
  `backup_age_identity_import` ; l’identité (`AGE-SECRET-KEY-1…`) vit dans le
  Secret Service (`backup/age-identity`). Réglages → Données expose génération,
  import, clé publique, révélation explicite de la clé privée et test de
  destinataire.
- **Sauvegardes automatiques chiffrées** : `backup.autoEnabled` (défaut faux),
  `backup.autoIntervalHours` (défaut 24, borné 1–168), `backup.autoKeep`
  (défaut 7, borné 1–60) et `backup.autoDirectory` (défaut
  `<data>/backups/auto`). Une tâche de fond horaire appelle
  `backups::maybe_run_auto_backup` (spawn_blocking) ; les fichiers
  `glm-auto-backup-<ms>.glmbackup` sont chiffrés vers `backup.recipient` s’il
  est défini, sinon avec une phrase de secours aléatoire stockée dans le Secret
  Service (`backup/auto-passphrase`) et utilisée automatiquement à
  l'inspection/restauration de ces seuls fichiers. Réglages → Données expose
  activation, intervalle, rotation et dossier.
- **Index de code étendu** : Java, Ruby, C, C++, Bash via Tree-sitter ;
  résolution des appels (callee → définition unique fichier:ligne) dans
  `code_search`.
- **Missions** : `missions.maxParallel` (0 = automatique) permet de réduire le
  parallélisme sur petite VRAM ; `mission_lessons_list` expose les leçons du
  dépôt dans la vue Missions, et `mission_lesson_update`/`mission_lesson_delete`
  permettent de les éditer ou supprimer (confirmation UI). Quand
  `missions.lessonLlm` est actif (défaut), `missions::extract_lesson_tracked`
  reformule la règle déterministe via le modèle de la mission (budget vérifié,
  appel tracé `lesson`, timeout 45 s, JSON `{"lesson":"…"}` validé de 12 à 500
  caractères, une tentative de réparation) ; toute erreur, réponse invalide ou
  budget épuisé conserve la règle déterministe.
- **Réglages** : `backup.*`, `missions.*` ajoutés aux préfixes autorisés.
- **Build** : `manualChunks` testé puis retiré (il regroupait tous les langages
  Shiki et diagrammes en chunks géants) ; les imports dynamiques existants
  restent préférables.


## Durcissement 2.25.0

- **Missions** : `run_mission` accepte `budget_usd` (plafond par mission,
  contrôle à chaque itération du scheduler, annulation propre des sous-agents
  au dépassement). Les worktrees/branches de tâches sont supprimés dès que le
  diff est intégré (`missions.cleanupTaskWorktrees`, activé par défaut).
- **Code & RAG** : `code_search` relation `impact` calcule les appelants
  transitifs via `code_callers_exact` (profondeur 1–5) ; la recherche
  documentaire hybride applique un reranker local déterministe (couverture des
  termes + phrase exacte + titre).
- **Plugins** : gestionnaire UI (`SettingsPlugins`, commandes `plugins_list`,
  `plugin_install`, `plugin_remove`) et signature Minisign obligatoire des
  bundles UI (`ui.signature`, vérifiée par `read_ui_bundle` avec la clé projet ;
  script `scripts/sign-plugin-ui.sh`).
- **Sécurité** : migration SQLite **v38** ajoutant `prev_hash`/`hash` à
  `audit_events` avec chaînage SHA-256 et re-calcul de l'existant ;
  `verify_audit_chain`/`audit_verify` détectent toute altération ; les secrets
  courants (clés API, jetons GitHub, identités age, Bearer) sont rédigés dans
  les rapports de mission, les événements d'audit et les appels d'outils.
- **Synchronisation** : `backup.syncDirectory` copie atomiquement le dernier
  bundle automatique chiffré vers `glm-sync-latest.glmbackup` (dossier
  Nextcloud/WebDAV/partagé), réglable dans Réglages → Données.


## 2.26.0 — Timeline, politique projet et observabilité

- **Missions** : `MissionState.events` horodaté (création, tâches, intégration,
  vérification, replan, annulation, fin), affiché dans la vue Missions ;
  `mission_export_html` génère un rapport HTML autonome échappé.
- **Sécurité** : `.glm/tool-policy.json` (`deny_tools`, `deny_shell_patterns`,
  `allowed_paths`) vérifié dans `execute_detailed` avant chaque outil ; le
  fichier de politique ne peut pas être modifié par un outil.
- **Code** : `code_search relation=context` agrège définitions, appelants,
  appelés et imports d'un symbole.
- **Plugins** : `scaffold_plugin` (`glm plugins new`), `update_plugin`
  (`glm plugins update`, sauvegarde roulante), commande `plugin_update` et
  bouton UI ; gestionnaire SettingsPlugins complété.
- **Audit & métriques** : `audit_export` (JSON avec chaîne vérifiée),
  `observability_metrics` (compteurs, index de code, audit, schéma) et affichage
  dans Réglages → Audit.


## 2.27.0 — Profil portable et recherche sémantique de code

- **Profil** : `profile.rs` exporte/importe un JSON `.glmprofile` v2 (réglages
  filtrés par préfixes et sans token/secret/clé API, bots non prédéfinis,
  prompts, rôles de sous-agents non prédéfinis, compétences personnalisées,
  modèles de missions et automatisations sans curseur ni secret) via
  `profile_export`, `profile_preview` et `profile_import` (modes `merge` et
  `replace` ; les secrets locaux et fournisseurs ne sont jamais modifiés).
- **Code** : `format_semantic_symbols` + `Db::code_symbols_for_root` alimentent
  `code_search(relation="semantic")` avec `local_embedding`/`cosine_similarity`.


## 2.28.0 — Boucle auto-fix et tests impactés

- `max_replans` lit `missions.maxReplans` (défaut 2, max 5) dans `try_replan`.
- `expand_impacted_tests_placeholder` remplace `{impacted_tests}` dans
  `verify_command` par les candidats de `code_index::impacted_test_candidates`
  (issus du diff `base..HEAD`), cités pour le shell. Réglage UI dans
  Réglages → Général.


## 2.28.0 — Synchronisation multi-machines

- `sync_machine_identity` (identifiant stable `backup.syncMachineId`, nom
  `backup.syncMachineName`) et `sync_fingerprint` (réglages hors préfixes
  locaux `backup.`/`sync.`/`update.` + compteurs de données hors réglages).
- `sync_latest_backup` publie `glm-sync-<machine>.glmbackup`,
  `glm-sync-latest.glmbackup` et l'index atomique `glm-sync-index.json`, et
  mémorise les snapshots vus (`backup.syncSeen`).
- `sync_status` / `backup_sync_status` calcule l'état (`disabled`,
  `up_to_date`, `local_ahead`, `remote_ahead`, `diverged`) et liste les
  machines ; `publish_sync_snapshot` (`backup_sync_publish`) crée un bundle
  chiffré ; `apply_sync_snapshot` (`backup_sync_apply`) vérifie le SHA-256,
  refuse les noms de fichiers suspects, restaure en fusion/écrasement et
  préserve l'identité locale.
- UI Réglages → Données (`backup-sync`) : nom de machine, état, publication,
  phrase secrète optionnelle, liste des snapshots avec Fusionner / Écraser.


## 2.28.0 — Code/RAG 3.0

- Schéma **v39** : colonne `code_symbols.embedding` (BLOB f32, 256 dimensions)
  remplie par `replace_code_file` et rétro-remplie par `migrate_v39`.
- `Db::code_semantic_symbols(root, query, limit)` calcule la similarité cosinus
  sur les vecteurs persistés (repli à la volée si absent) et alimente
  `format_semantic_symbols` ainsi que `format_repo_ask`.
- Outil `code_search relation=ask` : top symboles sémantiques, contexte
  appelants/appelés des trois meilleurs et tests probablement impactés
  (`impacted_test_candidates` sur les fichiers des symboles trouvés).


## 2.28.0 — Observabilité avancée

- `summarize_tool_performance` agrège `audit_tool_calls` (statuts
  `error`/`failed`/`denied` comptés en échecs, latence moyenne/p95/max, top 5
  par latence moyenne) ; `observability_metrics` y ajoute
  `cost_report(now, 30)` (coût et tokens 30 jours).
- Réglages → Journal d'audit : grille étendue (coût, tokens, appels/échecs,
  latences) et liste des outils les plus lents (`observability-tools`).


## 2.28.0 — PR de mission enrichie

- `mission_pr_body(mission, diff_stat, impacted_tests)` génère le corps
  Markdown de la PR : objectif, critères, liste de tâches `[x]`/`[ ]`, rapport
  (tronqué à 4 000 caractères), vérification (commande, résultat, code, durée,
  extrait de sortie 1 500 caractères), `git diff --stat base..commit` et tests
  probablement impactés. `mission_impacted_tests_for` mutualise le calcul des
  tests impactés entre la commande `mission_impacted_tests` et la création de PR.


## Unreleased — Sandbox iframe des plugins UI

- `apps/desktop/public/plugin-sandbox.html` + `plugin-sandbox.js` : hôte
  statique chargé dans une iframe `sandbox="allow-scripts allow-forms"`
  (origine opaque). Le bundle signé est importé via un Blob URL créé dans
  l'iframe (autorisé par `script-src 'self' blob:`), avec CSS de l'hôte et du
  plugin injectés, thème/classe/zoom recopiés et `ResizeObserver` pour la
  hauteur des réglages.
- Pont `postMessage` (`glm-sandbox-init`, `glm-host-update`, `glm-rpc`,
  `glm-rpc-result`, `glm-sandbox-error`, `glm-sandbox-resize`) validé par
  `event.source === iframe.contentWindow`. Shim `__TAURI_INTERNALS__`
  (`invoke`, `convertFileSrc`, `transformCallback` refusé) relayé à l'hôte.
- `pluginSandbox.ts` : `checkPluginInvoke` applique l'allowlist par permission
  (`gallery` : `images_*`, `get_settings`, `list_providers`, `app_info`,
  `set_setting` préfixes `images.`/`vision.`, `plugin:dialog|save` ; `read` :
  lecture seule) ; `buildHostSnapshot`, `collectAppCss`, `collectAppearance`.
- `plugin_ui_bundle` renvoie désormais `permissions` (manifeste du plugin) ;
  `PluginSlot.tsx` conserve un chemin direct pour les tests unitaires
  (`registerPluginModuleForTests`) et utilise le sandbox sinon.
- `plugins-ui/gallery` : contraste AA des badges provider (`color-mix`),
  bundle `gallery.js` inchangé et signature Minisign régénérée.

## Unreleased — Coffre age local

- `vault.rs` : format `glm-desktop-vault` v1 (`format`, `version`,
  `appVersion`, `createdAt`, `accounts`) chiffré age (scrypt ou destinataire
  `age1…`), taille limitée à 4 Mo, écriture atomique 0600.
- `export_vault` / `save_local_vault` collectent les secrets via
  `backups::collect_secrets` (mêmes comptes que la sauvegarde, sans clés de
  signature) ; `inspect_vault` ne renvoie que les noms de comptes ;
  `import_vault_with_store` filtre `valid_account_syntax` +
  `allowed_import_account` (`secret_accounts`, `integration-*`,
  `connection/*`) et ignore valeurs vides, `signing/*`, `backup/*` et noms
  invalides.
- Commandes Tauri `vault_*`, UI Réglages → Données (`vault-age`), API
  `lib/vault.ts` avec mocks E2E et tests unitaires/E2E.


## 2.48.0 — Fast Core IV : parallélisme élargi, coût fixe réduit et écritures hors thread async

- **Parallélisme et caches de lecture** : `tools::parallel_safe_spec` autorise les lectures MCP
  `readOnlyHint` (`requires_approval=false`), les connecteurs en lecture seule, `ocr`,
  `http_request` et `list_processes` en plus des lectures intégrées ; `read_file_range` et
  `count_lines` partagent `file_read_cache` (mtime/taille), et `list_files`, `find_file`,
  `directory_tree`, `git_log`, `code_search` utilisent `tool_result_cache` (TTL court + invalidation
  par les outils mutants).
- **Embeddings et modèles** : single-flight `EMBED_FLIGHTS` par (provider, modèle, hash) dans
  `documents::embed_hashed` ; cache 5 min de `list_provider_models`/`list_all_models` dans
  `AppState::model_cache` (invalidé avec le provider) ; `providers.recentPrewarm` mémorise les
  3 derniers providers préchauffés et le démarrage en préchauffe 2 en arrière-plan.
- **Coût fixe par tour** : descriptions des 15 outils cœur et prompt agentique compactés ;
  `PreparedToolPayload` (glm-llm) pré-sérialise les schémas OpenAI/Anthropic/Google/Ollama une
  fois par sélection d'outils, réutilisés via `Provider::chat_shared_prepared` /
  `retry_llm_chat_prepared` dans le chat et le Task Engine.
- **SQLite hors thread async** : `persist_async`, `record_tool_call` et `record_turn` passent par
  `spawn_blocking` ; le flush final est attendu avant `done`.
- **Streaming et cache Anthropic** : deltas `Thinking` groupés (~24 ms / 256 caractères) ;
  `LineBuffer` à curseur avec compaction amortie ; ancres `cache_control` adaptatives
  (`len - 3` = dernier message du tour précédent, `len - 1` = dernier message) ; TTL 1 h optionnel
  via `GLM_ANTHROPIC_CACHE_TTL=1h` et en-tête `anthropic-beta`.
- **Télémétrie A/B** : `perf.lastTurn` inclut `protocol` et `cacheRate` ; `PerfReport::comparison`
  calcule les deltas A/B et `regression` ; Doctor affiche le taux de cache provider, colore
  régressions/améliorations, propose « Rejouer en A/B » (`replayLastTurn`) et exporte JSON/CSV
  enrichis (delta, cacheRate).
- **Qualité et release** : 831 tests Rust, 434 tests Vitest, 93 tests E2E, SBOM CycloneDX 1.5,
  installation et preuves reportées dans `docs/CHANGELOG.md`.

## 2.47.0 — Fast Core III : HTTP/2, parité Task Engine, caches sans coût caché et télémétrie A/B

- **Réseau** : `glm-llm` active la feature `http2` de `reqwest` ; `shared_http_client()` configure
  HTTP/2 adaptatif, keep-alive ping et TCP keepalive (repli HTTP/1.1 automatique). Le provider
  sélectionné est préchauffé en arrière-plan (`prewarm_provider`, anti-rebond 30 s) pour négocier
  TLS/HTTP/2 et remplir le pool avant le premier message.
- **Parité Task Engine / sous-agents** : `task_engine::parallel_safe_segments` découpe les lots en
  suites contiguës de lectures sûres exécutées en parallèle ; les sous-agents utilisent
  `request_group_approval` et la portée dossier pour les écritures sûres du worktree.
- **Caches sans coût caché** : générations `McpManager::generation()` et
  `ConnectionManager::tool_specs_generation()`, cache court de `tool_specs` (2 s, sans
  `secret-tool` à chaque tour), empreinte provider limitée aux réglages du protocole, empreinte du
  résumé vérifiée avant clonage des messages anciens, cache de requêtes mémoire/RAG (TTL 15 s,
  128 entrées). Compteurs cumulés exposés par `perf_report`.
- **Flux** : `LineBuffer` (octets, lignes SSE/NDJSON) remplace les buffers `String` drainés ligne par
  ligne dans OpenAI, Anthropic, Google et Ollama ; le chat maintient une estimation incrémentale des
  tokens de contexte (messages, résultats d'outils, compaction, définitions).
- **Outils** : `initial_names_for_query` expose un socle minimal + les outils code/web/RAG/consult
  détectés par intention, `search_tools` restant le filet ; `agent.toolPreselect=false` ou
  `GLM_DISABLE_TOOL_PRESELECT=1` restaure les 15 outils cœur.
- **Télémétrie** : `commands_perf.rs` (`perf_report`, `perf_export` JSON/CSV) conserve les 20
  derniers tours (`perf.history`), expose les taux de réussite des caches locaux et permet une
  comparaison A/B des deux derniers tours dans Doctor.
- **Latence** : persistance SQLite du streaming toutes les 2,5 s seulement si le texte a changé,
  `perf.lastTurn` non réécrit à l'identique, préchargement du registre d'outils et du prompt statique
  au démarrage.
- **Qualité et release** : 826 tests Rust, 433 tests Vitest, 92 tests E2E, SBOM CycloneDX 1.5,
  installation et preuves reportées dans `docs/CHANGELOG.md`.

## 2.46.0 — Fast Core II : cache provider, zéro-copie, cache conversation et approbations groupées

- **Providers** : `resolve_provider_cached` met en cache les clients construits dans
  `AppState::provider_cache`, validés par empreinte (provider, réglages Ollama/cloud,
  environnement) et invalidés explicitement à l'enregistrement/suppression ; la durée de
  résolution alimente `last_keyring_ms`. `Provider::chat_shared` reçoit
  `Arc<Vec<Message>>` / `Arc<Vec<ToolDefinition>>` : OpenAI, Anthropic, Google et Ollama
  sérialisent la requête avant de lancer la tâche réseau, `retry_llm_chat_shared` ne clone
  plus que les `Arc`, et le chat, le Task Engine et les sous-agents conservent la
  conversation dans un `Arc` muté en place (`Arc::make_mut`).
- **Caches** : `static_system_prompt_cached` (empreinte bot(s), effort, routage, dossier de
  travail et métadonnées `.glm/AGENTS.md`/`AGENTS.md`) et `tools::cached_definitions`
  (empreinte compétences/MCP/connecteurs) évitent de reconstruire le prompt et les schémas à
  chaque message, tâche ou consultation.
- **Anthropic et métriques** : points `cache_control: ephemeral` sur les deux derniers
  messages (4 maximum avec le système et le dernier outil) ; `Usage` expose
  `cached_tokens` et `cache_creation_tokens` (Anthropic, `prompt_tokens_details.cached_tokens`
  OpenAI, `cachedContentTokenCount` Gemini), agrégés dans `perf.lastTurn` et le coût.
- **Historique** : `compact_history_deterministically` tronque les anciens résultats
  d'outils puis retire les échanges anciens par blocs jusqu'au budget ; au-delà de 75 % du
  budget, `spawn_background_summary` résume les messages anciens en arrière-plan
  (`max_tokens = 320`, `think = false`), persisté pour le tour suivant et mis en cache par
  empreinte (`session.summaryFingerprint.*`). Le premier token n'attend jamais de résumé.
- **Approbations** : `request_group_approval` émet une seule confirmation pour les appels
  explicites d'un lot ; `workspace_write_root` / `workspace_scope` autorisent pour la
  session les écritures `write_file`/`edit_file`/`append_file` sûres dans le dossier de
  travail approuvé, en excluant shell, suppressions, secrets, MCP/connecteurs, liste noire
  explicite et chemins hors dossier. `resolve_tool_approval` gère les portées `session`,
  `persistent` et `workspace`.
- **Exécution** : `parallel_safe_segments` exécute chaque suite contiguë de lectures sûres
  en parallèle, y compris après une écriture ; `grep_search`, `list_directory`, `git_status`
  et `git_diff` sont mis en cache par arguments + mtime/HEAD avec invalidation par les
  outils mutants et TTL court. La section Performance de Doctor lit `perf.lastTurn`.
- **Qualité et release** : 820 tests Rust, 432 tests Vitest, 91 tests E2E, SBOM CycloneDX 1.5,
  installation et preuves reportées dans `docs/CHANGELOG.md`.

## 2.45.0 — Fast Core : cache, préfixe stable, outils compacts et parallélisme

- `glm-llm` : `shared_http_client()` partagé par OpenAI-compatible, Anthropic, Google et Ollama
  (pool keep-alive 300 s, 16 connexions inactives max, TCP_NODELAY) ; Anthropic ajoute
  `cache_control: ephemeral` sur le bloc système et le dernier outil ; préfixe stable pour les
  caches automatiques OpenAI/DeepSeek/Gemini.
- Prompt : `build_static_system_prompt` (persona, règles agentiques, instructions projet, rôles
  consultatifs) séparé de `build_dynamic_context` (mémoires, pièces jointes, RAG, compétences) ;
  le contexte dynamique est rattaché au dernier message utilisateur en mémoire et n'est plus
  persisté ni injecté dans le préfixe système. `system_prompt_parts_async` lance en parallèle
  `recall_user_memories` et `auto_rag_lookup`.
- Outils : `CORE_TOOLS` réduit de 41 à 15 outils essentiels ; `search_tools` charge le reste à la
  demande ; `TASK_CORE_TOOLS` (17 outils de code) pour les tâches sans allowlist explicite.
- Exécution : `retry_tool_with_clock` échoue immédiatement sur erreur déterministe (seuls réseau,
  timeout, 429 et 5xx sont retentés) ; préfixe contigu de lectures sûres exécuté en parallèle dans
  le chat et le Task Engine même dans un lot mixte lecture+écriture ; découverte sémantique
  d’outils lancée en tâche de fond parallèlement à l’exécution ; cache de lecture validé par
  (mtime ns, taille) dans `AppState::file_read_cache` ; compaction déterministe des observations
  à chaque tour d’outils.
- Streaming et télémétrie : événements `chat://token` groupés (~24 ms / 256 caractères, première
  delta immédiate), mises à jour de sous-agents en streaming sans réécriture SQLite à chaque lot,
  métriques `perf.lastTurn` (`totalMs`, `firstTokenMs`, `llmMs`, `toolsMs`, `llmCalls`,
  `contextTokens`, `iterations`) et journal `GLM_PERF`.

## 2.44.0 — Task Engine unique, rôles Dots consultatifs, suppression de la délégation multi-agents

- `task_engine.rs` : moteur unique `TaskEngine` (provider/modèle, échantillonnage, annulation,
  échéance `tasks.timeoutSecs` 15–600 s, budget d'itérations 10 par défaut) utilisé par les
  tâches de code/missions et les consultations de rôles ; `consult_role` exécute un seul appel
  sans outils (30 s max) ; `shared_session_context` transmet un contexte compact ; les lectures
  sûres d'un même tour sont exécutées en parallèle (`can_parallelize_tool_calls` /
  `execute_parallel_tool_calls`).
- `subagents.rs` : la boucle d'exécution utilise `TaskEngine` et les lots parallèles ; les bots
  `bot:*` sont refusés comme sous-agents ; budget par défaut ramené à 10, synthèse finale
  uniquement si la réponse texte est vide ; `spawn_bot` et les rôles bots associés supprimés.
- Outils et prompt : `delegate_to_bot` remplacé par `consult_bot` (rôle expert, un appel court
  sur le modèle actif, sans outils ni sous-agent) ; le prompt système n'impose plus de déléguer
  et ne liste les Dots que comme consultations facultatives ; routage, effort et passerelle
  headless mis à jour.
- UI : cartes de consultation Dots dans le chat (`consult_bot`), panneau « Tâches de code »,
  Botothèque présentée comme rôles experts ; tests de régression Rust/Vitest/E2E 2.44.

## 2.43.0 — Commit Git supervisé, prompts à variables, archive complète ZIP, connecteur RSS/Atom, profil étendu

- Studio Git : `Workspace`/`studio::stage_paths` et `studio::commit` (indexation/désindexation
  de fichiers validés, aperçu du diff indexé, `--amend`, refus des fichiers sensibles et des
  conflits, hooks Git exécutés sans contournement, erreurs remontées, aucun push) ; commandes
  `studio_git_stage`, `studio_git_unstage`, `studio_git_commit` ; panneau « Commit supervisé »
  avec confirmation explicite (`approved: true`).
- Prompts à variables : module `lib/promptVariables.ts` (`{{nom}}`, `{{nom|défaut}}`,
  extraction, rendu, mémorisation `localStorage` par prompt) ; formulaire de remplissage à
  l'insertion, aperçu du prompt final et insertion via `queueComposerDraft` ; contenu brut
  conservé pour la recherche, les tags, l'export/import JSON et la bibliothèque des
  automatisations.
- Archive complète de conversation : `conversation_archive.rs` exporte un ZIP avec
  `transcript.md`, `manifest.json` structuré (métadonnées, messages, raisonnement, skills,
  appels d'outils, pièces jointes et texte extrait) et fichiers joints ; `export_session`
  accepte `zip` ; import `conversation_archive_preview`/`conversation_archive_import` avec
  détection de doublons (`glm-archive`), option de copie forcée, restauration de la session,
  des messages, du raisonnement, des appels d'outils et des pièces jointes dans
  `data_dir/attachments/imported/` ; UI Réglages → Importer des conversations.
- Connecteur RSS / Atom (16e connecteur) : `ConnectorId::Rss`, `AuthKind::None`,
  `Capability::ReadFeed`, parsing `rss.rs` (RSS 2.0 et Atom, titres, liens, résumés, dates,
  identifiants), intervalle par flux (`extra.intervalMinutes`, 5–1 440 min), test et ping
  sans secret, synchronisation dédupliquée (`connection.rss.seen`, 500 clés), événements
  `read_feed` exploitables par les déclencheurs connecteur des automatisations.
- Profil `.glmprofile` v2 : `profile.rs` inclut compétences personnalisées, modèles de
  missions et automatisations (configurations assainies des clés sensibles), aperçu détaillé
  `profile_preview`, import `merge`/`replace` via `profile_import`, conservation des secrets
  locaux ; UI Réglages → Données avec choix du mode et confirmation.
- Qualité : tests Rust/Vitest/E2E 2.43, OpenAPI 2.43.0 (schéma 50), README FR/EN,
  ARCHITECTURE, PROVIDERS, manuel/PDF et pages `.io` mis à jour ; release signée GPG + Minisign.

## 2.42.0 — Raccourcis personnalisables, centre de stockage, Studio recherche/remplacement, capture web, accueil Reprendre

- Raccourcis clavier : module `lib/shortcuts.ts` (actions, combinaisons canoniques `Mod+…`,
  capture clavier, formatage, détection de conflits), store `useShortcutsStore` persisté via
  `shortcuts.<action>`, dispatch global unique dans `App.tsx`, éditeur dans Réglages → Raccourcis
  et actions Verrouiller/Comparateur.
- Centre de stockage : module `storage` (`storage_report`, `storage_purge`) avec répartition
  base+WAL, sauvegardes, snapshots, pièces jointes, images, pages web, cache d'embeddings
  (`embedding_cache_stats`/`clear_embedding_cache`) et index de code
  (`code_index_storage_estimate`/`clear_code_index`) ; nettoyage des pièces jointes orphelines
  (`all_attachment_paths`), UI Réglages → Données et contrôle `storage` dans le rapport de support.
- Studio : `Workspace::search_content`/`replace_content` (regex ou littéral, casse, exclusions et
  secrets, approbation obligatoire), commandes `studio_search_content`/`studio_replace_content`,
  boîte de dialogue Rechercher/Remplacer avec résultats groupés, navigation fichier:ligne et
  confirmation avant remplacement global.
- Documents web : schéma **v50** (`documents.source_url`), `documents_ingest_url` (validation URL,
  `web::fetch_page`, snapshot Markdown `data_dir/web-documents/`, indexation et métadonnées),
  suppression du snapshot avec le document, bouton « Ajouter une URL » et lien source ouvrable.
- Accueil « Reprendre » : composant `HomeDashboard` affiché sur le chat vide (conversations
  récentes, missions en cours/planifiées, documents récents, dépense du jour, actions rapides),
  désactivable via `appearance.homeDashboard`.

## 2.41.0 — Verrouillage applicatif, missions planifiées, webhooks sortants, collections Documents, comparateur

- Verrouillage : module `app_lock` (phrase secrète ≥ 8 caractères dans le Secret Service, réglages
  `security.appLockEnabled`/`security.appLockIdleMin`, commandes `app_lock_status/enable/disable/verify`
  avec limitation des tentatives), écran de verrouillage, verrouillage manuel (barre latérale, palette),
  verrouillage automatique par inactivité et au démarrage.
- Missions planifiées : schéma **v49** (`scheduled_missions`), module DB `db_scheduled_missions`,
  commandes `mission_schedule_list/create/cancel/reschedule`, boucle `commands_scheduled::spawn_scheduler`
  (toutes les 15 s, reprise au redémarrage, lancement avec le plan exact via
  `MissionRuntime::start_with_plan`), événement `mission://scheduled`, bouton « Planifier » dans
  l'aperçu du plan et panneau « Missions planifiées ».
- Webhooks sortants : action d'automatisation `webhook` (`actionConfig.url`, `timeoutSec`), jeton
  Bearer dans le Secret Service (`automation-outgoing/<id>`), envoi POST JSON avec contexte du
  déclencheur (`execute_webhook_action`), audit et historique des runs, test
  `automation_outgoing_test`, commandes de gestion du jeton.
- Collections de documents : schéma **v49** (`document_tags`), `Document.tags`, normalisation
  (minuscules, 8 max, 32 caractères), édition groupée (`documents_set_tags`, `documents_bulk_tag`),
  filtre bibliothèque et filtres SQL `search_document_chunks_fts_collection`/
  `document_chunk_vectors_collection`, réglage `documents.autoRagCollection` appliqué à l'auto-RAG,
  aux passages injectés et à `rag_search` (argument `collection` optionnel).
- Comparateur de modèles : module `compare` (`CompareManager`, événements `compare://delta`/
  `compare://done`, `model_compare_start/cancel/save_session`) avec providers métrés, latence,
  premier jeton, tokens et coût indicatif ; modal côte à côte (chat/topbar/palette) et bouton
  « Continuer dans une conversation ».

## 2.40.0 — Modèles Ollama, instructions AGENTS.md, sessions épinglées, dossiers surveillés, Doctor enrichi

- Modèles locaux : module `ollama_manager` (statut `/api/tags` avec tailles, quantification,
  dates et espace disque total ; `ollama_pull_start` streame `/api/pull` en NDJSON et émet
  `ollama://pull` avec annulation `ollama_pull_cancel` ; `ollama_model_delete` ;
  `ollama_model_test` via `/api/generate`). UI de gestion dans Réglages → Modèles &
  Providers (progression, annulation, test, suppression, recommandations VRAM).
- Instructions de projet : `project_instructions` lit `.glm/AGENTS.md` (prioritaire) ou
  `AGENTS.md`, tronque à 32 Ko, expose `project_instructions_get`/`project_instructions_save`
  (édition dans le menu du dossier de travail) et injecte le bloc dans le prompt système du
  chat (`build_system_prompt`) et le prompt utilisateur du planificateur de missions
  (`plan_mission_with_provider_with_context`).
- Sessions : schéma **v48** (`sessions.pinned_at`, `sessions.archived_at`), commandes
  `session_set_pinned`/`session_set_archived`, tri épinglées en tête, filtre Actives/Archivées
  dans la barre latérale et recherche couvrant aussi les archivées.
- Documents : table **v48** `watched_folders` et module `watched_folders` (scan récursif
  borné à 500 fichiers/dossier, dossiers techniques ignorés, indexation incrémentale par
  taille/mtime, suppression des documents dont le fichier a disparu, compteurs ajout/màj/
  suppression/échec). Commandes `documents_watch_list/add/remove/set_enabled/scan`, boucle
  automatique au démarrage (≈ 8 s) puis toutes les `documents.watchIntervalMin` minutes
  (défaut 15), UI Réglages → Documents.
- Doctor : module `support_report` (contrôles application, SQLite, permissions, disque via
  `statvfs`, Ollama, providers sans secrets, sauvegardes, documents/dossiers surveillés, MCP)
  et rapport Markdown/JSON expurgé (`support_report`) ; `DoctorDialog` affiche les contrôles,
  copie/exporte le rapport et relance `documents_reindex`.
- Dépendances : actions GitHub à jour, groupes pnpm patch/minor et Cargo patch intégrés,
  bundle UI Galerie reconstruit et re-signé Minisign.

## 2.39.0 — Snapshots de maintenance, rétention, Documents groupés, conditions webhook, modèles étiquetés

- Snapshots de maintenance : `list_maintenance_snapshots_at` applique la
  rétention `backup.snapshotKeep` (1–20, défaut 5) aux préfixes
  `glm-precompact-` et `glm-pre-migration-` et liste tailles/dates ;
  résolution sûre par nom (`resolve_maintenance_snapshot`). Commandes
  `maintenance_snapshots_list`, `maintenance_snapshot_inspect`
  (`Db::inspect_snapshot`), `maintenance_snapshot_restore`
  (`Db::restore_snapshot` Overwrite), `maintenance_snapshot_export`,
  `maintenance_snapshot_delete` et section Réglages → Données.
- Rétention des données : `RetentionPolicy`/`RetentionCounts`,
  `Db::retention_preview` et `Db::apply_retention` (sessions/messages,
  audit, livraisons webhook, demandes API traitées, images et fichiers
  associés sous le dossier de données) ; commandes `retention_preview`,
  `retention_purge`, purge automatique au démarrage
  (`apply_startup_retention`, réglages `privacy.retention.*Days`) et UI
  Réglages → Confidentialité avec aperçu et confirmation.
- Documents : `documents_reindex` accepte `document_ids` et
  `documents_delete_many` supprime une sélection ; l'UI ajoute sélection
  multiple, barre d'actions groupées, tri (nom/date/taille/type) et filtre
  par statut tout en conservant la virtualisation.
- Webhooks : `WebhookCondition` + `parse_webhook_conditions` /
  `evaluate_webhook_conditions` (chemins JSON, opérateurs equals, contains,
  startsWith, exists, 20 règles max) évalués avant `run_now_with_trigger` ;
  une condition non satisfaite renvoie 202 `{ignored:true, reason}` et
  enregistre `webhook_deliveries.skipped_reason` (schéma **v47**) ; UI
  d'édition des conditions et affichage du motif sans bouton Rejouer.
- Missions/modèles : schéma **v47** (`mission_templates.tags` JSON) ;
  commandes de sauvegarde/mise à jour avec tags normalisés (8 max, 32
  caractères), duplication conservant les tags ; filtre recherche/étiquette
  et import/export JSON de toute la bibliothèque (`lib/missionPlan.ts`),
  lancement direct d'un modèle (`template-launch`) depuis l'aperçu.
- Palette : quick action dynamique `action:mission-requests` (compteurs
  file/échecs), `action:clear-documents-history`, bouton Lancer sur les
  automatisations activées (`automation_run_now` + rechargement du store),
  événements `glm:open-mission-requests` et `glm:documents-history-cleared`.

## 2.38.0 — Relance headless, diff et modèles de plans, webhooks filtrables, Documents par type, plugins portables

- File headless : `Db::requeue_mission_request` (demandes `failed`/`canceled`
  → `queued`, erreur et mission effacées) ; `POST /v1/mission-requests/{id}/retry`
  (portée missions), trait `Backend::mission_request_retry`, commande Tauri
  `mission_request_retry`. Le panneau « Demandes API » filtre par statut
  (`mission_requests_list(status, limit)`), ouvre la mission liée via
  `missionId` et propose « Relancer » pour les échecs/annulations.
- Missions : `lib/missionPlan.ts::diffPlanTasks` compare le plan original et
  le plan édité (tâches ajoutées/supprimées/modifiées, champs agent, prompt,
  acceptation, dépendances, périmètre fichiers, objectif/acceptation). Schéma
  **v46** ajoutant `mission_templates.updated_at`, `usage_count` et
  `last_used_at` ; `Db::get_mission_template`, `update_mission_template`,
  `mark_mission_template_used` ; commandes `mission_template_update`,
  `mission_template_duplicate`, `mission_template_mark_used`.
- Webhooks : `Db::list_webhook_deliveries_filtered(automation_id, limit, ok,
  since_ms)` et `prune_webhook_deliveries(automation_id, before_ms)` ;
  commandes `automation_webhook_deliveries` (filtres statut HTTP/période),
  `automation_webhook_replay_failures` (rejeu séquentiel des livraisons en
  échec avec payload stocké, résumé `attempted/succeeded/failed`) et
  `automation_webhook_deliveries_prune` ; UI filtres, rejeu groupé, purge
  (> 30 jours) et copie ID/payload.
- Documents/RAG : `search_document_chunks_fts_scoped` et
  `document_chunk_vectors_scoped` acceptent un filtre `kind` en plus de
  `document_id` ; `documents_search` transmet `kind`. L'UI filtre par type,
  regroupe les résultats par document (`documents-result-group`), exporte en
  Markdown (`lib/documentsExport.ts`) et efface l'historique des recherches.
- Plugins : `serializePluginStorage`, `parsePluginStorageFile` et
  `importPluginStorage(plugin, entries, "merge"|"replace")` (validation
  clés/valeurs, quota 50 000, atomique) ; boutons Exporter/Importer JSON et
  choix du mode dans Réglages → Plugins.
- Palette : `lib/palettePrefs.ts` (favoris et 5 derniers actions exécutées
  persistés en localStorage) ; étoile d'épinglage sur les actions rapides,
  filtre « Favoris uniquement » et section « Récents » en tête des résultats.

## 2.37.0 — Pilotage de la file headless, modèles de plans, compaction sûre, Documents enrichis

- File headless : `Db::list_mission_requests(status, limit)` (plus récentes
  d'abord), `Db::prune_mission_requests(keep, max_age_ms)` et purge automatique
  (200 traitées / 30 jours) après enqueue et clôture ; statut `canceled`.
  Trait `Backend::mission_requests_list` / `mission_request_cancel`, routes
  `GET /v1/mission-requests` (read) et `POST /v1/mission-requests/{id}/cancel`
  (missions) ; commandes Tauri `mission_requests_list` /
  `mission_request_cancel` et panneau « Demandes API » dans la vue Missions
  (rafraîchissement toutes les 8 s, annulation des demandes en file).
- Modèles de plans : schéma **v45** ajoutant `mission_templates`
  (`id`, `name`, `goal`, `acceptance`, `requires_verification`, `plan_json`,
  `critique_json`, `created_at`). `Db::save_mission_template`,
  `list_mission_templates`, `delete_mission_template` ; commandes
  `mission_template_save/list/delete` (validation `validate_plan`, critique
  sérialisée). L'aperçu permet d'éditer `filesScope`, de dupliquer une tâche,
  de réinitialiser le plan d'origine, de valider localement le DAG
  (`lib/missionPlan.ts`) et d'exporter/importer le plan en JSON.
- Compaction : `backup_compact` crée d'abord un instantané cohérent
  `<data_dir>/backups/glm-precompact-<ms>.db` (rotation des 5 derniers),
  puis `Db::compact_database` exécute `VACUUM`, `ANALYZE` et
  `PRAGMA wal_checkpoint(TRUNCATE)` en mesurant durée, tailles avant/après,
  tailles WAL et sauvegarde (`DatabaseCompactReport` enrichi).
- Plugins : `setPluginStorageValue` (limite 10 000 caractères/valeur et quota
  50 000), `getPluginStorageValue`, `pluginStorageNamespaces`,
  `purgeOrphanPluginStorage` ; l'UI permet de modifier/ajouter des clés et de
  purger les namespaces des plugins désinstallés.
- Documents/RAG : `search_document_chunks_fts_filtered` et
  `document_chunk_vectors_filtered` (filtre `document_id`), commande
  `documents_search` avec `documentId` ; l'UI ajoute la portée « ce document »,
  choisit topK (5/8/20), garde les 5 dernières recherches, surligne l'extrait
  cité et copie la référence (`fichier · page · section · chunk #n`).
- Palette : actions rapides « Basculer le mode Essentiel / Avancé »
  (`toggleInterfaceMode`), « Basculer la langue (FR / EN) », « Réglages :
  Voix » (Serveur local déjà présent) ; aucune troncature des actions rapides.

## 2.36.0 — File de missions headless, édition du plan, optimisation base, stockage plugins

- API/missions : schéma **v44** ajoutant la table `mission_requests` (`id`,
  `repo`, `goal`, `acceptance`, `verify_command`, `budget_usd`, `status`,
  `mission_id`, `error`, `created_at`, `processed_at`) avec index
  `(status, created_at)`. `Db::enqueue_mission_request`,
  `get_mission_request`, `list_pending_mission_requests`,
  `finish_mission_request`. Dans `glm serve`, `POST /v1/missions` valide le
  payload et renvoie `202 Accepted` avec `requestId` ; nouvel endpoint
  `GET /v1/mission-requests/{id}` (portée read). Côté desktop,
  `MissionManager::process_queued_requests` (garde `AtomicBool`) est lancé au
  démarrage et à chaque tick des automatisations, lance les missions via
  `start` et clôture chaque demande `accepted`/`failed`.
- Missions : l'aperçu de plan permet d'éditer chaque tâche (agent, prompt,
  acceptation, dépendances), d'en ajouter/supprimer ; le lancement envoie le
  plan édité à `mission_start_with_plan` qui appelle
  `fleet_planner::validate_plan` (DAG, dépendances, cycles, agents autorisés)
  avant `start_prepared`.
- Données : `Db::compact_database` exécute `PRAGMA integrity_check`, `VACUUM`,
  `ANALYZE`, puis contrôle l'intégrité et renvoie `DatabaseCompactReport`
  (`beforeBytes`, `afterBytes`, `savedBytes`, `integrityBeforeOk`,
  `integrityAfterOk`) ; commande Tauri `backup_compact` et bloc « Optimisation
  de la base » dans Réglages → Données.
- Plugins : `pluginStorageKeys` / `removePluginStorageKey` listent les clés
  namespacées avec leur taille et permettent leur suppression individuelle
  depuis Réglages → Plugins (en complément de « Vider le stockage »).
- Documents/RAG : les résultats de recherche sont cliquables et accessibles au
  clavier, surlignent les termes recherchés (`<mark>`) et proposent un bouton
  « Copier » par extrait ; la recherche conserve le bouton d'ouverture externe.
- Palette : actions rapides « Aperçu de plan de mission » (ouvre Missions et
  la modale d'aperçu via l'événement `glm:open-mission-plan-preview`),
  « Réglages : Plugins », « Réglages : Données » et « Basculer le thème ».

## 2.35.0 — Plan exact, rejeu webhook, voix, recherche clavier

- Missions : `MissionManager::start_prepared` factorise le lancement ;
  `start_with_plan` valide le plan fourni (`fleet_planner::validate_plan` avec
  `available_roles`) et lance sans re-planification. Commandes
  `mission_preview_critique` (critique seule via
  `missions::critique_plan_preview`) et `mission_start_with_plan` (payload
  `MissionPlanInput` camelCase → `FleetPlan`). L'aperçu transmet exactement le
  plan et la critique affichés.
- Webhooks : schéma **v43** ajoute `webhook_deliveries.payload` (JSON assaini,
  expurgé, borné à 4 000 caractères) ; `record_webhook_delivery` stocke le
  payload, `get_webhook_delivery` le relit. Commande
  `automation_webhook_delivery_replay` (POST loopback réel avec le payload
  stocké et le jeton) et bouton « Rejouer » + détail du payload dans la fiche.
- Documents/RAG : `Db::document_chunk_content(document_id, seq)` et commande
  `documents_chunk` ; le bandeau de citation charge l'extrait, l'affiche avec
  bouton Copier ; les résultats de recherche Documents sélectionnent la
  citation (ouverture externe conservée via une icône dédiée).
- Voix : `list_piper_voices` alimente un sélecteur des voix `.onnx` détectées
  avec bouton Rafraîchir ; l'échantillon passe la voix sélectionnée en
  `voiceId` à `voice_speak_text`.
- API : `Backend::mission_resume` (desktop via `resume_failed`, 501 dans
  `glm serve`), `Backend::audit_verify` (`verify_audit_chain`), `Backend::health`
  (schéma SQLite, compteurs missions/automatisations fusionnés dans `/health`) ;
  routes `POST /v1/missions/{id}/resume` (portée missions) et
  `GET /v1/audit/verify` (portée read).
- Recherche messages : la barre latérale aplatit les hits visibles
  (`flatHits`), gère ↑/↓ et Entrée au clavier dans le champ, met en évidence le
  hit actif (`is-active`, survol) et affiche un compteur de résultats.

## 2.34.0 — Aperçu de plan, audit API, citations RAG et finitions

- Missions : commandes `mission_plan_preview` (validation du dépôt Git,
  planificateur + critique LLM sans worktree, calcul `requiresVerification`
  via `plan_changes_code`) et `mission_start` (lancement direct depuis
  l'interface). La vue Missions ouvre une modale d'aperçu (objectif, dépôt,
  acceptation, vérification), affiche les tâches et la critique et interdit le
  lancement sans commande de vérification lorsque le plan modifie du code.
- Automatisations : `automation_webhook_test` envoie une requête HTTP POST
  réelle sur la boucle locale avec `X-GLM-Token` (payload `event=test`),
  mesurée et retournée (`WebhookTestResult`), ce qui alimente livraisons et
  audit ; l'historique des runs extrait l'identifiant de mission du résumé
  (`Mission <uuid> …`) et propose « Ouvrir la mission ».
- API : `Backend::record_audit` / `audit_events` et middleware `track_request`
  enregistrent chaque appel (hors `/health` et `/v1/audit`) dans le journal
  d'audit scellé (`category = "api"`, méthode + route, statut, durée, libellé
  de jeton), exposé par `GET /v1/audit?limit=` (portée read). Le filtre
  Sécurité de l'UI Audit classe les événements `api`.
- Plugins : Réglages → Plugins affiche `pluginStorageTotal` par plugin
  (`N / 50000` caractères) et un bouton « Vider le stockage »
  (`clearPluginStorage`) ; un compteur de rafraîchissement met à jour l'UI.
- Voix : l'échantillon de Réglages → Voix passe par `voice_speak_text`
  (lecture annulable, config voix/vitesse courante) avec bouton
  `voice_speak_stop`.
- RAG : `useDocumentsStore.citation` mémorise la source cliquée
  (`documentId`, `path`, `chunkId`, page/section) ; `MessageItem` bascule sur
  la vue Documents et `DocumentsView` affiche un bandeau de citation, surligne
  et défile jusqu'au document cité (`is-cited`, virtualiseur ou
  `scrollIntoView`), avec bouton d'ouverture externe.

## 2.33.0 — Recherche actionnable, missions et webhooks

- Recherche de messages : `useChatStore.pendingMessage` + `jumpToMessage`
  (session + message) ; `MessageList` révèle l'index via le virtualiseur,
  applique `is-nav-target` et efface la cible après 2,4 s. La barre latérale
  ajoute un bouton « Effacer les filtres ».
- Missions : les constats de revue et de vérification sont cliquables et
  ouvrent le Studio au `fichier:ligne` (`selectFile(path, line)` ou
  `pendingFile`) ; un encart « Échecs restants » liste les tâches en échec avec
  reprise individuelle (`mission_resume` + `taskId`).
- Webhooks : le corps JSON est validé, assaini (contrôles retirés), expurgé
  par `redact_sensitive`, borné à 4 000 caractères et injecté dans le contexte
  du prompt ou de l'acceptation de mission. Chaque requête est enregistrée
  dans `webhook_deliveries` (statut HTTP, durée, run lié, erreur, taille) et
  dans le journal d'audit (`category = "webhook"`, action `delivered`/
  `rejected`). L'UI liste les 5 dernières livraisons dans la fiche webhook.

## 2.33.0 — API headless : parité de recherche, détails et usage persisté

- `glm_memory::code_query` (nouveau module) regroupe les formatages
  (`format_impact`, `format_semantic_symbols`, `format_repo_ask`,
  `format_symbol_context`, `format_symbol_snippet`, `format_file_outline`,
  `format_symbol_references`, `format_calls_resolved`…) et
  `code_search_json` utilisés à la fois par `DesktopBackend` et `CliBackend`.
  Toutes les relations (`symbols`, `semantic`, `file`, `references`,
  `snippet`, `ask`, `impact`, `context`) et `max_lines` sont donc alignées.
- Nouvelles routes : `GET /v1/missions/{id}` (portée read),
  `POST /v1/missions/{id}/cancel` (portée missions ; annulation réelle côté
  desktop, passage SQLite en `canceled` côté `glm serve`),
  `GET /v1/automations/{id}` (portée read). `ChatError::NotFound` renvoie 404
  `not_found`.
- Usage persisté : `Backend::load_usage`/`save_usage` sauvegardent la map
  `TokenUsage` (scopes, requêtes, chat, erreurs, endpoints, dernière
  utilisation) dans le réglage SQLite `server.usage` ; les compteurs
  survivent aux redémarrages. `docs/openapi.yaml` couvre les nouvelles routes.

## 2.33.0 — Plugins (quota), schéma v42, palette et actions rapides

- Plugins UI v1 : quota global de 50 000 caractères par plugin
  (`PLUGIN_STORAGE_TOTAL_LIMIT`, `pluginStorageTotal`) en plus de la limite de
  10 000 caractères par valeur ; `storage.clear()` via `hostCall`
  (`clearPluginStorage`) et exemple complet dans
  `docs/examples/plugin-ui-v1/` + `docs/PLUGIN_GUIDE.md`.
- Schéma **v42** : colonne `code_symbols.doc` (docstrings persistées et
  relues par `code_search_symbols`, `code_file_symbols`,
  `code_symbols_for_root`, `code_semantic_symbols`, formatées dans
  `format_symbols`/`format_symbol_snippet`/`format_file_outline`) et table
  `webhook_deliveries` ; `CODE_INDEX_VERSION = 2` déclenche une réindexation
  unique des index existants.
- Palette : groupe `actions` (12 groupes) avec actions rapides « Nouvelle
  conversation », « Lancer une automatisation », « Serveur local » et
  « Journal d'audit » ; toujours visible en mode Essentiel.

## 2.32.0 — Missions 4.0 (réglages, reprise par tâche) et webhooks durcis

- Réglages → Général exposent `missions.planCritique` et `missions.diffReview`
  (Toggles persistés).
- `MissionManager::resume_failed(..., task_id: Option<&str>)` accepte une tâche
  ciblée ; `MissionState::selective_resume` autorise le scheduler à relancer
  les tâches en attente sans replan automatique tant que d'autres tâches
  restent en échec, et est remis à `false` à la fin de mission. La commande
  `mission_resume` accepte `taskId` optionnel ; l'UI Missions ajoute le bouton
  « Reprendre cette tâche », une légende de statuts et le focus clavier
  DAG → carte de tâche.
- Webhook local : limite de débit glissante `WebhookRateLimiter`
  (`WEBHOOK_RATE_LIMIT = 30` requêtes / 60 s, réponse 429), corps limité à
  64 Kio (`DefaultBodyLimit`), état `WebhookRuntime` (port actif, jeton
  d'annulation, erreur) exposé par `WebhookStatus` et les commandes
  `automation_webhook_status` / `automation_webhook_restart` (changement de
  port à chaud, erreur de conflit conservée sans arrêter l'application).
  L'UI Automatisations affiche le statut global, le statut dans la fiche et un
  champ de port avec application immédiate.

## 2.32.0 — API headless : glm serve, usage et OpenAPI

- `ChatError::NotImplemented` mappe une réponse HTTP 501 `not_implemented`.
  `CliBackend::create_mission` et l'action `mission` répondent explicitement
  501 ; `CliBackend::run_automation` exécute les automatisations d'action
  `prompt` via `library::run_with_provider_trigger` (origine `api`, journal
  d'exécution SQLite).
- `GET /v1/usage` expose par jeton `requests`, `chatRequests`, `errors`, la
  ventilation `endpoints` et `lastUsedAt` (sans jeton complet). Un middleware
  `track_request` alimente les compteurs à partir du jeton Bearer et du chemin.
- Spécification OpenAPI 3.1 dans `docs/openapi.yaml` et exemples `curl` dans
  `docs/HEADLESS.md`.

## 2.32.0 — Index de code v41, plugins UI v1 et navigation

- Schéma **v41** : table `code_index_meta(root, index_version, updated_at)`
  (`code_index_version`, `mark_code_index_version`). `index_repository` force
  une réindexation unique si la version enregistrée est antérieure à
  `CODE_INDEX_VERSION` (1), puis marque la racine — un dépôt sans référence
  n'est plus réindexé à chaque passe.
- Plugins UI v1 : `window.glmPlugin.invoke(command, args)` passe par la même
  allowlist `checkPluginInvoke` ; `clearPluginStorage(plugin)` purge le
  stockage namespacé à la désinstallation (`SettingsPlugins`).
- Palette Ctrl+K : les actions `git:*` pilotent réellement le Studio
  (`applyGitAction` : onglet/section Git focalisée ou diff worktree) ; les
  symboles ouvrent le fichier à la ligne cible
  (`EditorBuffer.line`, `createEditor({ line })` révèle et sélectionne la
  ligne dans CodeMirror). `pendingFile`/`pendingGitAction` sont consommés par
  `StudioView` après chargement du dossier courant.
- Recherche de la barre latérale : filtres période/session persistés dans
  `localStorage` (`glm.sidebar.searchRange`, `glm.sidebar.searchCurrentSession`),
  raccourci global `Ctrl+Shift+S` (`glm:focus-search`).

## 2.31.0 — Missions 4.0 (critique du plan, revue de diff, reprise ciblée)

- `fleet_planner::PlanCritique`, `parse_plan_critique` et
  `critique_plan_with_provider` évaluent le plan avant exécution ;
  `missions::plan_for_mission_with_critique` applique la critique en fail-open,
  re-planifie une seule fois en cas de rejet (`verdict == reject`) et respecte
  l'interrupteur `missions.planCritique` (défaut activé). La critique est
  persistée dans `MissionState::plan_critique` et exposée par `MissionDetail`.
- `mission_runtime::run_verification` lance la revue de diff pré-merge
  (`missions.diffReview`, défaut activé) via `sample_merge_review` et stocke
  `MergeReview` dans `MissionState::review` avec un événement dédié ;
  `review_mission_diff` relance la revue à la demande.
- `resume_failed` remet en file uniquement les tâches en échec/annulées, retire
  les tâches `__verification__`, réinitialise le statut et poursuit le DAG sans
  ré-exécuter les tâches réussies (commande `mission_resume`).
- UI Missions : graphe DAG SVG des dépendances (`MissionDag`), bascule diff
  unifié/côte à côte (`parseUnifiedDiff`/`sideBySideRows`), critique du plan,
  constats de revue et boutons Reprendre / Relancer la revue.

## 2.31.0 — Automatisations 2.0 et webhook local

- `TriggerSpec::Mission { status }` (statuts `done`/`failed`/`canceled`/`any`)
  et `TriggerSpec::Webhook` ; `notify_mission_finished` appelé en fin de mission
  par `finish_mission` avec un contexte de déclencheur injecté dans le prompt.
- Action `mission` (`execute_mission_action`) : `action_kind`/`action_config`
  stockent dépôt, objectif, critères d'acceptation, commande de vérification et
  budget ; la mission créée réutilise le moteur interne.
- Serveur webhook local axum lié à `glm_server::BIND_ADDR` (`127.0.0.1`) sur
  `automations.webhookPort` (défaut 38761), route `POST /webhook/{id}` ; jeton
  aléatoire stocké dans le Secret Service (`webhook/<id>`), vérifié en temps
  constant via `X-GLM-Token` ou `Authorization: Bearer`, rotation/révocation
  par `automation_webhook_token_reset`/`_clear` et URL via
  `automation_webhook_info`.
- UI Automatisations : déclencheurs `mission`/`webhook`, sélection d'action
  `prompt`/`mission` et champs de configuration de mission, affichage de l'URL
  et du jeton webhook.

## 2.31.0 — API headless à portées et endpoints étendus

- `ServerConfig::scoped_tokens` (`ScopedToken { token, scopes }`), validation
  `parse_scoped_token` (`read`, `write`, `missions`), `require_scope` par route,
  suivi `TokenUsage` par jeton (`/v1/usage` sans exposer les secrets). Les
  jetons classiques `--token` conservent tous les droits.
- Routes ajoutées : `GET /v1/code/search`, `GET /v1/rag/search`,
  `GET|POST /v1/missions`, `GET /v1/automations`,
  `POST /v1/automations/{id}/run`, `GET /v1/usage` ; le trait `Backend`
  (`DesktopBackend` côté Tauri, backend SQLite côté `glm serve`) les implémente.
- `glm serve` accepte `--scoped-token <portées>:<jeton>` et
  `GLM_SERVER_SCOPED_TOKENS`.

## 2.31.0 — Outils agents, références et RAG code

- `tools/git.rs` : `git_commit`, `git_branch` (lister/créer/changer) et
  `git_stash` (lister/pousser/appliquer/retirer) via `Command::new("git")`
  sans shell, validations de noms de branche et de chemins.
- `tools/patch.rs` : parseur/applicateur de diff unifié multi-fichiers
  (`add`/`modify`/`delete`), `--dry-run`, contrôle des chemins et rollback en
  cas d'échec de l'application ; outil `apply_patch` soumis à approbation.
- `tools/test_runner.rs` : détection de la commande de test (Cargo, `go test`,
  `package.json`, `pytest`) et parsing des compteurs (Rust, Node/Vitest, Go,
  pytest) ; outil `run_tests` soumis à approbation et à la politique shell.
- Schéma **v40** : table `code_references` (racine, fichier, langue, nom,
  conteneur, ligne) + index, colonnes `automations.action_kind`/`action_config`
  ; `replace_code_file` remplace les références et `code_references_for_symbol`
  alimente `code_search relation=references`. Les docstrings (`code_symbols.doc`)
  sont incluses dans les embeddings. Une réindexation unique est forcée pour
  les dépôts antérieurs au schéma v40 (absence de références).
- Chunks RAG de code : chaque section indique `ligne X` / `lignes X-Y`.
- Recherche de messages : `search_messages_scoped`/`search_messages_hybrid_scoped`
  filtrent par `session_id`, `since_ms` et `until_ms` (période 7/30 jours et
  session active dans la barre latérale).

## 2.31.0 — Rotation age, plugins UI v1 et palette

- `backups::reencrypt_bundle` (commande `backup_reencrypt`),
  `vault::reencrypt_vault`/`reencrypt_local_vault` (commandes
  `vault_reencrypt`/`vault_local_reencrypt`) rechiffrent vers une nouvelle
  phrase secrète ou les destinataires age configurés sans altérer les données ;
  section « Rotation de clé age » dans Réglages → Données.
- API plugins UI v1 : `window.glmPlugin = { version, storage, invoke }` dans
  l'iframe sandbox ; `storage.get/set/remove` namespacé
  `glm-plugin-storage:<plugin>:<clé>` (clé validée, valeur ≤ 10 000 caractères,
  permission `storage`), permissions `commands:<nom>` validées côté
  `glm-plugins` et `pluginSandbox.ts` (commandes `plugin_*` non délégables).
- Palette Ctrl+K : groupes `symbols` (recherche de symboles indexés via
  `db.code_search_symbols`) et `git` (actions statiques vers le Studio), portés
  à 11 groupes et masqués en mode Essentiel.

## 2.30.0 — Outils Git en lecture seule

- `tools/git.rs` : `git_status`, `git_diff`, `git_log` avec `Command::new("git")`
  sans shell (`--no-pager`, `-C`, `core.quotepath=false`,
  `core.fsmonitor=false`, `color.ui=false`, `log.showSignature=false`),
  `GIT_OPTIONAL_LOCKS=0`. `validate_git_ref` refuse les références commençant
  par `-` ou contenant espaces/contrôles ; diff avec `--no-color --no-ext-diff
  --no-textconv` et `--` avant le chemin ; sorties tronquées (lignes puis
  caractères). Outils dans `CORE_TOOLS`, `parallel_safe` et le registre
  (`requires_approval: false`).

## 2.30.0 — Code/RAG 3.1

- `Db::code_files_matching(root, query, limit)` (recherche par chemin exact,
  suffixe ou fragment, échappement LIKE), `code_file_symbols`,
  `code_file_imports`, `code_file_calls`.
- `format_symbol_snippet` (lecture bornée du fichier source, chemins relatifs
  sûrs, fences `~~~`, max 3 symboles × `max_lines` 5–120) et
  `format_file_outline` (symboles/imports/appels d'un fichier) exposés par
  `code_search relation=snippet|file` avec le paramètre `max_lines`.

## 2.30.0 — age multi-destinataires

- `parse_age_recipients(raw)` découpe virgules/points-virgules/espaces,
  déduplique et valide chaque clé `age1…` ; `encrypt_age_file_to_recipients`
  chiffre pour tous les destinataires via `age::Encryptor::with_recipients`.
- `write_bundle_for_recipient`, `resolve_auto_recipient`, les sauvegardes
  automatiques, `publish_sync_snapshot` et `write_vault_with_entries`
  utilisent cette liste ; chaque clé privée correspondante peut déchiffrer.
