<div align="center">

<img src="apps/desktop/src-tauri/icons/128x128.png" width="96" alt="GLM Desktop" />

# GLM Desktop

**L'assistant IA local, privé par défaut — pour Linux, Omarchy et BigLinux (KDE Plasma).**

[![CI](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml/badge.svg)](https://github.com/actionazero/glm-desktop/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/actionazero/glm-desktop?color=7c6bff)](https://github.com/actionazero/glm-desktop/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-34d3c8.svg)](LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24c8db.svg)](https://tauri.app/)
[![React 19](https://img.shields.io/badge/React-19-61dafb.svg)](https://react.dev/)

[🇬🇧 English README](README.en.md)

[**⬇️ Télécharger**](https://github.com/actionazero/glm-desktop/releases/latest) ·
[**📘 Mode d'emploi complet (PDF)**](docs/GLM-Desktop-Mode-d-emploi-complet.pdf) ·
[**🌐 Page de l'application**](https://actionazero.github.io/glm-desktop/) ·
[**📚 Documentation**](#-documentation)

</div>

![Accueil de GLM Desktop](docs/screenshots/hero.png)

> **Local-first, privé par défaut.** Rien ne quitte la machine sans un provider
> activé ou une action approuvée. Les clés API et les jetons restent dans le
> trousseau système (Secret Service), jamais dans la base. **36 compétences**,
> **9 serveurs MCP**, **18 bots prédéfinis**, **62 outils d'agent** et **17
> adaptateurs de flotte**. Index de code Tree-sitter, routage d'outils hybride
> BM25 + embeddings `nomic-embed-text`, décodage spéculatif Ollama et serveur
> headless systemd.

> **Nouveautés 2.48.0 — Fast Core IV** : **parallélisme élargi** (lectures MCP `readOnlyHint`, connecteurs en lecture seule, `ocr`, `http_request`, `list_processes`) et **cache de lecture étendu** (`read_file_range`, `count_lines`, `list_files`, `find_file`, `directory_tree`, `git_log`, `code_search`), **single-flight des embeddings** entre mémoire et auto-RAG, **cache 5 min des listes de modèles** et préchauffage des providers récents au démarrage, **descriptions d’outils et prompt agentique compactés** + **schémas d’outils pré-sérialisés par provider**, **écritures SQLite hors du thread async** (streaming, tool calls, métriques), **streaming du raisonnement groupé**, `LineBuffer` SSE à curseur sans décalage par ligne, **cache Anthropic à ancres adaptatives** (dernier résultat d’outil + dernier message) et TTL 1 h optionnel (`GLM_ANTHROPIC_CACHE_TTL=1h`), **taux de cache provider**, **rejeu A/B en un clic** et alerte de régression dans Doctor.
>
> **Nouveautés 2.47.0 — Fast Core III** : **parité complète Task Engine / sous-agents** (parallélisme par segments et approbations groupées hors du chat), **HTTP/2** (multiplexage + HPACK) et **préchauffage des connexions providers** à la sélection du modèle, **caches locaux sans coût caché** (compteurs de génération MCP/connecteurs, spécifications d’outils mises en cache sans accès au trousseau, empreinte de résumé vérifiée avant clonage, cache court des requêtes mémoire/RAG), **parseurs SSE/NDJSON en octets** et **comptage de tokens incrémental**, **pré-sélection des outils par intention** (`agent.toolPreselect`, réglage pour revenir aux 15 outils), **télémétrie comparative** dans Doctor (historique des 20 derniers tours, taux de réussite des caches locaux, comparaison A/B, export JSON/CSV), **persistance SQLite du streaming allégée**, préchargement du registre et du prompt au démarrage.
>
> **Nouveautés 2.46.0 — Fast Core II** : **cache provider/clés** (Secret Service lu une seule fois par provider, invalidation à la modification), **zéro-copie** de l’historique et des outils (`Arc` partagé entre les tours et les tentatives du chat, du Task Engine et des sous-agents), **cache du prompt statique** (empreinte bots/réglages/`AGENTS.md`) et **du registre d’outils**, **cache de conversation Anthropic** (derniers messages, dans la limite de 4 points) et **tokens mis en cache** remontés pour Anthropic, OpenAI-compatible et Gemini, **résumé d’historique non bloquant** (compaction déterministe immédiate, résumé LLM en arrière-plan, mis en cache par empreinte), **approbations groupées** et **modifications du dossier pour la session**, **parallélisme par segments** après une écriture, **cache `grep_search` / `list_directory` / `git diff` / `git status`** et **panneau Performance dans Doctor** (préparation, trousseau, approbations, premier token, LLM, outils, tokens, cache, appels).
>
> **Nouveautés 2.45.0 — Fast Core** : **pool HTTP partagé** keep-alive/TCP_NODELAY pour tous les providers, **préfixe système strictement stable** avec contexte dynamique déplacé dans le dernier message utilisateur et `cache_control` éphémère Anthropic, **socle réduit à 15 outils** (le reste via `search_tools`), **échec rapide** des outils sur erreur déterministe, **parallélisation partielle** des lectures d’un même tour, **recherches mémoire/auto-RAG et découverte d’outils lancées en parallèle**, **cache de lecture** par fichier (mtime/taille), **compaction déterministe** à chaque tour d’outils, **streaming par lots** et **télémétrie** `perf.lastTurn` / `GLM_PERF`.
>
> **Nouveautés 2.44.0** : **Task Engine unique** — un seul moteur pour les tâches de code et les rôles Dots : les Dots ne sont plus des sous-agents autonomes mais des **rôles experts consultatifs** (`consult_bot`, un seul appel court au modèle actif, sans outils, sans boucle ni attente) ; suppression de la délégation automatique (`delegate_to_bot`), exécution parallèle des lectures sûres, budget de 10 itérations et échéance de 120 s par tâche, héritage systématique du modèle cloud actif, UI « Tâches de code » allégée.
>
> **Correctif 2.43.1** : le raccourci d’ouverture du terminal (``Ctrl + ` ``) fonctionne désormais depuis toutes les vues (bascule automatique sur le chat) et sur les claviers AZERTY via la touche physique Backquote.
>
> **Nouveautés 2.43.0** : **Studio — commit Git supervisé** (indexation/désindexation, aperçu du diff indexé, `amend`, refus des fichiers sensibles, hooks Git exécutés, aucun push automatique), **prompts à variables** (`{{nom}}`, `{{nom|défaut}}`, formulaire de remplissage, aperçu et mémorisation des dernières valeurs), **archive complète de conversation `.zip`** (transcript Markdown, JSON structuré avec raisonnement et appels d’outils, pièces jointes, réimport avec gestion des doublons), **connecteur RSS / Atom** (16e connecteur : URL, intervalle, test, déduplication, événements pour automatisations) et **profil portable `.glmprofile` v2** (compétences personnalisées, modèles de missions et automatisations, aperçu fusion/remplacement, secrets locaux conservés).
>
> **Nouveautés 2.42.0** : **raccourcis clavier personnalisables** (capture d’une combinaison, détection des conflits, réinitialisation, persistance), **centre de stockage** (répartition espace disque, purge sélective cache d’embeddings / index de code / pièces jointes orphelines, rapport copiable), **Studio — recherche et remplacement global** (texte ou regex, aperçu groupé, confirmation), **capture de pages web dans Documents** (snapshot Markdown local, source URL ouvrable, schéma SQLite **v50**) et **accueil « Reprendre »** (conversations, missions, documents récents, dépense du jour, actions rapides).
>
> **Nouveautés 2.41.0** : **verrouillage de l’application** (phrase secrète dans le Secret Service, verrouillage manuel via barre latérale/palette, verrouillage automatique après inactivité 1–120 min et au démarrage), **missions planifiées** (date/heure depuis l’aperçu du plan, file SQLite **v49** persistante, report/annulation, panneau dédié), **webhooks sortants** dans les automatisations (URL, jeton Bearer Secret Service, test, audit), **collections de documents** (étiquetage groupé, filtre, recherche et auto-RAG limités à une collection, **v49**) et **comparateur de modèles** côte à côte (streaming, latence/jetons/coût, reprise dans une conversation).
>
> **Nouveautés 2.40.0** : **gestionnaire de modèles locaux Ollama** (liste avec tailles/dates, téléchargement streamé avec progression et annulation, test rapide, suppression, espace disque et recommandations VRAM), **instructions de projet `AGENTS.md`** (lecture/édition depuis le dossier de travail, injection dans le chat et le planificateur de missions), **conversations épinglées/archivées** (filtre Actives/Archivées, recherche conservée, schéma SQLite **v48**), **dossiers surveillés Documents** (indexation automatique des ajouts/modifications/suppressions, scan au démarrage puis périodique, intervalle réglable), **Doctor enrichi** (contrôles de santé, rapport de support Markdown/JSON expurgé, export/copie et réindexation) et **dépendances à jour**.
>
> **Nouveautés 2.39.0** : **snapshots de maintenance** (inspecter, restaurer, exporter, supprimer, rétention configurable), **rétention des données** (sessions/messages, audit, webhooks, demandes API, images ; aperçu, purge confirmée et purge automatique au démarrage), **Documents** (sélection multiple, réindexation/suppression groupées, tri et filtre par statut), **conditions de déclenchement webhook** (règles JSON et motif « ignoré par condition »), **modèles de missions étiquetés** (recherche/filtre par tag, export/import de la bibliothèque JSON, lancement direct, schéma SQLite v47) et **palette** (lancement direct d'automatisations, compteurs de la file headless, effacement de l'historique Documents).
>
> **Nouveautés 2.38.0** : **relance et suivi de la file headless** (`POST /v1/mission-requests/{id}/retry`, filtre par statut, lien vers la mission liée), **comparateur de plan édité** et **modèles gérables** (mise à jour/renommage, duplication, compteur d'utilisation, schéma SQLite v46), **journal webhook filtrable** (statut HTTP, période, rejeu groupé des échecs, purge > 30 jours, copie ID/payload), **Documents par type** (filtre `kind`, regroupement par document, export Markdown, effacement de l'historique), **stockage plugins portable** (export/import JSON en fusion ou remplacement) et **palette** (favoris épinglés, filtre favoris, section Récents).
>
> **Nouveautés 2.37.0** : **pilotage de la file headless** (`GET /v1/mission-requests?status=&limit=`, annulation `POST /v1/mission-requests/{id}/cancel`, purge automatique 200/30 jours, panneau « Demandes API » dans Missions), **modèles de plans réutilisables** (schéma SQLite v45, import/export JSON, édition du périmètre fichiers, duplication, validation DAG locale, réinitialisation), **compaction sûre** (snapshot `glm-precompact-*.db` ×5, checkpoint WAL, durée et tailles détaillées), **stockage plugins éditable** (modifier/ajouter des clés, purge des namespaces orphelins), **Documents** (recherche limitée au document cité, topK 5/8/20, historique des 5 recherches, extrait cité surligné, copie de référence) et **palette** (mode Essentiel/Avancé, langue FR/EN, Réglages Voix).
>
> **Nouveautés 2.36.0** : **file de missions headless** (`glm serve` `POST /v1/missions` → `202` + `requestId`, table `mission_requests` en schéma v44, consommation au démarrage et au tick par l'application desktop, suivi via `GET /v1/mission-requests/{id}`), **édition du plan dans l'aperçu** (tâches, agents, prompts, acceptation, dépendances ; validation DAG/agents avant lancement), **optimisation de la base SQLite** (`VACUUM` + `ANALYZE` avec tailles avant/après et contrôles d'intégrité), **stockage des plugins clé par clé** (liste, taille, suppression individuelle), **recherche Documents** (termes surlignés, résultat cliquable, copie par extrait) et **actions rapides palette** (aperçu de plan, Réglages Plugins/Données, bascule du thème).
>
> **Nouveautés 2.35.0** : **aperçu de plan exécuté à l'identique** (lancement sans re-planification ni double coût, critique relançable), **rejeu des livraisons webhook** (payload expurgé conservé en schéma v43), **extrait cité RAG** avec copie et résultats de recherche Documents qui ouvrent la citation, **sélecteur des voix Piper installées**, **API headless** (`POST /v1/missions/{id}/resume`, `GET /v1/audit/verify`, `/health` enrichi) et **navigation clavier dans les résultats de recherche** de la barre latérale.
>
> **Nouveautés 2.34.0** : **aperçu de plan de mission à blanc** (planificateur + critique LLM sans worktree, puis lancement direct depuis la vue Missions), **webhook testable** (bouton Tester via requête HTTP locale réelle, historique et audit) et **lien vers la mission** depuis l'historique des runs, **stockage des plugins** affiché et purgeable dans Réglages → Plugins, **audit des appels API** (`category = "api"`, filtre Sécurité) avec `GET /v1/audit`, **échantillon vocal** avec bouton d'arrêt et **sources RAG cliquables** ouvrant la vue Documents sur le chunk cité.
>
> **Nouveautés 2.33.0** : **recherche de messages actionnable** (clic → session + message surligné, bouton Effacer les filtres), **Missions 4.0** (constats de revue/vérification cliquables vers Studio `fichier:ligne`, encart « Échecs restants » avec reprise individuelle), **webhooks utiles** (payload JSON assaini injecté au prompt, historique des livraisons dans la fiche et journal d'audit), **API headless** (`code_search` toutes relations, `/v1/missions/{id}`, `/v1/missions/{id}/cancel`, `/v1/automations/{id}`, compteurs `/v1/usage` persistés en SQLite, OpenAPI), **plugins UI v1** (quota 50 000 caractères, `storage.clear()`, exemple documenté), **schéma SQLite v42** (docstrings `code_symbols.doc`, `webhook_deliveries`) et **palette 12 groupes** avec actions rapides.
>
> **Nouveautés 2.32.0** : **API plugins UI v1 complète** (`window.glmPlugin.invoke`, purge du stockage namespacé à la désinstallation), **Missions 4.0 finitions** (réglages UI critique du plan/revue de diff, légende DAG accessible, reprise ciblée tâche par tâche), **webhooks durcis** (limite 30 req/min, corps 64 Kio, statut serveur, changement de port à chaud), **API headless** (`glm serve` exécute les automatisations prompt, `501` explicite pour les missions, `/v1/usage` ventilé par endpoint, spécification OpenAPI), **index de code v41** (marqueur de version par dépôt), **palette** (actions Git réelles, saut fichier:ligne) et **recherche** (filtres persistants, `Ctrl+Shift+S`).
>
> **Nouveautés 2.31.0** : **Missions 4.0** (critique du plan par LLM, revue de diff pré-merge, reprise ciblée des tâches échouées, graphe DAG et diff côte à côte), **automatisations 2.0** (déclencheurs fin de mission et **webhook local sécurisé**, action mission), **API headless à portées** (`read`/`write`/`missions`, endpoints missions/automatisations/code/RAG/usage), **outils agents** (`git_commit`, `git_branch`, `git_stash`, `apply_patch`, `run_tests` — **62 outils**), recherche de messages filtrée (session/période), **rotation de clé age** (bundle/coffre local), **API plugins UI v1** (`window.glmPlugin` storage + `commands:<nom>`) et **palette 11 groupes** (symboles de code, actions Git).
>
> **Nouveautés 2.30.0** : outils Git en lecture seule pour les agents (`git_status`, `git_diff`, `git_log`, **57 outils** au total), Code/RAG 3.1 (`code_search relation=snippet` pour le code source borné et `relation=file` pour le plan d'un fichier), chiffrement age **multi-destinataires** (plusieurs clés `age1…` pour sauvegardes, snapshots de synchronisation et coffres `.glmvault`).
>
> **Nouveautés 2.29.0** : **sandbox iframe des plugins UI** (origine opaque, pont `postMessage`, shim Tauri limité par allowlist de permissions, styles et thème réinjectés) et **coffre age local** (`.glmvault` chiffré age par phrase secrète ou destinataire `age1…`, coffre local `vault.glmvault` en 0600, inspection sans valeurs, import filtré dans le Secret Service depuis Réglages → Données).
>
> **Nouveautés 2.28.0** : synchronisation multi-machines (snapshot chiffré par machine, index partagé, détection de conflits et fusion/écrasement depuis Réglages → Données), Code/RAG 3.0 (embeddings locaux persistés en SQLite v39 et `code_search relation=ask` « Ask the repo »), observabilité avancée (latences/échecs des outils, coût et tokens 30 jours), Pull Request de mission enrichie (tâches, vérification, diff stat, tests impactés), boucle auto-fix configurable et marqueur `{impacted_tests}` dans la vérification.
>
> **Nouveautés 2.27.0** : profil portable `.glmprofile` (réglages, bots, prompts, rôles), recherche sémantique de code (`relation=semantic`), suggestions de tests impactés par mission et création de Pull Request GitHub depuis la vue Missions.
>
> **Nouveautés 2.26.0** : timeline d'exécution et export HTML des missions, politique d'outils par projet (`.glm/tool-policy.json`), contexte de symbole `code_search relation=context`, mise à jour des plugins et squelette CLI `glm plugins new`, export JSON du journal d'audit, métriques d'observabilité dans Réglages → Audit.
>
> **Nouveautés 2.25.0** : budget et nettoyage automatique des worktrees de mission, analyse d'impact transitive du code (`code_search` relation `impact`), reranker local RAG, gestionnaire de plugins UI avec bundles signés Minisign, chaîne d'audit scellée vérifiable, rédaction automatique des secrets, synchronisation chiffrée des sauvegardes via dossier partagé.
>
> **Nouveautés 2.24.0** : annulation de mission et créneaux réservés au chat, sauvegardes age par destinataire et sauvegardes automatiques, index de code étendu (Java, Ruby, C, C++, Bash), leçons de missions reformulées par LLM et éditables, serveur headless multi-jetons/TLS, parallélisme adaptatif à la VRAM, persistance SQLite des missions sans contention et **Galerie réellement extraite en plugin UI dynamique**.
>
> **Nouveautés 2.22** : missions internes persistantes (scheduler DAG, worktrees,
> reprise après redémarrage, vérification déterministe), planificateur séparé du
> worker avec validation sur 5 objectifs, routage sûr des outils (socle +
> `search_tools`), mode d'interface Essentiel/Avancé et benchmark multi-cibles.
> **2.22.10** : modèles locaux `gemma4:e2b` (planificateur/worker par défaut) et
> `lfm3:1.7b`, flotte de 17 adaptateurs et mode d'emploi mis à jour.
> **2.22.11** : vérificateur JSON des missions durci (parsing tolérant +
> réparation guidée, fail-closed conservé) ; `gemma4:e2b` passe `bug-fix`
> **1/1 en 212,9 s** avec verdict LLM PASS.
> **2.22.12** : dossiers intermédiaires des plans d'endpoint verrouillés en
> `0700` (correctif CI `glm-cli`).
> **2.22.13** : parsing planificateur tolérant (`depends_on`/`files_scope` en
> chaîne vide) ; `lfm3:1.7b` validé **5/5 en 122,2 s** avec `think:false`.
> **2.22.14** : `glm doctor` vérifie réellement le daemon `ydotool`
> (socket/service) et l'accès à `/dev/uinput` pour Computer Use KDE.
> **2.22.15** : recommandation locale croisée VRAM + capacité planificateur ;
> thinking automatique par modèle (Auto / Désactivé / Activé).
> **2.22.16** : presets de modèles locaux par palier VRAM et passerelle MCP
> locale enrichie (prompts, documents, missions).
> **2.22.17** : 4 nouveaux connecteurs Forgejo, GitLab, Linear et Nextcloud
> (15 services au total, complétés par RSS / Atom en 2.43.0).
> **2.22.18** : catalogue local signé MCP / compétences / bots avec permissions
> vérifiées (Réglages → Intégrations).
> **2.22.19** : désinstallation des entrées du catalogue et README anglais.
> **2.22.20** : carte de premier lancement (matériel, modèle, raccourcis) sur
> l'écran d'accueil du chat.
> **2.22.21** : journal d'audit lisible dans Réglages (catalogue, approbations,
> outils, connecteurs) avec filtres et table `audit_events`.
> **2.22.22** : validation planificateur répétée (`--planner-only --repeat N`)
> avec rapport agrégé et mesures de variance `gemma4:e2b` / `lfm3:1.7b`.
> **2.22.23** : packaging Flathub complet (manifeste hors ligne, AppStream,
> desktop, build local vérifié).
> **2.23.0** : scheduler DAG parallèle, sauvegardes age, routage sémantique,
> index Tree-sitter, décodage spéculatif, leçons par dépôt, headless systemd,
> SBOM CycloneDX déterministe et CI SBOM.

**Sommaire :** [L'essentiel](#-lessentiel) · [Périmètre et modèle local](#-périmètre-et-niveaux-de-support) · [Captures](#-captures) · [Mode d'emploi](#-mode-demploi-complet) · [Installation](#-installation) · [Démarrage rapide](#-démarrage-rapide) · [Documentation](#-documentation) · [Qualité](#-qualité-et-sécurité) · [Développement](#️-développement)

## ✨ L'essentiel

| | |
|---|---|
| **🧭 Missions internes** | Le cœur de GLM Desktop : `run_mission` planifie un DAG, exécute en parallèle les tâches indépendantes dans des worktrees isolés (parallélisme adaptatif à la VRAM et créneau réservé au chat), intègre les dépendances sur une branche de mission, reprend après redémarrage et vérifie le résultat avec une commande déterministe. Budget par mission (`budget_usd`), annulation propre, nettoyage automatique des worktrees de tâches, replan adaptatif, vérificateur LLM fail-closed, leçons par dépôt reformulées par LLM et éditables, vue Missions (statut, durée, coût, jetons, diff, rapport, timeline horodatée, tests probablement impactés, export HTML et création de Pull Request GitHub). |
| **🧠 Planificateur & benchmark** | Planificateur distinct du worker (provider, modèle, option sans *thinking*, plafond 4 096 tokens) et validation de capacité sur les 5 objectifs (seuil 3/5). Benchmark agentique : 5 tâches réelles, cibles multiples (`--target`), runs répétés (`--repeat`), dépôts Git réels (`--repo`), planificateur seul (`--planner-only`). |
| **💬 Chat multi-providers** | Ollama local, OpenAI-compatible, Anthropic, Google Gemini : streaming, raisonnement, Markdown/GFM, code Shiki, Mermaid, pièces jointes, budget d'historique adaptatif, modes d'effort (5/15/50 itérations), contexte Ollama réglable avec auto-expansion, export Markdown/HTML/PDF et archive complète `.zip` (raisonnement, appels d’outils et pièces jointes) réimportable, conversations épinglées/archivées et instructions de projet `AGENTS.md` / `.glm/AGENTS.md` injectées dans le chat et les missions. |
| **🤖 Flotte & sous-agents** | 17 adaptateurs headless, tous routables et validés par la sonde réelle, coût réel des agents CLI via proxy local (`glm-meter`) et benchmark reproductible (`glm benchmark agents`), routage provider/modèle, worktrees Git isolés, Mission Control, templates et profils de sous-agents, budgets stricts, **Task Engine unique** (10 itérations et 120 s max par tâche, lectures sûres parallèles), rôles Dots consultatifs rapides (`consult_bot`, un appel sans outils), recommandation par fiabilité sur 30 jours. |
| **🔌 MCP & 62 outils** | 9 serveurs MCP prédéfinis (Context7, Sequential Thinking, Memory, Fetch, Git, Time, Filesystem, Playwright, GLM intégré), MCP stdio/HTTP/SSE, passerelle locale `glm-desktop --mcp` en lecture seule (mémoire, sessions, bots, prompts, documents, missions, web), routage sûr des outils (socle permanent + `search_tools` hybride BM25 + embeddings `nomic-embed-text`, repli local, RRF), outils Git (`git_status`, `git_diff`, `git_log`, `git_commit`, `git_branch`, `git_stash`), `apply_patch`, `run_tests`, index de code `code_index`/`code_search` (Tree-sitter : Rust, Python, JS/TS/TSX, Go, Java, Ruby, C, C++, Bash — symboles, imports, appelants/appelés, impact `relation=impact`, contexte `relation=context`, sémantique `relation=semantic`, « Ask the repo » `relation=ask`, extraits source bornés `relation=snippet`, plan de fichier `relation=file`), Computer Use Wayland (ydotool + `press_key` sous KDE, wtype/wlrctl sous wlroots), approbations révocables. |
| **📚 36 compétences intégrées** | SQL, regex, performance web, API REST, Docker, SEO, accessibilité, veille, formation, maths, automatisation CLI… jusqu'à deux méthodes pertinentes injectées automatiquement selon la demande, plus vos compétences personnalisées et les plugins déclaratifs. |
| **📄 Documents & RAG local** | PDF, DOCX, PPTX, XLSX/ODS, EPUB, HTML, Markdown, CSV et code : recherche hybride BM25 + embeddings (RRF) avec reranker local déterministe (couverture des termes, titre, phrase exacte), auto-RAG avec sources citées, OCR Tesseract, glisser-déposer, purge contrôlée, sélection multiple/tri et dossiers surveillés indexés automatiquement. |
| **🎙️ Voix & images** | Synthèse Piper locale, dictée Whisper / Superwhisper, conversation continue (VAD, barge-in), génération ComfyUI/A1111 ou cloud opt-in (OpenAI, Gemini, OpenRouter) avec découverte des modèles, provider de vision de repli. |
| **🖼️ Galerie réseaux sociaux (plugin)** | 24 formats officiels avec zones sûres, recadrage exact, déclinaisons multi-réseaux en file d'arrière-plan, enrichissement du prompt, guides et exports PNG/JPEG/ZIP ; UI et réglages fournis par le plugin optionnel `gallery`, bundle signé Minisign exécuté dans un **sandbox iframe** à origine opaque avec allowlist de permissions. |
| **🧠 Mémoire, coûts & fiabilité** | Mémoire utilisateur, mémoire d'agent (projet, préférences, leçons) et mémoire des Dots ; rappel sémantique hybride (RRF) ; leçons de mission par dépôt apprises automatiquement après un échec `verify_command` corrigé (reformulation LLM validée, repli déterministe) et réinjectées dans le planificateur, éditables dans la vue Missions ; budget par mission (`budget_usd`) et budgets quotidiens/mensuels par provider ; tableau de bord 30 jours ; registre d'orchestration. |
| **⚡ Performance locale** | Gestionnaire de modèles Ollama dans Réglages → Modèles & Providers (pull streamé annulable, test, suppression, espace disque, recommandations VRAM) ; décodage spéculatif Ollama : modèle brouillon séparé (`lfm3:1.7b` par défaut, alias dérivé `glm-spec-*` via `DRAFT`) et `draft_num_predict` ; `keep_alive` 30 min par défaut pour conserver modèle et cache KV/prompt entre les tours d'une mission ; repli silencieux sur le modèle de base si indisponible. |
| **📡 Connexions & veille** | **16 connecteurs** (Telegram, WhatsApp, Discord, Matrix, Gmail, Google Calendar, IMAP/SMTP, Outlook/M365, Notion, GitHub, Slack, Forgejo, GitLab, Linear, Nextcloud et **RSS / Atom** sans secret avec intervalle par flux, test, déduplication et événements `read_feed` pour les automatisations) ; approbation avant chaque envoi, secrets dans le Secret Service, états et reprises avec backoff. |
| **📝 Prompts & automatisations** | Bibliothèque de prompts avec **variables** `{{nom}}` et `{{nom|défaut}}` (formulaire de remplissage à l’insertion, aperçu, dernières valeurs mémorisées), recherche, tags, favoris et export/import JSON ; automatisations cron/intervalle/connecteur/fichier/mission/webhook, actions prompt/mission/webhook sortant et historique des runs. |
| **🧩 Mode Essentiel/Avancé, Studio Git & plugins** | Interface allégée par défaut (5 vues étendues masquées, badge « Étendu » en mode Avancé) ; Studio fichiers/Git (CodeMirror 6, diffs, branches, blame, stash, checkpoints, **commit supervisé** avec indexation/désindexation, aperçu du diff indexé, `amend`, hooks Git exécutés et aucun push automatique, recherche/remplacement global) ; plugins déclaratifs avec UI dynamique signée Minisign, gestionnaire dans Réglages → Plugins ; palette Ctrl+K à 9 sources. |
| **🛡️ Sécurité & confiance** | Rapport de support expurgé et contrôles de santé dans Doctor (base, permissions, disque, Ollama, providers, sauvegardes, documents, MCP) ; approbations une fois/session/persistantes révocables, liste noire prioritaire, sandbox `bwrap`, défense anti prompt-injection (`log`/`strict`), **sandbox iframe des UI de plugins** (origine opaque, allowlist de commandes par permission), journal d'audit scellé par chaîne SHA-256 vérifiable, rédaction automatique des secrets dans rapports/audit/appels d'outils, sauvegardes `.glmbackup` chiffrées age (phrase secrète, destinataire `age1…`, automatiques avec rotation et dossier de synchronisation chiffrée), **coffre age local `.glmvault`** (inspection sans valeurs, import filtré), cloud désactivable, zéro télémétrie, releases signées GPG et Minisign. |
| **🌐 Serveur local & CLI `glm`** | API compatible OpenAI sur `127.0.0.1` (`/health`, `/v1/models`, `/v1/chat/completions`, `/v1/completions`, `/v1/embeddings`, outils relayés jamais exécutés), multi-jetons Bearer et TLS PEM optionnel pour `glm serve` ; CLI `glm doctor`, `models`, `chat`, `serve`, `conversations`, `automations`, `prompts`, `plugins`. |

## 🎯 Périmètre et niveaux de support

- **Cœur validé** : chat multi-provider, missions internes, flotte, Studio Git,
  MCP, compétences, documents/RAG, mémoire, coûts, approbations, sauvegardes,
  Computer Use, CLI et plugins.
- **Étendu** : bots compagnons, connecteurs (11), automatisations, voix, galerie,
  import/export de conversations et serveur local compatible OpenAI. Le mode
  d'interface Essentiel/Avancé (Réglages → Apparence → Interface) masque les cinq
  vues étendues (Botothèque, Conversation, Connexions, Automatisations, Galerie).
- **Flotte** : 17 adaptateurs intégrés, tous routables et validés par la
  sonde réelle (`glm doctor agents --deep`). Les agents exigeant un compte
  éditeur (Amp, Cursor CLI, Kiro CLI, Plandex) ont été retirés en 2.22.4 et
  Aider en 2.22.5 et Hermes Agent en 2.22.9 ; les connecteurs dont une dépendance manque et les plugins
  d'exemple restent à revérifier.
- **Retiré en 2.18.1** : YouTube, Studio vidéo et la suite ArtCraft. Le Studio
  Git/fichiers, les presets d'images de la galerie et le client MCP générique
  restent disponibles.

**Modèles locaux — tests sur 16 Go RAM / 6 Go VRAM (GTX 1660 Ti)** : `gemma4:e2b` (4,6B, vision/audio/outils),
planificateur par défaut, valide le planificateur **5/5 en 33,4 s** (mode
sans thinking) et corrige `bug-fix` en **193,6 s** (212,9 s au benchmark,
3 sous-agents) avec tests déterministes OK et verdict LLM **PASS** depuis le
correctif du vérificateur JSON en 2.22.11. `lfm3:1.7b` (1,7B, chat/outils)
passe désormais le planificateur **5/5 en 122,2 s** avec `think:false`
(parsing JSON tolérant en 2.22.13), mais dépasse toujours 600 s en mission
complète avec son propre planificateur ; `nomic-embed-text` pour les
embeddings. Le mode thinking du planificateur est réglable par modèle
(`Auto` / `Désactivé` / `Activé`) : `Auto` réutilise le mode de la dernière
validation réussie. `glm doctor` privilégie les modèles dont la capacité
planificateur est validée parmi ceux qui tiennent dans la VRAM. Le doctor et le repli
de chat choisissent le plus grand modèle installé qui tient dans ~60 % de la
VRAM (6 Go → 4B, 12 Go → 9B, 24 Go → 14B, 32 Go → 32B) ; les modèles < 2B sont
signalés « chat seul » et refusés pour les missions, sauf validation de capacité
planificateur sur les cinq objectifs du benchmark (seuil 3/5). Ces paliers sont
un garde-fou volontaire : ils évitent que le système s'acharne à faire tourner
un modèle local trop lourd pour la VRAM dans les délégations, les sous-agents ou
le pilotage automatique de la Flotte, et laissent les tâches lourdes basculer
vers un planificateur cloud configuré. Le planificateur peut d'ailleurs être
séparé du worker (Réglages → Flotte → Planificateur) : un modèle cloud rapide
peut piloter un worker local (mesures détaillées dans
[docs/BENCHMARK.md](docs/BENCHMARK.md)). Les tests locaux ont été réalisés sur
cette configuration ; les limites observées reflètent le matériel (6 Go de VRAM),
pas GLM Desktop ni le local en général.

Détail et critères : [docs/MODULES.md](docs/MODULES.md) ·
[docs/BENCHMARK.md](docs/BENCHMARK.md).

## 📸 Captures

| | |
|---|---|
| ![Accueil](docs/screenshots/hero.png) | ![Missions internes](docs/screenshots/missions.png) |
| **Accueil — Graphite Aurora** | **Travail → Missions internes** |
| ![Conversation](docs/screenshots/chat.png) | ![Palette Ctrl+K](docs/screenshots/palette.png) |
| **Conversation & streaming** | **Palette globale Ctrl+K** |
| ![Botothèque](docs/screenshots/bots.png) | ![Connexions](docs/screenshots/connections.png) |
| **Botothèque & Dots** | **Connexions aux services** |
| ![Réglages — Apparence](docs/screenshots/settings.png) | ![Réglages — Flotte](docs/screenshots/settings-fleet.png) |
| **Réglages — Apparence & mode Essentiel/Avancé** | **Réglages — Flotte & planificateur** |

## 📘 Mode d'emploi complet

<img src="docs/assets/manuel-cover.png" width="170" align="right" alt="Couverture du mode d'emploi GLM Desktop" />

Le guide utilisateur illustré de **36 pages** couvre toutes les capacités de
l'application, du premier lancement aux missions d'agents et à la sauvegarde :

- Découvrir GLM Desktop, l'interface et le mode Essentiel/Avancé
- Converser efficacement, palette Ctrl+K et raccourcis clavier
- Bots compagnons (Dots), 36 compétences intégrées, serveurs MCP et 62 outils
- Connexions aux services, Studio Git, fichiers et checkpoints
- **Missions internes** : scheduler DAG, worktrees, vérification, reprise et rapport
- **Synchronisation multi-machines** : snapshots chiffrés par machine, fusion/écrasement des conflits
- Flotte d'agents, sous-agents, planificateur séparé et benchmark
- Automatisations, bibliothèque de prompts, documents et RAG
- Images et Galerie, voix et conversation continue, mémoire, coûts
- Réglages (18 sections), Computer Use Wayland/KDE, sécurité et sauvegardes `.glmbackup`
- Import/export, CLI `glm`, serveur local, dépannage et diagnostic
- Annexes : 36 compétences, 18 bots, 17 adaptateurs, checklist et glossaire

[**📥 Télécharger le mode d'emploi complet (PDF — 3,2 Mo)**](docs/GLM-Desktop-Mode-d-emploi-complet.pdf)

<sub>Édition décembre 2026 · version du guide 2.48.0 · 36 pages illustrées.</sub>

<br clear="right" />

## 🚀 Installation

### ⚡ Installation en une commande

```bash
curl -fsSL https://raw.githubusercontent.com/actionazero/glm-desktop/main/scripts/install.sh | bash
```

Le script installe automatiquement :

- les dépendances système et les outils de l'application (`git`, `python`,
  capteurs d'écran, OCR, voix, Computer Use…) ;
- **Ollama** et les modèles locaux actuels : `gemma4:e2b` (planner et worker
  par défaut), `lfm3:1.7b` et `nomic-embed-text` ;
- **GLM Desktop** (paquet Arch sur Arch/BigLinux/Omarchy, AppImage ailleurs) ;
- l'agent **OpenCode** utilisé par la Flotte ;
- les modèles **Whisper** et **Piper** (dictée et synthèse vocale) ;
- la configuration de l'application : planner `gemma4:e2b` (5/5 au benchmark
  planificateur), embeddings `nomic-embed-text`, voix Whisper/Piper.

Options utiles : `--dry-run`, `--skip-models`, `--skip-voice`, `--skip-agent`,
`--skip-system`, `--skip-app`, `--skip-config`, `--configure-only`,
`--force-config`, `--appimage`, `--version x.y.z`. Les opérations système passent
par `pkexec` (ou `sudo` si `GLM_USE_SUDO=1`). L'AppImage et le paquet actuel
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
pkexec pacman -U glm-desktop-2.48.0-1-x86_64.pkg.tar.zst
glm --version        # glm 2.48.0
glm doctor           # diagnostic matériel, Ollama, agents, outils

# AppImage (depuis la dernière release)
chmod +x GLM-Desktop_2.48.0_amd64.AppImage
./GLM-Desktop_2.48.0_amd64.AppImage
```

### Prérequis

- **Arch / BigLinux** : `base-devel rust nodejs pnpm gtk3 webkit2gtk-4.1 libsoup3`,
  `bubblewrap`, `wl-clipboard`, `tesseract`, `poppler`, `ollama`, `whisper-cpp`,
  `gnome-keyring`.
- **Captures d'écran** : `spectacle` + `xdg-desktop-portal-kde` sur
  **BigLinux/KDE Plasma** ; `grim` + `slurp` + `xdg-desktop-portal-hyprland`
  sur **Omarchy/Hyprland**.
- **Computer Use** : `wtype` + `wlrctl` (AUR) sous Wayland wlroots/Hyprland,
  ou `ydotool` + `ydotoold` (service utilisateur actif, accès `/dev/uinput`)
  sous KDE Plasma/BigLinux.
- **TTS Piper** : `uv tool install piper-tts` (installe `~/.local/bin/piper`,
  version ≥ 1.3 requise pour les voix Piper 1.5 ; l'ancien `piper-tts-bin`
  1.2.0 de BigLinux est incompatible : « Phonemes must be one codepoint »).
- Guides dédiés : [docs/BIGLINUX.md](docs/BIGLINUX.md) et
  [docs/OMARCHY.md](docs/OMARCHY.md).

### Vérifier les téléchargements

Clé de signature : `80BFCF2C57ECCA6EC728531552DB0B50708621F0`
(`Action Azero <actionazero@gmail.com>`, clé publique dans
[packaging/glm-desktop-signing.asc](packaging/glm-desktop-signing.asc)).

```bash
gpg --import packaging/glm-desktop-signing.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS
gpg --verify glm-desktop-2.48.0-1-x86_64.pkg.tar.zst.asc \
  glm-desktop-2.48.0-1-x86_64.pkg.tar.zst
```

L’updater intégré vérifie en plus une signature **Minisign** avec la clé
publique embarquée avant d’accepter un paquet.

## ⚡ Démarrage rapide

1. Lancez GLM Desktop et vérifiez le modèle dans la pastille en haut
   (`ollama pull gemma4:e2b` pour le planificateur local recommandé, ou
   `lfm3:1.7b` pour le chat ; le doctor suggère le modèle adapté à votre VRAM).
2. **Réglages → Modèles & Providers** : ajoutez un provider cloud (clé dans le
   trousseau), ajustez le contexte Ollama (`num_ctx`) ou les modèles par défaut
   Chat / Code / Vision.
3. **Réglages → Apparence → Interface** : restez en **Essentiel** pour le cœur
   du produit, passez en **Avancé** pour afficher les vues étendues.
4. **Travail → Missions** : choisissez un dossier de travail, un modèle avec
   outils, décrivez un objectif vérifiable avec sa commande de test et suivez la
   mission (statut, coût, jetons, diff, vérification, rapport).
5. **Ctrl+K** : palette globale pour retrouver sessions, messages, documents,
   bots, compétences, connecteurs, automatisations, prompts et réglages.

### BigLinux / KDE Plasma

- Wayland natif et identifiant `glm-desktop` aligné sur le `.desktop` (icône et
  nom corrects dans KWin).
- Captures d'écran via **Spectacle** ; `grim`/`wtype`/`wlrctl` (wlroots) ne
  sont pas pris en charge par KWin et renvoient un message explicite.
- Computer Use clavier/pointeur via **ydotool** + `ydotoold` (`press_key` gère
  `ctrl+l`, `ctrl+shift+t`, `f5`…) ; `glm doctor` vérifie le service et
  `/dev/uinput`.
- Règles de fenêtre KWin, raccourci `Meta+G`, fallback NVIDIA
  `WEBKIT_DISABLE_DMABUF_RENDERER=1` et service Ollama utilisateur : voir
  [docs/BIGLINUX.md](docs/BIGLINUX.md).

## 🗂️ Documentation

- [MODE D'EMPLOI](docs/manuel.html) — source HTML du guide utilisateur PDF (généré par `scripts/build-manual.sh`)
- [BIGLINUX](docs/BIGLINUX.md) — intégration KDE Plasma (BigLinux), KWin, Spectacle, ydotool, Secret Service
- [OMARCHY](docs/OMARCHY.md) — intégration Hyprland, raccourcis, notifications
- [ARCHITECTURE](docs/ARCHITECTURE.md) — crates, flux, serveur local, données, palette
- [HEADLESS](docs/HEADLESS.md) — serveur local sans interface et démon systemd
- [MODULES](docs/MODULES.md) — périmètre, niveaux de support, modèle local et modules retirés
- [BENCHMARK](docs/BENCHMARK.md) — tâches, métriques, runner multi-modèles, benchmark de la Flotte (`glm benchmark agents`) et dépôts réels
- [PROVIDERS](docs/PROVIDERS.md) — providers, tool-calling, 16 connecteurs
- [ADAPTERS](docs/ADAPTERS.md) — 17 adaptateurs de la flotte et validation registre
- [COMPUTER_USE](docs/COMPUTER_USE.md) — captures et contrôle Wayland (KDE et wlroots)
- [PLUGIN_GUIDE](docs/PLUGIN_GUIDE.md) — plugins déclaratifs, permissions et exemple
- [PERFORMANCE](docs/PERFORMANCE.md) — mesures réelles et optimisations
- [DESIGN](docs/DESIGN.md) — design system Graphite Aurora
- [PACKAGING](packaging/README.md) — paquet Arch local, AppImage et préparation Flathub
- [REPRODUCIBLE](docs/REPRODUCIBLE.md) — SBOM CycloneDX, horodatage et vérification des builds
- [RELEASE](docs/RELEASE.md) — clés, signatures, publication et vérification
- [DECISIONS](docs/DECISIONS.md) — choix techniques
- [CHANGELOG](docs/CHANGELOG.md) — historique des versions et preuves
- [SÉCURITÉ](SECURITY.md) · [CONTRIBUER](CONTRIBUTING.md)

## 🧪 Qualité et sécurité

- **Frontend** : ESLint strict + Prettier, typecheck TypeScript, **360 tests
  Vitest / 82 fichiers**, **41 tests E2E Playwright / 12 fichiers**, axe-core
  WCAG 2/2.1 A/AA (**0 violation** sur les vues auditées, Galerie sandboxée incluse).
- **Rust** : `cargo fmt --check`, clippy workspace `-D warnings`, **742 tests**
  unitaires et d'intégration (plateforme, missions, Computer Use, updater
  Minisign, sandbox plugins, coffre age local, réglages, images, backup, benchmark…).
- **Audits** : `cargo audit` sans vulnérabilité (3 avertissements `unmaintained`
  sans vulnérabilité bloquante), `cargo deny check` OK, `pnpm audit --prod --audit-level=high` OK.
- **Sécurité** : politique complète dans [SECURITY.md](SECURITY.md)
  (signalement privé GitHub Security Advisories, délais 72 h / 7 jours) ;
  sandbox `bwrap`, approbations révocables, secrets au Secret Service, zéro
  télémétrie.
- **Releases** : paquets signés GPG et Minisign, SHA256SUMS vérifiable.

## 🛠️ Développement

```bash
# Prérequis Arch / Omarchy (remplacer grim/slurp par spectacle sous BigLinux/KDE Plasma)
pkexec pacman -S --needed base-devel rust nodejs pnpm gtk3 webkit2gtk-4.1 \
  libsoup3 bubblewrap wl-clipboard grim slurp tesseract poppler ollama \
  whisper-cpp gnome-keyring wtype
pkexec pacman -S --needed spectacle xdg-desktop-portal-kde   # BigLinux / KDE Plasma
# Computer Use clavier/pointeur (Wayland wlroots/Hyprland uniquement ; X11 et KWin non pris en charge)
yay -S --needed wlrctl                     # pointeur Wayland (AUR)
pkexec pacman -S --needed tesseract-data-fra   # OCR français (optionnel)
# TTS Piper : uv tool install piper-tts     # installe ~/.local/bin/piper

pnpm install
pnpm dev           # UI seule dans le navigateur
pnpm tauri dev     # application complète (Tauri + Wayland)
pnpm check         # typecheck + Vitest + fmt + clippy + tests Rust + E2E
pnpm e2e           # Playwright (Chrome système ou Chromium)
```

Build : `scripts/build-appimage.sh` pour l’AppImage (Tauri + linuxdeploy,
permissions et cache normalisés) ; `makepkg -f --nodeps` pour le paquet Arch
local.

## 🏗️ Architecture

```
apps/desktop/     Tauri 2 + React 19 (UI + backend Rust)
crates/           glm-core, glm-llm, glm-server, glm-connect, glm-agents,
                  glm-mcp, glm-memory, glm-voice, glm-tools, glm-cli,
                  glm-plugins, glm-meter
packages/ui       tokens Graphite Aurora
packages/shared   types IPC
packaging/        .desktop, clé GPG de signature
docs/             guides, architecture, captures, mode d'emploi PDF, page HTML
```

SQLite **schéma v50** (migrations idempotentes, FTS5, RAG, missions,
orchestration, sauvegarde pré-migration) ; secrets dans le Secret Service ;
outils sandboxés `bwrap`. Détails : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## 🌐 Page HTML de l'application

La page vitrine statique se trouve dans [`docs/index.html`](docs/index.html)
(assets dans `docs/assets/` et `docs/screenshots/`) et est publiée via GitHub
Pages à l'adresse **https://actionazero.github.io/glm-desktop/** lorsque
Pages est activé sur le dépôt (branche `main`, dossier `/docs`).

## 📌 Limites connues

- **Canaux pris en charge** : paquet Arch local et AppImage uniquement.
- **Missions** : les tâches indépendantes d'une même mission s'exécutent en
  parallèle dans leurs worktrees isolés, avec un créneau réservé au chat
  (`subagents.missionReserve`, défaut 1 : 3 tâches simultanées pour un plafond
  de 4) et un plafond automatique selon la VRAM détectée (1 tâche sous 6 Go,
  2 jusqu’à 12 Go, 3 jusqu’à 24 Go), surchargeable par `missions.maxParallel`
  dans Réglages → Général ; les leçons de missions sont reformulées par le
  modèle (`missions.lessonLlm`, JSON validé, repli déterministe si indisponible
  ou invalide) puis consultables, modifiables et supprimables dans le détail
  d'une mission ; l'intégration sur la branche de mission et la persistance
  restent sérialisées. Une mission active peut être annulée depuis la vue
  Missions ; une preuve déterministe (`verify_command` ou `fleet.testCommand`)
  est obligatoire dès qu'une mission modifie des fichiers.
- **Routage d'outils** : la découverte via `search_tools` est hybride (BM25 sur
  le nom/la description avec synonymes bilingues + embeddings sémantiques
  `nomic-embed-text` via Ollama, cache SQLite partagé avec les documents ;
  repli local déterministe si le provider est indisponible, fusion RRF). Le
  réglage `agent.toolRouting`, `agent.toolRoutingSemantic` (exposés dans
  Réglages → Général) et `GLM_DISABLE_TOOL_ROUTER` /
  `GLM_DISABLE_SEMANTIC_TOOL_ROUTER` permettent de revenir au catalogue complet
  ou au routage lexical local.
- **Index de code Tree-sitter** : `code_index` analyse de façon incrémentale
  les fichiers Rust, Python, JavaScript/TypeScript/TSX, Go, Java, Ruby, C, C++
  et Bash (≤ 512 Ko/fichier, 2 000 fichiers max) pour stocker symboles, imports,
  appels, références (`code_references`) et embeddings locaux persistés dans SQLite (schéma v50, audit chaîné) ;
  `code_search` interroge symboles, imports, appelants et appelés (avec
  résolution des appels vers une définition unique), calcule l'impact transitif
  (`relation=impact`), le contexte de symbole (`relation=context`), la
  recherche sémantique sur embeddings stockés (`relation=semantic`) et la
  synthèse « Ask the repo » (`relation=ask`) ; dans un dépôt Git non encore
  indexé, la première recherche déclenche l'indexation automatique. Les autres
  langages restent couverts par le RAG texte classique.
- **Décodage spéculatif & cache KV Ollama** : activé par défaut quand un modèle
  brouillon est disponible (`ollama.speculativeEnabled`, défaut
  `lfm3:1.7b`, `draft_num_predict` 4) ; un Modelfile dérivé `glm-spec-<base>-<draft>`
  est préparé au démarrage en arrière-plan via `ollama create` et mis en cache,
  avec repli sur le modèle de base en cas d'échec. `ollama.keepAlive` vaut `30m` par défaut pour conserver le
  modèle et le cache KV/prompt entre tours ; le cache disque du runner MLX
  reste piloté par Ollama (`OLLAMA_KV_CACHE_POLICY`, `OLLAMA_KV_CACHE_DISK_*`).
- **Galerie réseaux sociaux optionnelle** : le module est activé uniquement
  lorsqu'un plugin déclare la permission `gallery` (exemple fourni :
  `plugins-optionnels/gallery`, installable avec
  `glm plugins install plugins-optionnels/gallery` puis redémarrage) ; sinon la
  vue Galerie et sa section de réglages sont masquées. L'interface (vue,
  réglages, presets, CSS) vit hors du cœur dans `plugins-ui/gallery/` et est
  compilée en bundle ES `plugins-optionnels/gallery/ui/build/gallery.js`,
  chargé dynamiquement par l'hôte via `plugin_ui_views`/`plugin_ui_bundle` ;
  le cœur ne contient plus aucun composant Galerie. Reconstruire avec
  `pnpm --filter @glm/plugin-gallery-ui build` (inclus dans `pnpm build`).
- **Serveur headless** : `glm serve` tourne sans interface graphique ; une unité
  systemd utilisateur (`packaging/glm-desktop-server.service`) et la procédure
  SSH/tunnel sont documentées dans [docs/HEADLESS.md](docs/HEADLESS.md).
- **Modèles locaux** : les planificateurs `gemma4:e2b` (5/5, 33,4 s) et
  `lfm3:1.7b` (5/5, 122,2 s avec `think:false`) sont les deux modèles locaux
  retenus.
  Sur 6 Go de VRAM, `gemma4:e2b` corrige `bug-fix` en 193,6 s avec tests et
  verdict LLM PASS (212,9 s au benchmark) ; le vérificateur JSON a été durci en
  2.22.11 (parsing tolérant et tentative unique de réparation guidée,
  fail-closed conservé). `lfm3:1.7b` dépasse 600 s en mission complète avec son
  propre planificateur. Un planificateur cloud accélère les missions tout en
  gardant un worker local.
- **Retiré** : YouTube, Studio vidéo et suite ArtCraft (2.18.1) ; les
  adaptateurs non validés et les connecteurs à dépendance manquante restent à
  revérifier.
- **Sauvegardes chiffrées age** : chaque nouveau bundle `.glmbackup` est chiffré
  avec age, soit par phrase secrète scrypt (8 caractères minimum, jamais
  enregistrée), soit pour un destinataire public `age1…` (`backup.recipient`).
  Les secrets restent exclus par défaut et, s'ils sont inclus, ne sont lisibles
  qu'avec la phrase secrète ou la clé privée correspondante ; restauration sur
  second opt-in. Les anciens ZIP non chiffrés restent lisibles. Une phrase
  secrète ou clé privée perdue rend le bundle irrécupérable. Réglages → Données
  permet de générer/importer une identité age (`backup/age-identity` dans le
  Secret Service), d'afficher la clé publique, de révéler la clé privée
  `AGE-SECRET-KEY-1…` à la demande pour un usage externe (`age -d -i`), et de
  configurer le destinataire. Les sauvegardes automatiques
  (`backup.autoEnabled`, intervalle et rotation réglables) chiffrent vers ce
  destinataire s'il est défini, sinon avec une phrase de secours générée et
  conservée dans le Secret Service (`backup/auto-passphrase`), réutilisée
  uniquement pour les fichiers `glm-auto-backup-*`. Un dossier de
  synchronisation (`backup.syncDirectory`) copie atomiquement le dernier bundle
  chiffré vers `glm-sync-latest.glmbackup` (Nextcloud/WebDAV/dossier partagé).
- **Coffre age local** : Réglages → Données exporte/importe les secrets
  applicatifs (clés providers, jetons de connexions, jeton serveur — jamais les
  clés de signature) vers un fichier `.glmvault` chiffré age (phrase secrète
  ≥ 8 caractères ou un/plusieurs destinataires `age1…` séparés par des
  virgules), avec coffre local `vault.glmvault` en permissions 0600. L'inspection n'affiche que les noms de comptes ;
  l'import ignore `signing/*`, `backup/*` et les comptes inconnus.
- **Profil portable `.glmprofile` (v2)** : Réglages → Données exporte/importe
  les réglages non sensibles, bots personnalisés, prompts, rôles de
  sous-agents, compétences personnalisées, modèles de missions et
  automatisations (sans secrets ni conversations), avec aperçu détaillé et
  choix entre fusion et remplacement ; les secrets locaux et fournisseurs sont
  toujours conservés.
- **API locale** : le serveur relaie `tools`/`tool_choice` mais n’exécute
  jamais d’outil ; `parallel_tool_calls` n’est pas interprété ; l’embedding
  local est lexical, pas un modèle neuronal ; Anthropic refuse
  `temperature` + `top_p` simultanément.
- **E2E** : la suite navigateur utilise des mocks locaux déterministes et ne
  remplace pas les tests Rust/Tauri ni les providers réels.
- **Import** : les exports ChatGPT/Claude/GLM JSON ignorent les pièces
  jointes et tool calls externes ; l’**archive complète `.zip`** exportée par
  GLM Desktop restaure au contraire messages, raisonnement, appels d’outils et
  pièces jointes, avec détection des doublons et copie forcée optionnelle.

## 🤝 Contribuer

Issues et suggestions via les modèles GitHub ; lire
[CONTRIBUTING.md](CONTRIBUTING.md), créer une branche, lancer `pnpm check`
puis ouvrir une pull request. Vulnérabilités : signalement privé via
[SECURITY.md](SECURITY.md). Aucun secret ne doit être commité.

## 📄 Licence

[MIT](LICENSE) — Action Azero.
