# Décisions techniques

Chaque décision non imposée par le cahier des charges est consignée ici (§17.3).

## D001 — Vite 6 épinglé

Le cahier des charges impose **Vite 6**. Le registre propose des versions plus
récentes ; nous restons sur `vite@^6` + `@vitejs/plugin-react@^4`, combinaison
testée et compatible Node 22+. À réévaluer si Vite 6 n'est plus maintenu.

## D002 — Gestionnaire de paquets : pnpm + workspaces

Monorepo pnpm (`apps/*`, `packages/*`). Avantages : installation rapide, liens
workspace natifs, lockfile unique. `onlyBuiltDependencies: [esbuild]` est déclaré
explicitement (pnpm 10+ bloque les scripts postinstall par défaut).

## D003 — Tokens CSS dans `@glm/ui`, pas de composants partagés pour l'instant

M0 ne partage que les tokens (`@glm/ui/tokens.css`). Les composants du shell
vivent dans `apps/desktop/src/components` pour éviter une couche d'abstraction
prématurée. Ils migreront vers `packages/ui` quand un second consommateur
apparaîtra (M5 : panneau d'administration, docs).

## D004 — i18n maison, sans dépendance

Un dictionnaire typé (`MessageKey`) suffit pour fr/en : ~1 580 clés par langue
(parité fr/en vérifiée par `i18n/index.test.ts`), interpolation simple, aucune
dépendance runtime. `react-i18next` sera introduit seulement si les besoins
(pluriels complexes, formats) le justifient.

## D005 — TypeScript 7 (compilateur natif)

Installé par défaut par le registre au moment du build. Le typecheck strict passe
sans configuration particulière. Si un outil de l'écosystème s'avère incompatible,
retour à TypeScript 5.x documenté ici.

## D006 — Identifiant et répertoires

- Identifiant Tauri : `io.github.actionazero.GlmDesktop` (identifiant de
  projet GitHub, sans preuve de propriété d'un domaine `glm.com`).
- Binaire : `glm-desktop`.
- Données : `~/.local/share/glm-desktop/` (respect de `XDG_DATA_HOME`).
- Préférences UI : `localStorage` (thème, langue, barre latérale) — migrera vers
  la base SQLite quand les réglages seront persistés côté backend (M1).

## D007 — Icônes générées localement

Aucune marque ni asset tiers. L'icône est dessinée par un script (blob dégradé,
yeux, sourire) puis déclinée par `tauri icon`. Les variantes Android/iOS/Windows
sont supprimées : la cible est Linux.

## D008 — `GDK_BACKEND` non imposé

Le backend Wayland est sélectionné seulement si `WAYLAND_DISPLAY` existe et que
l'utilisateur n'a pas fixé `GDK_BACKEND`. On ne casse donc pas une session X11 ou
un choix explicite.

## D009 — M0 sans données factices

Le shell n'affiche ni sessions ni messages inventés : uniquement des états vides
soignés (Dot animé + phrase + CTA). Les vraies données arrivent avec SQLite (M1).
Le composer est honnête : envoyer affiche que le streaming arrive au jalon M1.

## D010 — Rust stable 1.100+

`rust-toolchain.toml` fixe `stable` + `clippy` + `rustfmt`. Le projet compile avec
Rust 1.100 (novembre 2026). `rust-version = 1.77` est le plancher déclaré par le
workspace (minimum Tauri 2).

## D011 — CLI Tauri via pnpm, pas `cargo install tauri-cli`

Le cahier des charges mentionne `cargo tauri dev/build`. Nous utilisons le paquet
`@tauri-apps/cli` (binaire précompilé, installé par pnpm) : mêmes commandes, sans
45 minutes de compilation de `cargo-tauri`. Équivalences :

| Cahier des charges | Ici |
|---|---|
| `cargo tauri dev` | `pnpm tauri dev` |
| `cargo tauri build` | `pnpm tauri build` |

`cargo tauri` reste possible si `cargo install tauri-cli --version "^2"` est fait.


## D012 — Streaming lancé depuis un contexte runtime Tauri

`OllamaClient::spawn_chat` utilise `tokio::spawn`. Appelé depuis une commande
Tauri synchrone (thread principal, hors runtime), il panique et fait tomber le
processus. La tâche de génération est donc créée par `tauri::async_runtime::spawn`,
et le client est instancié **à l'intérieur** de cette tâche. Test live :
`cargo test -p glm-llm -- --ignored` (nécessite Ollama).

## D013 — SQLite : rusqlite `bundled`, une connexion derrière un Mutex

`rusqlite` avec SQLite embarqué évite toute dépendance de version système.
Une seule `Connection` protégée par `Mutex` suffit (écritures rapides, WAL) et
simplifie les garanties d'ordre. Les migrations sont versionnées par
`PRAGMA user_version`. Les messages utilisent un `seq` croissant par session,
ce qui rend la troncature (régénération/édition) triviale.

## D014 — Markdown : shiki et mermaid en imports dynamiques

`shiki` et `mermaid` pèsent plusieurs centaines de kilo-octets. Ils sont chargés
à la demande (premier bloc de code / premier diagramme) et le highlighter est
partagé entre blocs. Le bundle initial reste à ~230 kB gzip ; le budget global
(≤ 3 Mo gz) est respecté, chunks paresseux compris.

## D015 — Buffer de tokens à une frame

Les deltas de tokens arrivent plusieurs dizaines de fois par seconde. Ils sont
accumulés puis appliqués une fois par `requestAnimationFrame`, et immédiatement
vidés sur `done`/`error`. Le flux est append-only : seuls le bloc en streaming et
l'auto-scroll réagissent, les messages terminés sont mémoïsés (`React.memo`).

## D016 — Liste virtualisée (résolue au M8)

Reportée au M2 puis au M8 car la hauteur variable compliquait l'auto-scroll.
Solution retenue : `@tanstack/react-virtual` avec `measureElement`, overscan de
6 lignes et estimation haute des hauteurs (sous-estimer ouvrait les longues
sessions au milieu). Sur 500 messages, 13 à 16 lignes sont montées et la
session s'ouvre sur le dernier message après calibration (≈ 2,5 s).

## D017 — Export : dialogue système + écriture côté Rust

Le plugin `tauri-plugin-dialog` ouvre le sélecteur de fichier natif ; le contenu
est généré et écrit par Rust (`export_session`), jamais par la webview. Markdown
et HTML (contenu échappé) sont produits à partir des messages persistés.

## D018 — Les bots vivent en base, les présets sont seedés

Une table `bots` (persona, seed d'avatar, modèle, outils, skills, périmètre
mémoire) remplace le simple identifiant `dot_id`. Les trois présets sont insérés
de façon idempotente à l'ouverture de la base (`INSERT OR IGNORE`), ce qui
préserve les personnalisations et permet d'en ajouter sans migration. Un bot
prédéfini ne peut pas être supprimé ; les sessions d'un bot supprimé sont
réattribuées à GLM.

## D019 — FTS5 pour la mémoire et l'historique

SQLite embarqué (rusqlite `bundled`) inclut FTS5. Deux index à contenu externe
(`messages_fts`, `memories_fts`) sont maintenus par triggers et tolèrent les
accents (`unicode61 remove_diacritics 2`). La migration v2 rétro-indexe les
messages existants. Les requêtes utilisateur sont transformées en mots-clés
cités reliés par OR : aucune syntaxe FTS5 arbitraire n'est exécutée.

## D020 — RAG maintenant, tool-calling au M3

Les mémoires pertinentes (5 max, globales + bot) sont ajoutées au system prompt
à chaque envoi. Le tool-calling (le modèle appelle un outil) n'est pas encore
activé : `glm-tools` fournit les primitives sandboxées, mais le registre commun
outils/MCP arrive au M3. Éviter deux implémentations concurrentes.

## D021 — Budget VRAM estimé, jamais bloquant

`hardware_info` interroge `nvidia-smi` (VRAM totale/libre) et `/proc/meminfo`.
L'estimation d'un modèle = taille du fichier + 800 Mio de marge. Un dépassement
affiche un avertissement mais ne bloque pas la sélection : l'utilisateur reste
maître, et Ollama peut charger sur CPU. Un seul modèle à la fois est recommandé
par `OLLAMA_MAX_LOADED_MODELS=1`.

## D022 — Outils confinés par résolution lexicale + canonicalisation

`glm-tools` refuse `..`, les chemins absolus hors du répertoire personnel et les
liens symboliques qui en sortent. Le shell sandboxé utilise `bwrap --unshare-all`
(sans réseau sauf demande explicite), monte le répertoire personnel en lecture-
écriture et le système en lecture seule, et exige une approbation explicite.

## D023 — Client MCP maison plutôt que `rmcp`

Le cahier des charges cite `rmcp`. Nous implémentons un client stdio minimal
(JSON-RPC 2.0, corrélation par id, timeout 30 s) : ~250 lignes testées, aucune
surface d'API instable, et le serveur intégré partage les mêmes types. `rmcp`
pourra remplacer cette couche si le transport HTTP/streamable devient
nécessaire ; le contrat interne (`connect`, `list_tools`, `call_tool`) ne bouge
pas. Transport HTTP non implémenté en M3.

## D024 — Appel MCP explicite avec confirmation

M3 fournit l'inventaire et l'appel manuel des outils, chaque appel passant par
une modale de confirmation (arguments JSON visibles, avertissement). Le
tool-calling automatique — le modèle choisit un outil, GLM demande confirmation,
puis poursuit la génération — partage le registre d'outils et arrive avec la
flotte d'agents (M4), pour ne pas implémenter deux boucles concurrentes.

## D025 — Recherche web : SearXNG d'abord

SearXNG local (`http://127.0.0.1:8888`, JSON activé) est essayé en premier :
aucune clé, aucune fuite. Sinon `GLM_TAVILY_API_KEY` puis `GLM_BRAVE_API_KEY`
sont utilisés (opt-in explicite par variable d'environnement). Sans l'un des
trois, l'erreur explique quoi configurer. La lecture de page extrait le texte
d'`article`/`main` (titres, paragraphes, listes) et le tronque à 20 000 car.

## D026 — Pièces jointes : extraction locale, pas de cloud

PDF (`pdf-extract`), DOCX/PPTX (XML OOXML via `zip` + `quick-xml`), XLSX
(`calamine`), texte/code en lecture directe. Les fichiers sont lus localement,
découpés en extraits de 1 200 caractères et indexés en FTS5 ; le prompt reçoit
les extraits pertinents avec le nom du fichier entre crochets. Les images sont
acceptées mais leur contenu n'est pas analysé avant M5 (vision).

## D027 — Worktrees sous le répertoire de données

Chaque exécution reçoit `~/.local/share/glm-desktop/worktrees/<run-id>` et une
branche `glm/<8 premiers caractères>`. Le dépôt principal n'est jamais modifié :
les diffs sont calculés dans le worktree (`git add -A`, `git diff --cached HEAD`)
et le worktree est supprimé avec sa branche à la suppression de l'exécution. Les
processus sont tués à la fermeture de la fenêtre (`cancel_all`).

## D028 — Flags headless : OpenCode vérifié, les autres best-effort

Seul OpenCode 2.5.1 est installé sur la machine cible : les flags
`run --format json --auto --archived` sont testés de bout en bout. Les commandes
Claude Code, Codex et Gemini suivent leur documentation actuelle mais n'ont pas
pu être validées ici ; `docs/ADAPTERS.md` liste ce qui doit être revérifié. Les
adaptateurs échouent proprement si le binaire est absent.

## D029 — La flotte exécute une mission, pas une décomposition automatique

M4 lance la mission saisie par l'utilisateur sur k agents, chacun dans son
worktree. La décomposition par GLM (superviseur) et le tool-calling pendant la
génération arrivent après le socle de la flotte : la valeur d'acceptation
(parallélisme, isolation, diffs) ne dépend pas du modèle.

## D030 — Artifacts dans une iframe sandboxée

Les blocs ```html/svg/mermaid/chart sont extraits des réponses et rendus dans une
iframe `srcdoc` avec `sandbox="allow-scripts"` (origine unique, pas d'accès au
parent). Le réseau reste bloqué par la CSP. `mermaid` est rendu hors iframe par
le composant existant ; `chart` utilise Chart.js chargé à la demande dans le
panneau (JSON uniquement, aucune fonction exécutée). La CSP autorise les scripts
inline pour que les artifacts interactifs fonctionnent ; le contenu du modèle
n'est jamais injecté dans le document principal.

## D031 — Vision locale + OCR de secours

Les images sont stockées sous `~/.local/share/glm-desktop/attachments/` et
envoyées en base64 dans le dernier message utilisateur (4 images max, 10 Mio
chacune) à un modèle compatible (testé : `qwen2.5vl:3b`, installé avec l'accord
de l'utilisateur). Tesseract extrait aussi le texte à l'ingestion : sans modèle
vision, le prompt contient au moins l'OCR. Une image jointe bascule
automatiquement le modèle sélectionné vers un modèle « vl/vision » disponible.

## D032 — Voix : adaptateurs, aucun modèle embarqué

La dictée utilise `pw-record` puis `whisper-cli` (`GLM_WHISPER_MODEL`) ou une
commande libre (`GLM_STT_COMMAND` avec `{input}`). La synthèse utilise `piper`
(`GLM_PIPER_VOICE`) et `aplay`. Les binaires sont détectés à l'exécution et les
boutons sont désactivés avec une explication si absents ; rien n'est téléchargé
automatiquement.

## D033 — Un modèle vision plus lent mais local

`qwen2.5vl:3b` (3,2 Go) tient dans 6 Go de VRAM et reste local. Il est plus lent
qu'un 1,5B (charge et génération) ; l'interface bascule dessus uniquement pour
les images, le reste du chat garde le modèle choisi.

## D034 — PKGBUILD depuis le checkout

Le PKGBUILD se construit depuis l'arbre du dépôt (`$startdir`) : adapté à
Omarchy et à une installation locale reproductible, sans dépendre d'un dépôt
distant. `makepkg -si` construit l'application release, la CLI `glm`, et
installe desktop/icônes/licence/docs. AppImage reste produit par
`pnpm tauri build` pour les distributions non-Arch.

## D035 — Mesure de démarrage instrumentée

Le backend logue `GLM_STARTUP_MS=<ms>` au premier `app_info` (chargement de
l'UI). Cela permet de mesurer le vrai démarrage (process → interface prête) sans
chronomètre externe. Les vues secondaires sont chargées à la demande et
`nvidia-smi` n'est plus appelé au démarrage.

## D036 — Un trait Provider, quatre protocoles

`glm_llm::provider::Provider` expose `list_models`, `chat` (stream) et
`test_connection`. Ollama est encapsulé sans régression ; OpenAI-compatible
couvre OpenAI, Mistral, xAI, Groq, DeepSeek, OpenRouter, Together, LM Studio,
vLLM et les gateways maison. Anthropic et Google ont leur propre code SSE.
Les flags/URLs restent éditables et sont à revérifier à chaque évolution d'API.

## D037 — Clés dans le Secret Service, jamais en SQLite

Les clés sont écrites/lues via `secret-tool` (service `glm-desktop`). L'UI ne
reçoit qu'un aperçu masqué. Aucun fallback en clair : si le daemon est absent,
l'enregistrement échoue. Les presets du catalogue utilisent des identifiants
stables pour réutiliser une clé déjà enregistrée.

## D038 — Coûts et budget

Les métadonnées OpenRouter fournissent les prix réels ; les autres providers
utilisent un catalogue d'estimations. Le coût est calculé dans le backend à
partir des tokens du `Done` et des prix transmis par l'UI, puis persisté sur le
message. Le plafond quotidien (USD) est vérifié avant chaque envoi
(chat, régénération, édition, reprise, flotte et sous-agents) ; il agrège
chat + flotte + sous-agents, alerte à 80 % et bloque à 100 %. Un plafond
actif à 0 $ bloque tous les envois ; seul l'interrupteur
`providers.budgetDailyEnabled` désactive le plafond (dépenses illimitées,
coûts toujours suivis). Si l'UI ne fournit pas de prix, le backend se replie
sur le catalogue indicatif du modèle pour ne jamais laisser `cost_usd` nul.

## D039 — Réglages génériques en clé/valeur

Les préférences sont stockées dans `settings(key, value)` avec des préfixes
(`general.`, `appearance.`, `providers.`, …). L'UI applique les changements en
live (zoom, densité, animations, Entrée) et les recharge au démarrage. Les
secrets d'intégration (Tavily/Brave) ne passent jamais par cette table.

## D040 — Limites assumées du M7

Anthropic/Google sont implémentés mais non testés faute de clés. La
personnalisation des raccourcis, l'import JSON, l'audit des outils et la
vérification de mise à jour restent à compléter (M8/M9) ; aucun bouton factice
n'est affiché pour ces éléments.

## D041 — Boucle d'outils bornée, approbations explicites

Le registre d'outils est commun aux quatre protocoles et aux serveurs MCP. La
boucle est bornée (8 itérations à l'origine ; aujourd'hui 5, 15 ou 50 selon
l'effort, voir D052) ; chaque appel destructif (shell, web, écriture, MCP) passe
par `chat://approval` et un `oneshot` côté backend, avec refus par défaut au bout
de 300 s. Les appels exécutés sont persistés (`tool_calls`) et affichés dans un
accordéon par message. Aucun outil « silencieux ».

## D042 — MCP HTTP streamable avec délai réglable

Le transport HTTP (POST JSON-RPC, session id, SSE) est ajouté à côté de stdio.
Le délai est un réglage (`integrations.mcpTimeoutSec`) appliqué au client
`reqwest` et au flux SSE. Les serveurs MCP restent approuvés à l'appel.

## D043 — Merge de flotte derrière approbation

La flotte ne modifie jamais la branche courante. Les diffs sont appliqués dans
un worktree `glm/integration-*` ; les conflits et les tests sont montrés avant
toute écriture définitive. `apply_fleet_merge` refuse en cas de conflit ou
d'échec de tests, et un rapport de mission est produit pour la trace.

## D044 — Notifications opt-in

`notify-send` n'est appelé que si `notifications.enabled=true`, à la fin d'une
réponse et d'une mission d'agent. Le daemon d'Omarchy (Quickshell) applique ses
propres règles (mode silencieux en plein écran).

## D045 — Exports PNG/PDF locaux

Les exports passent par Chrome/Chromium headless déjà installé, sur un HTML
généré côté Rust et supprimé après usage. Pas de dépendance JavaScript
supplémentaire ni de service distant. Si Chrome est absent, la commande renvoie
une erreur explicite.

## D046 — Gemini images via Imagen `:predict`

L'API Generative Language expose la génération d'images par les modèles Imagen
(`POST /v1beta/models/<modèle>:predict`, `predictions[].bytesBase64Encoded`).
Le provider « gemini » utilise ce chemin avec `imagen-3.0-generate-002` par
défaut. Aucun emplacement factice n'est affiché : sans clé Google ou sans accès
Imagen, la commande échoue avec le message renvoyé par l'API.

## D047 — Génération cloud strictement opt-in

`images.cloudEnabled` est désactivé par défaut et le cloud global
(`providers.cloudEnabled`) reste respecté. La clé vient du provider existant
(Secret Service), jamais de SQLite. Chaque appel d'outil cloud demande une
approbation ; l'outil `generate_image` est volontairement dans la liste noire
par défaut des auto-approbations (« Toujours autoriser » indisponible), pour
conserver un consentement par génération payante.

## D048 — Galerie en métadonnées SQLite, PNG sur disque

La migration v16 ne stocke que les métadonnées de la galerie ; les PNG restent
dans `~/.local/share/glm-desktop/images/` avec un nom horodaté et une empreinte
SHA-256. Les miniatures passent par le protocole `asset:` (feature
`protocol-asset`) limité à ce dossier, plutôt que par des data URLs qui
chargeraient tous les fichiers en mémoire. Le résultat de `generate_image`
n'est pas rattaché automatiquement au composer pour éviter de ré-envoyer un PNG
généré à chaque message ; l'envoi se fait depuis la Galerie.

## D050 — Outils web natifs DeepSeek Search/Fetch et pont OpenCode

La logique web vit dans `glm-tools::web` et est partagée par l'application
(registre d'outils + commandes Tauri `web_search`/`web_fetch`) et le serveur
MCP intégré (`glm-desktop --mcp`). DeepSeek Search/Fetch est prioritaire quand
la clé `deepseek` est dans le Secret Service ; SearXNG/Tavily/Brave et
l'extraction locale restent des replis. `web_search` est SAFE et sans
approbation ; `web_fetch` (et l'alias déprécié `fetch_url`) reste `outbound`
dans la liste noire par défaut et exige une approbation réseau. La lecture
directe applique un anti-SSRF strict (IP locales/privées, résolution DNS,
redirections revalidées, HTTPS → HTTP refusé) et une troncature en caractères
(`integrations.webFetchMaxChars`). `glm-server` reste strictement pass-through
(allowlist d'exposition, jamais d'exécution). OpenCode reçoit les outils via
`OPENCODE_CONFIG_CONTENT` généré par `glm-agents` et pointant vers
`glm-desktop --mcp` ; aucun fichier n'est ajouté au dépôt de l'utilisateur.

## D049 — OCR avec repli de langues

Tesseract est invoqué avec les langues demandées (`fra+eng` par défaut), mais
seules celles installées sont conservées (`tesseract --list-langs`). Sans
`tesseract-data-fra`, l'OCR continue en `eng` au lieu d'échouer. Un PDF sans
couche texte est rendu page par page (`pdftoppm`/`pdftocairo`, 200 dpi) puis
OCRisé ; si poppler est absent, l'ingestion renvoie une erreur explicite au lieu
d'indexer un document vide.


## D051 — Adaptation BigLinux / KDE Plasma

Le support d'Omarchy/Hyprland ne doit pas casser sur BigLinux/KDE Plasma.
`glm-core::platform` détecte le bureau (`XDG_CURRENT_DESKTOP`,
`KDE_FULL_SESSION`, `HYPRLAND_INSTANCE_SIGNATURE`) et la distribution
(`/etc/os-release`). Le backend conserve Wayland natif et l'identifiant
`glm-desktop` (aligné sur le `.desktop`, donc icône et nom corrects dans KWin).
Pour les captures, `screenshot_tool()` choisit `spectacle -b -n -f -o` sous
KDE Plasma et `grim` sous Hyprland/wlroots ; `glm doctor` vérifie l'outil du
bureau courant et affiche `BigLinux · Wayland (KDE Plasma)`. KWin
n'implémentant pas les protocoles wlroots, `wtype` et `wlrctl` renvoient un
message explicite sous KDE Plasma au lieu d'échouer silencieusement. La
documentation dédiée est dans `docs/BIGLINUX.md`.

## D052 — Lots de lectures sans état exécutés en parallèle

Le chat principal et les sous-agents partagent désormais la même décision
d'approbation (`tools::approval_required`), qui conserve la priorité de la
classification SAFE/WRITE/DESTRUCTIVE sur le drapeau générique de l'outil. Un
lot de plusieurs appels n'est exécuté en parallèle que s'il ne contient que des
lectures sans état (`read_file`, listages, recherche, RAG, `web_search`, statut
de tâche ou de sous-agent), sans approbation ni liste noire. Le lot passe par
`JoinSet`, les résultats sont réassemblés dans l'ordre des appels et tout lot
mixte, stateful ou soumis à approbation reste séquentiel. Le budget d'itérations
et les budgets de tokens ne changent pas ; le parallélisme ne réduit que la
latence des lectures indépendantes.

## D053 — Budget d'historique adaptatif au modèle

Le budget d'historique ne reste plus fixe à 6 000 tokens/40 messages lorsque la
fenêtre du modèle ciblé est connue. L'UI transmet `contextLength` du modèle
effectivement sélectionné (bot compris) à `send_message`, `regenerate`,
`resume_generation` et `edit_message`. `PromptBudget::for_context_window`
réserve 24 000 tokens au prompt système, aux définitions d'outils et à la
génération, puis alloue le reste à l'historique, plafonné à 32 000 tokens (128
messages au maximum avec le ratio retenu), avec un plancher de 2 000 tokens. Pour
Ollama, la fenêtre native annoncée par le modèle est plafonnée par le `num_ctx`
configuré (32 768 par défaut) et les autres providers locaux sont plafonnés à
32 768 ; sans information de fenêtre, le comportement historique 6 000/40 est
conservé. Aucun schéma SQLite ni réglage n'est ajouté.

## D054 — Planificateur DAG et vérification explicite dans le chat

Le chat principal expose deux outils du cycle de mission :
`plan_mission` réutilise le planificateur DAG de la flotte avec les rôles de
sous-agents disponibles (`subagent_templates`, repli sur les presets), sans
exécuter le plan lui-même. Le modèle exécute les tâches avec
`spawn_subagent(template = agent_id)` et `wait_subagent`, puis appelle
`verify_mission`. Le vérificateur est un appel LLM séparé, sur les rapports et
diffs des sous-agents, un éventuel diff de worktree et des notes de tests. Les
preuves sont enveloppées comme contenu non fiable et le verdict est fail-closed :
un constat bloquant ou un élément manquant force l'échec. Les outils de mission
sont retirés des sous-agents pour éviter la récursion et masqués en effort
faible. Aucun nouveau schéma SQLite ; l'exécution reste celle du chat et des
sous-agents existants.

## D055 — Scheduler de missions internes persistant

`run_mission` transforme le plan DAG en exécution suivie par le backend :
planification, worktree d'intégration, un worktree par tâche créé depuis le
HEAD de la branche d'intégration, intégration `git apply --3way` avec commit
marqué par mission/tâche, puis vérification. L'état JSON est conservé dans la
table `missions` (schéma v33, incluse dans les sauvegardes) et sauvegardé à
chaque transition.

Les tâches s'exécutent séquentiellement dans l'ordre topologique ; les
dépendances sont donc naturellement intégrées dans le worktree suivant. Un
crash est repris au démarrage : `MissionManager::restore` recharge les missions
actives, `resume_pending` relance le scheduler, et les sous-agents interrompus
sont repris dans leur worktree avec `resume_task_text` (deux essais). Les
marqueurs de commit rendent l'intégration idempotente. La cible
provider/modèle du lancement est persistée et réutilisée par les sous-agents et
le vérificateur après redémarrage, sauf cible explicite d'un rôle.

La vérification déterministe exécute `verify_command` ou le réglage
`fleet.testCommand` dans le worktree d'intégration. Un échec force le verdict
FAIL sans appel LLM ; sinon le vérificateur fail-closed reçoit les rapports, le
diff consolidé et la sortie des tests. `mission_status`, `wait_mission` et
`list_missions` suivent les missions ; la branche d'intégration n'est jamais
fusionnée automatiquement. Les outils de mission restent masqués aux
sous-agents et en effort faible. Limite assumée : pas de parallélisme
intra-mission dans cette version.

## D056 — Vue Missions, replanification et coûts orchestrés

La vue Missions est adossée à `mission_summary`/`mission_detail` et à deux
commandes Tauri en lecture seule. Elle montre les tâches, timestamps, coût et
jetons, worktree/branche, vérification déterministe, relecture LLM et rapport.
La replanification est limitée à un appel par mission ; elle refuse les échecs
dus à un refus d'approbation, remplace les tâches échouées/en attente et
enveloppe le contexte d'échec comme contenu non fiable. Le schéma v34 ajoute
`orchestration_calls` : un provider métré enveloppe les appels de
planification, vérification, replan, revue de merge, résumé, extraction,
reformulation d'image, automatisation, serveur local et vision. Les coûts par
mission deviennent observables et sont inclus dans les sauvegardes. Le
vérificateur traite la preuve déterministe comme autorité pour les critères
qu'elle couvre et ne bloque pas pour un diff complet ou des logs exhaustifs
qui ne sont pas demandés lorsque les preuves disponibles suffisent.

## D057 — Routage d'outils par socle et découverte lexicale

Un filtrage silencieux par mots-clés avait masqué des capacités essentielles.
Le socle est donc toujours exposé (fichiers, shell, web, RAG, mémoire,
sous-agents, missions, worktrees, ArtCraft) et le modèle charge le reste via
`search_tools`. La recherche reste lexicale (nom, description, synonyms) et
retourne les schémas ; les outils trouvés sont ajoutés aux tours suivants. Le
registre reste la source unique d'exécution, d'approbation et de filtrage par
rôle. `agent.toolRouting` et `GLM_DISABLE_TOOL_ROUTER` permettent de revenir
au catalogue complet ; `search_tools` est retiré des sous-agents pour éviter
un contournement d'allowlist.

## D058 — Preuve déterministe obligatoire et diffs propres

Une mission qui modifie des fichiers doit fournir `verify_command` (ou
`fleet.testCommand`) avant de démarrer : sans preuve reproductible, le moteur
refuse l'exécution. Le rapport de test expose le code de sortie, utilisé dans
les preuves, le rapport et les fusions. Les diffs de sous-agents excluent les
caches reconstruisibles (`__pycache__`, `node_modules`, `target`, `dist`…) :
les binaires tronqués rendaient `git apply` inutilisable et polluaient
l'intégration. Le même filtrage est appliqué au diff complet recomposé par le
scheduler avant l'intégration. Les tests/checkers des fixtures de benchmark
restent protégés et une modification est un échec mesuré.

## D059 — Computer Use KDE via ydotool

KWin n'expose pas les protocoles wlroots de `wtype` et `wlrctl`. Sous KDE
Plasma, le clavier et le pointeur passent donc par `ydotool`/`ydotoold`, avec
des messages explicites si le paquet, le daemon ou `/dev/uinput` manquent.
`press_key` ajoute les combinaisons (`ctrl+l`, `ctrl+shift+t`, `f5`…). La
détection reste par bureau, la validation d'environnement est pure et testable,
et `glm doctor` signale les binaires manquants. L'application ne modifie pas
elle-même les groupes utilisateurs ni les règles udev.

## D060 — Benchmark agentique

Le benchmark est un binaire séparé (`--features benchmark`) qui appelle le vrai
scheduler de missions, le vrai planificateur et les vrais sous-agents sur cinq
dépôts fixtures. La base utilisateur est copiée en lecture seule, `XDG_DATA_HOME`
est redirigé et les approbations sont accordées puis comptées : la mesure ne
bloque pas et ne pollue pas les données réelles. Le succès exige la
vérification déterministe et l'absence de modification des tests/checkers
protégés. Le rapport JSON contient succès, durée, coût, jetons, replans,
approbations et mission associée. Limites : fixtures courtes, recherche web
dépendante du réseau et variance normale des modèles.

## D061 — Retrait de YouTube/Studio vidéo et d'ArtCraft

Les capacités YouTube et Studio vidéo introduites en 2.14.0 et l'intégration
ArtCraft réintroduite en 2.16.8 sont retirées pour resserrer le produit autour
du chat, des agents, des missions, du Studio Git et des plugins. Le Studio
Git/fichiers (M12) est conservé : il n'a aucun lien avec l'API YouTube. Les
presets d'images de la galerie restent disponibles, y compris les formats
YouTube, car ils ne dépendent pas de l'intégration YouTube.

Sont supprimés : crates `glm-youtube`/`glm-studio`, commandes CLI et serveurs
MCP dédiés, compétences `youtube-manager`, `video-producer` et
`artcraft-suite`, bridge et outils ArtCraft, tables `youtube_*`/`studio_*`,
serveurs MCP par défaut, réglages associés et dépendances système
`ffmpeg`/`librsvg`. La migration SQLite v35 nettoie la base ; les copies non
modifiées des compétences retirées sont supprimées, les personnalisées
conservées. Les jetons OAuth YouTube résiduels sont effacés du Secret Service
au démarrage. Les fichiers `ArtCraftAgents/` du dossier de travail et les
binaires de la suite ArtCraft ne sont pas supprimés automatiquement.

## D062 — Périmètre produit et niveaux de support

Le périmètre n'est plus implicite : chaque module est classé **cœur validé**,
**étendu**, **à revérifier** ou **retiré** dans `docs/MODULES.md`. Le cœur
regroupe le chat, les missions, la flotte, le Studio Git, MCP, les compétences,
documents/RAG, la mémoire, les coûts, les approbations, les sauvegardes,
Computer Use, la CLI et les plugins. Les bots compagnons, connecteurs,
automatisations, voix, galerie, import/export et serveur local sont étendus.
Les 16 adaptateurs non validés (7/23 validés), les connecteurs dont une
dépendance manque et les plugins d'exemple restent à revérifier. Le retrait de
YouTube/Studio vidéo et d'ArtCraft (2.18.1) est la première application de la
règle : on retire avant de diluer.

Un module cœur qui perd sa couverture de tests ou de benchmark redescend de
niveau. Une nouvelle fonctionnalité qui n'entre pas dans une catégorie claire
reste à revérifier et n'est pas présentée comme cœur.

## D063 — Mode d'interface Essentiel/Avancé et modèle local conseillé

Le périmètre n'est pas seulement documenté : la barre latérale et la palette
respectent un mode **Essentiel** (les cinq vues étendues Botothèque,
Conversation, Connexions, Automatisations et Galerie sont masquées) et un mode
**Avancé** (toutes les vues, les étendues portant un badge). Le choix vit dans
les préférences locales de l'application, pas dans la base métier. Le défaut
reste Avancé pour ne pas retirer de vues à un utilisateur existant.

Le modèle local conseillé est `minicpm5-2b-q4_k_m:latest` (2,5B, outils). Le
9B et le 4B testés dépassent 300 s sur `bug-fix` ; le 2,5B a terminé une
première fois en 240 s mais reste variable. Le sélecteur masque embeddings et
projections, signale les modèles locaux au-delà de 3 Go, et l'onboarding
avertit. Le repli de chat ignore les noms non-chat (`mmproj`, embeddings,
audio) au lieu de prendre le premier modèle disponible. Ces choix privilégient
un local lent mais réellement utilisable, avec un timeout plus long et un
fallback cloud explicite laissé à l'utilisateur.

## D064 — Benchmark multi-runs et dépôts réels

`--repeat N` exécute plusieurs runs par cible et agrège les résultats par
cible (runs, succès par run, durée moyenne, coût et approbations totaux). Le
JSON garde les rapports complets ; le code de sortie n'est `0` que si tous les
runs réussissent toutes les tâches.

`--repo <chemin>` exécute une mission sur un clone temporaire du HEAD d'un
dépôt réel, avec `--goal`, `--verify`, `--acceptance` et `--protect`. La
vérification initiale doit échouer et les fichiers protégés sont contrôlés
comme pour les fixtures. Les modifications non commitées du dépôt source ne
sont pas copiées. Les deux modes sont combinables avec `--target`.

## Signature et chaîne d'approvisionnement (2.8.0)

- **GPG** : clé dédiée `1FD5F719C223D0FCA930786D876CA28A37D4704A` (rotation
  du 22/12/2026 ; les anciennes clés `166A0B192E8AD055CAFF87104E658590796DC912`
  pour 2.17–2.22.0, `46FCE34AF0175C79A90B3D75821961D28AC97C4C` pour
  2.11.3–2.16.8 et `ED67AB3D65E2C7A572B9BA4F2D88547EB61A7D92` pour ≤ 2.11.2
  restent dans `packaging/glm-desktop-signing.asc`) pour les tags signés et les
  signatures détachées `.asc` des assets ; clés publiques versionnées dans
  `packaging/glm-desktop-signing.asc`.
- **Updater** : signature Minisign (clé `54160B0A4907BB1F`, rotation du
  22/12/2026 ; `DAE756E4A10391AB` pour 2.17–2.22.0 et `7FB346E3F413B8C1` pour
  ≤ 2.16.8) vérifiée dans Rust via `minisign-verify` avec la clé publique
  embarquée avant le SHA256 et l'installation ; la clé privée reste dans le
  Secret Service.
- **Dépendances** : Dependabot (groupes patch/mineur, pas d'automerge, pas de
  majeures automatiques) ; CI `cargo audit` et `cargo deny check` bloquants,
  `pnpm audit --prod --audit-level=high` informatif.
- **Distribution** : paquet Arch local et AppImage uniquement ; aucun dépôt
  tiers n'est utilisé, publié ou maintenu.

## D065 — Approbation des écritures shell, CSP durcie et sandbox sans liens

- **Écritures shell** : les commandes classées `WRITE` par
  `glm_tools::security` demandent désormais une approbation explicite, comme
  `write_file`/`edit_file` ; seules les commandes `SAFE` en lecture seule
  restent directes. Une commande `touch`, `mkdir`, `pnpm install` ou une
  redirection ne peut plus modifier le dossier de travail sans accord, même
  dans le sandbox `bwrap`.
- **CSP Tauri** : `script-src` retire `'unsafe-inline'` (les styles inline
  restent autorisés pour React, Shiki et Mermaid).
- **Liens symboliques** : `Sandbox::resolve` et `Studio::resolve` vérifient
  récursivement tous les ancêtres et cibles de liens, y compris les liens
  pendants et les descendants inexistants, et refusent les fichiers sensibles
  atteints par un lien (cible canonique contrôlée).
- **Découpage interne** : `glm-memory` est réparti par domaine dans
  `db_*.rs`, `migrations.rs` et `models.rs` ; les tests et les définitions
  d'outils sont sortis des fichiers monolithiques, sans changement de
  comportement public.

## D066 — Sonde des agents routés par leur endpoint réel

- **Sonde avec endpoint** : `glm doctor agents --deep` lit
  `fleet.agentEndpoint.<id>`, résout le fournisseur et sa clé dans le Secret
  Service, matérialise le plan d'injection dans le dossier temporaire de la
  sonde (sans modifier la configuration utilisateur) puis applique
  `probe_spec_with_plan`. Les quatre agents configurés (Claude Code, OpenCode,
  Codex CLI, Antigravity CLI) sont validés par cette sonde.
- **Compatibilité des protocoles** : `set_agent_endpoint` refuse un
  fournisseur dont le protocole n'est pas accepté par la liaison de l'agent ;
  l'UI ne propose que les fournisseurs compatibles ; `endpoint_plan` et
  `effective_endpoint` ignorent une configuration incompatible.
- **Claude Code** : le template headless ajoute `--permission-mode acceptEdits`
  pour que les écritures soient autorisées en mode `--print` avec une
  configuration isolée.
- **Antigravity** : l'injection suit le CLI `agy` 1.6 (`GEMINI_API_KEY`,
  `GOOGLE_GEMINI_BASE_URL` sans `/v1`, `--settings` JSON éphémère) au lieu de
  `ANTIGRAVITY_CONFIG_DIR`, ignoré par le CLI.
- **Routage OpenRouter** : deux entrées fournisseur dédiées
  (`openrouter-anthropic` base `https://openrouter.ai/api`,
  `openrouter-gemini` même base) permettent à Claude Code et Antigravity
  d'utiliser la clé OpenRouter via les API Anthropic Messages et Gemini
  natives exposées par OpenRouter.

## D067 — Validation réelle des 23 adaptateurs et corrections d'injection

- **Installation** : 23/23 adaptateurs intégrés installés et détectés sur le
  poste (Claude Code, OpenCode, Codex CLI, Gemini CLI, Aider, Goose, Crush,
  Amp, Qwen Code, GitHub Copilot CLI, Droid, iFlow CLI, Plandex, Hermes Agent,
  Pi Coding Agent, OpenClaw, Antigravity CLI, Kimi Code, Cursor CLI, Kiro CLI,
  Mistral Vibe, Cline CLI, DSH).
- **Sonde réelle** : 20/23 validés par `glm doctor agents --deep` (Claude Code,
  OpenCode, Codex CLI, Gemini CLI, Aider, Goose, Crush, Amp via son service
  natif, Qwen Code, GitHub Copilot CLI, Droid, iFlow CLI, Hermes Agent, Pi
  Coding Agent, OpenClaw, Antigravity CLI, Kimi Code, Mistral Vibe, Cline CLI,
  DSH). Les 3 échecs restants dépendent d'un compte ou d'un onboarding non
  fourni : Plandex (compte/onboarding Plandex), Cursor CLI (clé Cursor) et
  Kiro CLI (clé Kiro).
- **Corrections d'injection** : Gemini CLI (`GEMINI_CLI_AUTH_OVERRIDE`),
  Crush (`models.large`/`models.small`, `-y`), Droid (`provider`
  `generic-chat-completion-api`, routé via OpenRouter), iFlow (HOME isolé +
  `.iflow/settings.json` 0600 avec clé par variable d'environnement), Cline
  (`--data-dir`, `data/settings/providers.json`, `OPENAI_API_KEY`,
  `CLINE_TRUST_WORKSPACE=1`), Mistral Vibe (schéma `api_base` /
  `api_key_env_var` / `models.*` / `active_model`), Kimi (`-p` sans `--yolo`),
  OpenClaw (`--local`, workspace et HOME isolés), Plandex (flags actuels).
- **Fichiers imbriqués** : la matérialisation des plans d'endpoint accepte les
  chemins relatifs sûrs (ex. `data/settings/providers.json`) dans un dossier
  0700, fichiers 0600.
- **Routage honnête** : Amp, Cursor CLI et Kiro CLI sont déclarés non
  routables (authentification service éditeur uniquement) ; Amp reste
  fonctionnel via son service natif, l'UI ne propose plus de fournisseur
  arbitraire pour ces trois agents.

## D068 — Retrait des adaptateurs à compte éditeur

- **Retrait du registre** : Amp, Cursor CLI, Kiro CLI et Plandex sont retirés de
  `glm_agents::builtins()` et de `builtin_binding` en 2.22.4. Ces CLI exigent
  une authentification ou un compte éditeur (Amp, Cursor, Kiro) ou un
  onboarding Plandex et ne peuvent pas être routés de façon fiable vers un
  fournisseur arbitraire.
- **Périmètre** : 19 adaptateurs intégrés restants, **19 routables** et
  **19 validés** par la sonde réelle ; les configurations `fleet.agentEndpoint`
  et `fleet.agentProbe` des quatre agents retirés sont nettoyées de la base.
- **Tests** : `docs/ADAPTERS.md` est régénéré (19 adaptateurs, section
  « Adaptateurs retirés ») ; le registre et l'UI ne proposent plus ces agents.
- **Sonde réelle** : détection du mot `OK` corrigée pour les sorties JSON
  indentées précédées d'avertissements et les échappements `\n`
  (`contains_ok_word`), couverte par deux tests.
- **Test long (2.22.4)** : mission Python multi-fichiers (`calc.py`,
  `test_calc.py`, 4 tests `unittest`) exécutée avec les 19 agents configurés et
  vérifiée de façon déterministe (import/API + `python3 -m unittest -q`) :
  **19/19 réussis**, de 2,8 s (Pi) à 32,2 s (Hermes), 176,6 s au total.

## D069 — Retrait d'Aider

- **Retrait du registre** : Aider (`aider`) est retiré de `glm_agents::builtins()`
  et de `builtin_binding` en 2.22.5, à la demande de l'utilisateur.
- **Nettoyage** : les réglages `fleet.agentEndpoint.aider` et
  `fleet.agentProbe.aider` sont supprimés de la base ; le champ `model_prefix`
  de `EndpointBinding` (utilisé uniquement par Aider pour `openai/`) est retiré.
- **Périmètre** : 18 adaptateurs intégrés restants, **18 routables** et
  **18 validés** par la sonde réelle ; `docs/ADAPTERS.md` est régénéré et
  l'UI/les tests n'exposent plus Aider.

## D070 — Benchmark reproductible de la Flotte

- **Commande** : `glm benchmark agents` exécute 5 fixtures Git réelles
  (`bug-fix`, `long-mission`, `feature`, `document`, `audit`) sur chaque
  adaptateur intégré installé et configuré. Vérification déterministe
  (`python3 -m unittest -q`, `check_stats.py`, `check_report.py`,
  `check_audit.py`), contrôle des fichiers protégés par empreinte et relevé du
  diff (`git diff --cached --numstat`).
- **Isolation** : fixtures et configurations d'endpoint dans des dossiers
  temporaires séparés (0700 / fichiers 0600), secrets uniquement par variable
  d'environnement, base utilisateur en lecture seule. Options `--agent`,
  `--task`, `--repeat`, `--timeout`, `--dry-run`, `--list`, `--output`,
  `--json`, `--keep`.
- **Limite assumée** : les sorties des 18 CLI sont hétérogènes ; le benchmark
  mesure succès, durée, fichiers/ajouts/suppressions et intégrité, pas les
  jetons ou le coût (suivis par ailleurs dans le registre de l'application).
- **Découvertes corrigées** : le premier run a montré que Crush ignorait
  `CRUSH_CONFIG` (corrigé en `CRUSH_GLOBAL_CONFIG` avec `crush.json` dans un
  répertoire global isolé) et que le plan persistant Hermes devait utiliser un
  cache dédié plutôt qu'un dossier temporaire recopié à chaque run. La sonde
  profonde applique la même règle pour Hermes afin de ne plus laisser de dossier
  `/tmp` ni de gateway résiduel.

## D071 — Build AppImage reproductible

- **Cause racine** : `appimagetool` refuse les fichiers de l'AppDir en mode
  0600. Le bundler Tauri copie les permissions des icônes source et réutilise
  un dossier `appimage_deb` résiduel créé avec un umask restrictif (0600/0700).
- **Correctif** : `scripts/build-appimage.sh` impose `umask 022`, normalise
  les permissions des icônes/`.desktop`, supprime les dossiers
  `target/release/bundle/appimage{,_deb}` avant de lancer
  `APPIMAGE_EXTRACT_AND_RUN=1 pnpm tauri build --bundles appimage`, puis
  installe l'artefact sous `release/GLM-Desktop_<version>_amd64.AppImage`.
  Plus aucun chmod/linuxdeploy manuel n'est nécessaire.

## D072 — Benchmark Flotte sur dépôts réels et coût par agent

- **Dépôts réels** : `glm benchmark agents --repo <chemin> --goal ... --verify ...`
  clone le dépôt dans un dossier temporaire, réutilise le même pipeline
  (18 agents, timeout, vérification déterministe, `--protect`, diff) et
  n'écrit jamais dans le dépôt source. La campagne de référence couvre
  4 dépôts épinglés (`itsdangerous`, `more-itertools`, `sqlparse`, `chalk`)
  avec bugs réalistes injectés et checkers protégés ; préparation et
  exécution via `benchmarks/fleet-real-repos/{prepare,run}.sh`.
- **Proxy de comptage** : un proxy HTTP local relaie les requêtes des agents
  vers leur provider réel (mêmes préfixes de chemin, streaming retransmis en
  chunked), injecte `stream_options.include_usage` (OpenAI) et
  `usage.include` (OpenRouter) quand nécessaire, puis extrait les jetons
  OpenAI/Anthropic/Gemini et le coût annoncé (`usage.cost` OpenRouter). À
  défaut, le coût est estimé avec les prix indicatifs de l'application
  (`estimate_prices`, hors remise cache) et les deux valeurs restent dans le
  JSON (`reportedCostUsd`, `estimatedCostUsd`, `costUsd`).
- **Transparence** : les clés API ne transitent que dans les en-têtes vers
  l'amont et n'apparaissent jamais dans les rapports ; les mesures de temps
  sont prises hors charge de compilation.
- **Découvertes corrigées (2.22.7)** : Antigravity headless auto-refusait les
  outils sans `--dangerously-skip-permissions` (0/4 sur les dépôts réels avant
  correctif) ; OpenClaw utilisait le dossier de configuration comme workspace
  au lieu du dossier de travail (il ne voyait pas le dépôt et modifiait parfois
  la source via `find`) — le workspace devient `.` et le clone supprime
  `origin` ; le proxy filtre aussi les commentaires SSE
  (`: OPENROUTER PROCESSING`) qui faisaient échouer le SDK Gemini
  d'Antigravity.

## D073 — Proxy de comptage partagé et coût réel dans la Flotte

- **Crate partagée** : le proxy de comptage (`MeteringProxy`, parsing des jetons
  OpenAI/Anthropic/Gemini, filtrage des commentaires SSE, coût annoncé ou
  estimé) est extrait de `glm-cli` vers `crates/glm-meter`, utilisé à la fois
  par `glm benchmark agents` et par l'application desktop.
- **Flotte** : chaque run d'agent avec endpoint est routé via un proxy local
  éphémère ; à la fin du run, `usage.cost_usd` (coût annoncé par le provider
  ou estimé avec les prix indicatifs) remplace/alimente `cost_usd` en base,
  donc les vues Coûts, les statistiques de fiabilité et les budgets voient le
  coût réel des CLI. Repli sur l'extraction de la sortie NDJSON si le proxy
  n'observe aucun coût.
- **Hermes exclu du proxy par run** : son plan est persistant (gateway partagé)
  et un port éphémère casserait les runs suivants ; il reste en direct avec
  l'extraction de sortie existante.
- **Configuration locale** : les 15 agents compatibles OpenAI ont été basculés
  sur le provider Deploy Portal et le modèle
  `deepseek-ai/deepseek-v4.1-flash-1214` ; Claude Code, Gemini CLI et
  Antigravity CLI restent liés à leurs protocoles natifs Anthropic/Gemini.

## D074 — Retrait de Hermes Agent et proxy généralisé

- **Retrait du registre** : Hermes Agent (`hermes`) est retiré de
  `glm_agents::builtins()`, de `builtin_binding`, de `EndpointMode` et de
  l'UI/tests/docs en 2.22.9, à la demande de l'utilisateur. Les réglages
  `fleet.agentEndpoint.hermes` et `fleet.agentProbe.hermes` sont supprimés
  (sauvegarde `glm.db.backup-avant-retrait-hermes-*`) ; le binaire
  `~/.local/bin/hermes`, les données `~/.hermes` et les caches de benchmark
  Hermes sont supprimés.
- **Nettoyage** : le champ `EndpointPlan.persistent` et les dossiers
  persistants Hermes (fleet, sonde, benchmark) sont supprimés ; la Flotte
  compte **17 adaptateurs**, tous routables et mesurés par le proxy `glm-meter`
  (plus aucune exception Hermes). Les 14 agents compatibles OpenAI restent
  configurés sur Deploy Portal / `deepseek-ai/deepseek-v4.1-flash-1214`.

## D075 — Scheduler DAG parallèle borné

- **Parallélisme** : les tâches prêtes (dépendances `done`) sont lancées
  simultanément par `MissionManager::run_mission_inner` via un `JoinSet`,
  dans la limite du réglage `subagents.maxParallel` (1–8, défaut 4). Chaque
  tâche garde son propre worktree isolé créé depuis le HEAD de la branche
  d'intégration.
- **Sérialisation** : un verrou par mission (`integration_locks`) sérialise la
  création des worktrees de tâche, l'application `git apply --3way` + commit
  sur le worktree d'intégration, et `MissionManager::update` persiste l'état
  sous le même verrou pour éviter les écritures hors ordre. Le comptage et la
  réservation de créneau dans `SubagentManager::spawn_with_target` sont
  atomiques.
- **Échecs et reprise** : les tâches en vol se terminent avant l'unique replan
  (les tâches en échec/pending sont remplacées) ; après redémarrage, les tâches
  `running` restaurées sont pilotées en parallèle dans la limite réglée.
- **Tests** : `ready_tasks_respects_dependencies_and_returns_independent_tasks`,
  `parallel_tasks_integrate_without_losing_updates` (intégration concurrente
  de deux diffs + vérification de l'état persisté).

## D076 — Routeur d'outils hybride BM25 + embeddings locaux

- **Recherche** : `tool_router::search_tools` combine un classement **BM25**
  (nom pondéré ×3, description, synonymes bilingues FR/EN, IDF et
  normalisation de longueur) et un classement par **cosinus d'embeddings
  locaux déterministes** (`glm_memory::local_embedding`, seuil 0,08), fusionnés
  par RRF (`glm_memory::reciprocal_rank_fusion`). Le nom exact reste prioritaire
  (listes exacte puis sous-chaîne) et le mode reste synchrone, sans réseau.
- **Fiabilité petits modèles** : synonymes symétriques (fr→en et en→fr),
  requête enrichie avant embedding ; un seuil évite les faux positifs
  vectoriels quand aucun terme lexical ne correspond.
- **Tests** : `hybrid_search_uses_synonyms_and_embeddings` (synonyme anglais
  `browser`, rappel flou `imag` → `generate_image` par trigrammes) en plus des
  tests existants de noms exacts, catégories, catalogue et désactivation.

## D077 — Sauvegardes `.glmbackup` chiffrées avec age

- **Format** : chaque nouvel export est chiffré en flux avec `age` (crate
  `age 0.13`, `default-features = false`, destinataire `scrypt` à phrase
  secrète). Le ZIP interne (manifeste v2 `encrypted: true`, `glm.db`,
  `secrets.json` optionnel) n'est jamais écrit en clair sur disque utilisateur ;
  le fichier final est écrit atomiquement `.part` puis renommé, avec empreinte
  SHA256 du bundle stockée (`backup.lastExportSha256`).
- **Phrase secrète** : 8 caractères minimum à l'export, jamais persistée ni
  journalisée ; erreurs explicites si absente ou incorrecte. UI : champs
  masqués avec confirmation à l'export, champ dédié + « Réessayer l'inspection »
  à la restauration.
- **Rétrocompatibilité** : détection par l'en-tête `age-encryption.org/v1` ;
  les anciens bundles ZIP v1 restent inspectables et restaurables sans phrase
  secrète, avec un avertissement invitant à réexporter.
- **Doctor** : `lastBundleIntegrity` compare le SHA256 du bundle chiffré à
  l'empreinte enregistrée ; `lastBundleEncrypted` expose le chiffrement dans
  l'UI/le rapport.
- **Tests** : `encrypts_bundles_with_age_and_validates_passphrase` (en-tête
  age, absence de manifeste/SQLite en clair, phrase absente/erronée/courte,
  inspection et restauration valides), anciens tests de round-trip et fixture
  legacy v24 conservés.

## D078 — Routage d'outils sémantique avec le moteur d'embeddings existant

- **Chemin asynchrone** : `tool_router::search_tools_semantic` /
  `search_result_semantic` / `discovered_*_semantic` chargent le moteur
  `documents::EmbeddingConfig` (défaut Ollama `nomic-embed-text`) et
  `embed_hashed` (cache SQLite `embedding_cache`, batching 32, repli local
  `local-hash-256`). Le registre complet + la requête sont vectorisés ; le
  classement cosinus (seuil 0,08) est fusionné par RRF avec les listes nom
  exact, sous-chaîne et BM25. Si le provider échoue ou renvoie le repli local,
  le chemin local enrichi de synonymes est utilisé.
- **Désactivation** : `agent.toolRoutingSemantic=false` ou
  `GLM_DISABLE_SEMANTIC_TOOL_ROUTER=1` revient au routage local synchrone.
- **Tests** : classement piloté par embeddings externes + repli local async
  avec une base en mémoire.

## D079 — Indexation AST du code avec Tree-sitter

- **Crate/dépendances** : `tree-sitter 0.26` + grammaires Rust 0.24, Python
  0.25, JavaScript 0.25, TypeScript 0.23, Go 0.25 dans l'application desktop.
- **Schéma v37** : tables `code_files`, `code_symbols`, `code_imports`,
  `code_calls` avec index par racine/nom/qualifié/appelant/appelé.
- **Outils** : `code_index(path?, force?)` (indexation incrémentale par
  mtime/taille, fichiers ≤ 512 Ko, 2 000 max, dossiers générés ignorés) et
  `code_search(query, kind?, relation?, root?, limit?)` (symboles, callers,
  callees, imports). Ajoutés au socle `CORE_TOOLS`.
- **Limites assumées** : graphe d'appels heuristique (nom court du callee,
  appelant = symbole englobant le plus proche), pas de résolution de types ni
  d'imports inter-fichiers.

## D080 — Apprentissage automatique des échecs de vérification

- **Capture** : sur échec déterministe de `verify_command`, la mission
  conserve `failure_lesson` (commande, extrait des 3 dernières lignes, signature
  commande|extrait, ids des tâches déjà présentes) avant le replan unique.
- **Extraction** : à la fin `done`, `finish_mission` construit une règle courte
  à partir des tâches `done` postérieures au contexte (rapport ou prompt, 140
  caractères chacune) et l'enregistre dans `mission_lessons` (clé repo+signature,
  upsert, migration v37).
- **Réinjection** : `missions::plan_with_provider` et `replan_for_mission`
  ajoutent les 5 dernières leçons du dépôt au prompt utilisateur du
  planificateur, dans un bloc explicitement marqué comme donnée non fiable.

## D081 — Décodage spéculatif Ollama et cache KV/prompt entre les tours

- **Transport** : `SamplingOptions` ajoute `keep_alive` et `draft_num_predict`
  (capacités Ollama uniquement ; refus explicite pour OpenAI/Anthropic/Google) ;
  le corps `/api/chat` porte `keep_alive` au niveau racine et
  `draft_num_predict` dans `options`.
- **Configuration** : réglages `ollama.keepAlive` (défaut `30m`),
  `ollama.speculativeEnabled` (défaut vrai, désactivable par
  `GLM_DISABLE_SPECULATIVE_DECODING=1`), `ollama.speculativeDraftModel`
  (défaut `lfm3:1.7b`), `ollama.speculativeDraftTokens` (défaut 4, max 16),
  avec surcharges par provider `.providerId`.
- **Modèle dérivé** : `speculative::prepare_aliases` (lancé en tâche de fond
  au démarrage) crée les alias `glm-spec-<base>-<draft>-d<tokens>` via
  `ollama create` à partir d'un Modelfile dérivé (remplace `DRAFT` et
  `PARAMETER draft_num_predict`) et stocke la table `{base → alias}` dans
  `ollama.speculativeAliases` ; `/api/show` vérifie les Modelfiles et
  l'existence de l'alias. `OllamaProvider` substitue l'alias sans requête
  supplémentaire pendant le chat ; échec = repli sur le modèle de base.
- **KV/prompt** : `keep_alive` garde le modèle et son cache de prompt chaud
  entre les tours d'une mission ; pour MLX, le cache conversation disque
  d'Ollama reste piloté par `OLLAMA_KV_CACHE_POLICY`/`OLLAMA_KV_CACHE_DISK_*`.

## D082 — Démon headless et Galerie comme plugin optionnel

- **Headless** : `glm serve` (déjà sans UI) est packagé avec une unité
  systemd utilisateur `packaging/glm-desktop-server.service` installée par le
  PKGBUILD et documentée dans `docs/HEADLESS.md` (jeton via
  `~/.config/glm-desktop/server.env`, tunnel SSH, journal systemd).
- **Galerie plugin** : nouvelle permission déclarative `gallery` ; exemple
  `plugins-optionnels/gallery` (manifeste + skill). `register_plugins` /
  `remove_plugin` synchronisent `plugins.galleryEnabled` ; l'UI masque la vue
  Galerie et sa section de réglages quand la permission n'est pas présente
  (les tests/mocks sans réglage restent sur le défaut d'affichage).
- **Flathub** : `packaging/flathub/cargo-sources.json` régénéré avec les
  nouvelles dépendances (age, tree-sitter et grammaires) pour la prochaine
  release ; la soumission reste à faire après création du tag.


## D083 — Rotation des clés de signature (release 2.23.0)

- **Constat** : sur la machine de build, le trousseau GPG était vide (aucune clé
  privée `1FD5F719C223D0FCA930786D876CA28A37D4704A`) et le Secret Service ne
  contenait aucune clé Minisign (`54160B0A4907BB1F`).
- **Rotation** : nouvelle clé OpenPGP ed25519 `80BFCF2C57ECCA6EC728531552DB0B50708621F0`
  (`Action Azero <actionazero@gmail.com>`, sans expiration) et nouvelle clé
  Minisign `261A6BEF927A2A7B` générée avec `tauri signer generate` (clé privée
  stockée dans le Secret Service `service=glm-desktop`,
  `account=signing/updater-key`, jamais écrite dans le dépôt). La clé publique
  OpenPGP est ajoutée à `packaging/glm-desktop-signing.asc` (les anciennes
  restent présentes pour vérifier les releases antérieures) et la clé publique
  Minisign est embarquée dans `updater.rs` (fixture de test re-signée).
- **Documentation** : `docs/RELEASE.md`, `README.md`, `SECURITY.md` mis à jour ;
  la note personnelle `Documents/GLMBOX/Clées/clé glm desktop` est actualisée.


## D084 — Durcissement post-2.23.0

- **Catalogue** : la clé publique Minisign de `catalog.rs` passe à
  `261A6BEF927A2A7B` (même clé que l'updater) et `catalog/index.json` est
  re-signé avec la clé privée du Secret Service ; tests de vérification et de
  rejet de falsification inchangés.
- **Tests** : `vitest.config.ts` passe en pool `vmThreads` avec timeouts 30 s ;
  deux tests `#[ignore]` documentent et vérifient en live le routage sémantique
  `nomic-embed-text` et la création/nettoyage d'un alias spéculatif Ollama.
- **Missions** : `MissionManager::cancel` (`mission_cancel` côté Tauri) annule
  les sous-agents et marque la mission `canceled` ; le scheduler utilise
  `mission_parallel` (plafond global moins `subagents.missionReserve`, défaut 1).
- **Code** : `code_search` indexe automatiquement un dépôt Git non encore indexé.
- **UI** : Réglages → Général expose le routage sémantique et les réglages de
  performance Ollama ; la vue Missions propose l'annulation d'une mission active.


## D085 — Index étendu, sauvegardes automatiques et plafond de mission

- **Tree-sitter** : ajout des grammaires Java 0.23, Ruby 0.23, C 0.24, C++ 0.23
  et Bash 0.25 ; extraction des symboles/imports/appels adaptée par langage
  (declarator C/C++, method_invocation Java, method Ruby, require Ruby,
  preproc_include C/C++). `code_search` résout un callee vers sa définition
  unique (`format_calls_resolved`).
- **Sauvegardes automatiques** : `maybe_run_auto_backup` tourne toutes les
  heures en tâche de fond ; rotation des `glm-auto-backup-*.glmbackup` ; phrase
  de secours aléatoire (2 UUID) dans le Secret Service, fallback uniquement pour
  les fichiers auto. Réglages dans Réglages → Données.
- **Missions & UI** : `missions.maxParallel` (1–8, sinon règle de réserve) ;
  commande `mission_lessons_list` et affichage des leçons du dépôt dans le
  détail d'une mission ; réglage du parallélisme dans Réglages → Général.


## D086 — Chiffrement des sauvegardes par destinataire age

- **X25519** : `age` active la feature `legacy` pour exposer `age::x25519` ;
  `backup.recipient` accepte une clé publique `age1…` et `export_backup`
  chiffre alors sans phrase secrète. Les sauvegardes automatiques suivent ce
  destinataire en priorité, sinon la phrase de secours existante.
- **Identité** : génération (`backup_age_identity_generate`), import
  (`backup_age_identity_import`), lecture de la clé publique
  (`backup_age_identity_get`) et export explicite de la clé privée
  (`backup_age_identity_export`) ; stockage Secret Service
  `backup/age-identity`, jamais en SQLite. La clé privée peut être fournie dans
  le champ phrase secrète de la restauration (`AGE-SECRET-KEY-1…`) ou reconnue
  automatiquement depuis le trousseau.
- **Inspection** : `is_scrypt()` choisit le mode de déchiffrement ; les bundles
  destinataire sont signalés par un avertissement dédié.
- **UI** : Réglages → Données ajoute le champ destinataire (partagé avec les
  sauvegardes automatiques), la section Identité age (générer, importer,
  utiliser sa clé, révéler/masquer la clé privée) et adapte les champs de
  restauration.


## D087 — Extraction LLM validée et édition des leçons de mission

- **Extraction** : après une mission `done` issue d'un échec `verify_command`
  corrigé, la leçon déterministe sert de repli ; si `missions.lessonLlm` n'est
  pas désactivé (`true` par défaut), `missions::extract_lesson_tracked` demande
  au modèle de la mission une leçon JSON `{"lesson":"…"}` (une tentative de
  réparation, validation stricte de longueur 12–500, timeout 45 s, max 300
  jetons, appel tracé et budgété). Tout échec conserve le texte déterministe.
- **Gestion UI** : commandes `mission_lesson_update` et `mission_lesson_delete`
  (validation 1–500 caractères) ; la vue Missions permet l'édition inline et la
  suppression avec `ConfirmDialog`.
- **Réglage** : interrupteur « Extraction LLM des leçons de mission » dans
  Réglages → Général (`missions.lessonLlm`).


## D088 — Parallélisme de mission adaptatif à la VRAM

- **Détection** : `commands::detected_gpu_total_mib()` met en cache la VRAM
  totale du premier GPU NVIDIA via `nvidia-smi` (un seul sous-processus).
- **Plafond automatique** : `mission_vram_cap` retourne 1 tâche sous 6 Go,
  2 jusqu’à 12 Go, 3 jusqu’à 24 Go, aucun plafond supplémentaire au-delà ou
  sans GPU. `mission_parallel` combine ce plafond avec la règle existante
  (plafond global des sous-agents moins `subagents.missionReserve`, minimum 1).
- **Surcharge manuelle** : `missions.maxParallel` (1–8) reste prioritaire,
  borné par le plafond global des sous-agents.


## D089 — Serveur headless multi-jetons et TLS optionnel

- **Multi-jetons** : `ServerConfig.tokens: Vec<String>` remplace le jeton
  unique ; `authorize` compare le Bearer à chaque jeton (comparaison en temps
  constant) et accepte si l'un correspond. La CLI accepte `--token` répété,
  `GLM_SERVER_TOKENS` (virgules/retours à la ligne) et conserve
  `GLM_SERVER_TOKEN` en repli ; les doublons et jetons vides sont ignorés.
- **TLS** : `TlsConfig` porte le certificat et la clé PEM ; `glm serve
  --tls-cert/--tls-key` active HTTPS sur le même port loopback (ALPN HTTP/1.1,
  rustls + ring, sans aws-lc). Un listener `TlsListener` implémente
  `axum::serve::Listener` ; un type local `PeerAddr` contourne les règles
  d'orphelinage de `Connected` pour partager les handlers HTTP/HTTPS.
- **Application desktop** : reste en HTTP avec un jeton unique dans le
  trousseau ; le durcissement multi-jetons/TLS cible le mode headless.
- **Tests** : rotation de deux jetons, rejet des jetons absents/invalides,
  HTTPS avec paire PEM de test, refus d'un matériel TLS invalide.


## D090 — Contention SQLite des missions

- **Verrou mémoire découplé de l'écriture** : `MissionManager::update` mute
  l'état et incrémente une version par mission sous `missions`, puis relâche
  ce verrou avant de sérialiser l'état en JSON et d'écrire dans SQLite sous
  `persist_lock`. Les lectures (`list`, `get`) et mutations des autres missions
  ne sont plus bloquées pendant l'accès disque/DB.
- **Écritures versionnées** : si une mutation plus récente a déjà été
  enregistrée pendant l'attente de `persist_lock`, l'écriture ancienne est
  ignorée ; la dernière version est toujours celle persistée.
- **Test** : 8 threads × 20 mises à jour concurrentes vérifient zéro perte de
  mise à jour et que l'état restauré depuis SQLite correspond exactement à
  l'état mémoire (compteurs, objectif, horodatage).


## D091 — Extraction réelle de la Galerie en plugin UI dynamique

- **Package UI séparé** : `plugins-ui/gallery` (`@glm/plugin-gallery-ui`,
  workspace pnpm ajouté) regroupe toute l'interface Galerie et ses réglages,
  plus les stores/libellés associés. Le build Vite lib produit un ES module
  autonome (React/ReactDOM inclus, `process.env.NODE_ENV` remplacé) et une
  feuille CSS dans `plugins-optionnels/gallery/ui/build/`.
- **Manifeste & backend** : `PluginManifest.ui` (`entry`, `css`, `views`) est
  validé strictement (chemins relatifs, existence, 8 Mo max, vues uniques) ;
  `LoadedPlugin::read_ui_bundle` sert JS/CSS à la demande via les commandes
  `plugin_ui_views`/`plugin_ui_bundle`. `glm plugins list` affiche les vues UI.
- **Hôte frontend** : la Galerie n'est plus importée par le bundle principal.
  `PluginSlot`/`PluginSlotSettings` chargent le bundle à la demande (Blob URL
  ESM, CSP `script-src blob:` + style inline), injectent le CSS et pilotent un
  root React isolé par `mount(update/unmount)` avec un pont d'état hôte
  (`src/host.ts`) pour locale, i18n, provider/modèle, attachement et réglages.
  En dev/E2E, Vite sert le bundle compilé ; en test, un registre de modules
  permet de monter le composant sans réseau.
- **Tests** : les tests Galerie/réglages/presets/jobs restent dans
  `apps/desktop` et importent les sources du package UI ; le test E2E Galerie
  charge le vrai bundle compilé via le serveur de dev.


## D092 — Durcissement 2.25.0 (missions, RAG, plugins, audit, sync)

- **Missions** : budget optionnel `budget_usd` (état + outil + arrêt scheduler
  avec annulation des sous-agents) ; nettoyage automatique des worktrees de
  tâches après intégration (`missions.cleanupTaskWorktrees`, défaut vrai).
- **Code/RAG** : analyse d'impact transitive `code_search(relation="impact",
  depth)` via `code_callers_exact` ; reranker local déterministe dans
  `documents::search`.
- **Plugins** : gestionnaire UI (`plugins_list`/`plugin_install`/
  `plugin_remove`) et signature Minisign obligatoire des bundles UI
  (`ui.signature`, vérifiée par `read_ui_bundle` avec la clé projet, script
  `scripts/sign-plugin-ui.sh`, bundle Galerie signé).
- **Audit/sécurité** : schéma v38 (chaîne SHA-256 `prev_hash`/`hash`),
  `verify_audit_chain` + commande `audit_verify` + indicateur UI ; rédaction
  des secrets dans rapports/audit/appels d'outils.
- **Sync** : `backup.syncDirectory` + copie atomique
  `glm-sync-latest.glmbackup` après sauvegarde automatique.
