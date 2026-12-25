# Périmètre et niveaux de support

GLM Desktop n'est pas une collection de modules équivalents. Ce document fixe
une hiérarchie explicite pour éviter que le produit redevienne un « tout-en-un »
sans centre de gravité.

## Niveaux

| Niveau | Définition | Conséquence |
|---|---|---|
| **Cœur validé** | Chemin central du produit, couvert par les tests et/ou le benchmark agentique | Une régression est bloquante pour la release |
| **Étendu** | Fonctionnalité stable et testée, mais périphérique au cœur ; dépend d'un provider, du matériel ou d'un service externe | Supportée, mais pas un argument de vente principal |
| **À revérifier** | Dépendance ou validation manquante ; l'état réel est visible dans l'UI ou `glm doctor` | Ne pas la présenter comme une capacité garantie |
| **Retiré** | Supprimé du code et des interfaces ; conservé seulement dans l'historique et les migrations | Aucun engagement de support |

## Matrice

| Module | Niveau | Preuve / statut | Notes |
|---|---|---|---|
| Chat multi-provider | Cœur validé | Tests Rust/Vitest, streaming, tool-calling, budgets | Ollama, OpenAI-compatible, Anthropic, Gemini |
| Missions internes | Cœur validé | Suite Rust complète, benchmark 5/5 sur DeepSeek (mono-modèle), runner multi-modèles, runs répétés et dépôts réels, reprise, worktrees, vérification | Le différenciateur principal ; tâches indépendantes en parallèle bornées par le parallélisme des sous-agents |
| Flotte d'agents | Cœur validé | 17 adaptateurs, 17 validés par la sonde réelle | Amp, Cursor, Kiro et Plandex retirés en 2.22.4, Aider en 2.22.5, Hermes en 2.22.9 |
| Studio Git/fichiers | Cœur validé | Tests Rust, E2E, axe 0 | Éditeur, diffs, branches, blame, stash |
| MCP | Cœur validé | 9 serveurs par défaut, stdio/HTTP/SSE ; `search_tools` hybride BM25 + embeddings `nomic-embed-text` (repli local, RRF) | Client générique conservé |
| Compétences | Cœur validé | 36 compétences builtin, import, plugins | Correspondance lexicale |
| Documents & RAG | Cœur validé | Tests Rust, FTS5 + vecteurs, RRF | Ingestion multi-formats ; index de code Tree-sitter `code_index`/`code_search` (Rust, Python, JS/TS/TSX, Go) |
| Mémoire | Cœur validé | Tests Rust, embeddings, rappel hybride | — |
| Coûts & budgets | Cœur validé | Registre d'orchestration, tests, `glm doctor` | Budgets quotidiens et coûts par mission |
| Approbations & sécurité | Cœur validé | Sandbox, approbations, détection d'injection, journal d'audit filtrable | Fail-closed |
| Sauvegardes & restauration | Cœur validé | `.glmbackup` chiffrés age (phrase secrète), vérification, round-trip, anciens ZIP v1 lisibles | — |
| Computer Use | Cœur validé | Wayland/KDE, ydotool, `glm doctor` | Surface à haut risque, appels approuvés |
| CLI `glm` & doctor | Cœur validé | Tests CLI, `glm doctor` | Diagnostic, benchmark, plugins, conversations |
| Plugins déclaratifs | Cœur validé | Tests, guide, exemple | Le moteur est cœur ; les exemples sont à revérifier |
| Bots compagnons (18) | Étendu | Tests, presets | Couche persona/spécialisation ; hors benchmark agentique |
| Connecteurs (15) | Étendu | État par service, tests existants | OAuth/dépendances ; ex. WhatsApp demande une dépendance |
| Automatisations | Étendu | Tests, planification | Pas de benchmark |
| Voix (Piper, dictée) | Étendu | Tests, `glm doctor` | Dépend du matériel et des modèles locaux |
| Galerie d'images | Optionnel (plugin) | Tests, génération locale/cloud | Vue et réglages masqués sans plugin `gallery` (`plugins-optionnels/gallery`) ; dépend du matériel ou du provider |
| Import/export de conversations | Étendu | Tests, formats ChatGPT/Claude/GLM | — |
| Serveur local compatible OpenAI | Étendu | Tests, `/health`, `/v1/*` | Surface d'intégration, pas le cœur agentique |
| Adaptateurs de la Flotte | Cœur validé | 17/17 validés par la sonde réelle ; 4 agents à compte éditeur, Aider et Hermes retirés | `glm doctor agents --deep` met à jour le statut par agent |
| Benchmark Flotte | Cœur validé | `glm benchmark agents` : 5 fixtures + 4 dépôts réels, proxy de coût/jetons, diff et intégrité | Résultats dans `benchmarks/results/fleet-*.json` |
| Connecteurs avec dépendance manquante | À revérifier | État visible dans Connexions et `glm doctor` | Ne pas promettre « prêt à l'emploi » |
| Plugins d'exemple | À revérifier | `examples/plugin-hello` | Démonstration du format, pas un module produit |
| YouTube & Studio vidéo | Retiré | Retiré en 2.18.1 (introduit en 2.14.0) | Conservé dans l'historique Git et les migrations |
| Suite ArtCraft | Retiré | Retirée en 2.18.1 (réintroduite en 2.16.8) | Le client MCP générique reste disponible |

## Comment lire les statuts

- **Flotte** : la fiche d'un adaptateur affiche `Validé (sonde)` ou `Non testé` ;
  le filtre « Validés (sonde) » isole les adaptateurs réellement sondés.
- **Journal d'audit** : Réglages → Journal d'audit réunit les événements système
  (catalogue, approbations), les appels d'outils récents et les événements des
  connecteurs, avec filtre « Sécurité & refus ».
- **`glm doctor`** : montre les binaires, les connecteurs, les serveurs MCP, les
  outils et les avertissements de l'environnement.
- **`glm doctor agents --deep`** : sonde chaque binaire et persiste le statut par
  agent (`fleet.agentProbe.<id>`).
- **Benchmark** : le rapport JSON indique précisément ce qui est mesuré. Un
  module absent du benchmark est « étendu » ou « à revérifier », pas « validé ».
- **Mode d'interface** : Réglages → Apparence → Interface (Essentiel/Avancé).
  Essentiel masque les cinq vues étendues (Botothèque, Conversation,
  Connexions, Automatisations, Galerie) et les groupes correspondants de la
  palette ; Avancé les affiche avec le badge « Étendu ». Le choix est persisté
  localement.
- **Modèles locaux (16 Go RAM / 6 Go VRAM)** : `gemma4:e2b` (4,6B, vision +
  audio + outils) valide le planificateur **5/5** en 33,4 s (sans thinking) et
  corrige `bug-fix` en 193,6 s (212,9 s au benchmark, 3 sous-agents, tests
  déterministes OK et verdict LLM PASS depuis le correctif 2.22.11 du
  vérificateur JSON) ; `lfm3:1.7b` (1,7B, chat/outils) passe le planificateur
  **5/5** en 122,2 s avec `think:false` (parsing tolérant 2.22.13) mais
  dépasse 600 s en mission `bug-fix` ; `nomic-embed-text` pour les embeddings.
  Le thinking est réglable par modèle (`Auto` / `Désactivé` / `Activé`) et
  `glm doctor` privilégie les modèles validés pour le planificateur.
  Le doctor et le repli de chat choisissent le plus grand modèle
  qui tient dans ~60 % de la VRAM (6 Go → 4B, 12 Go → 9B, 24 Go → 14B,
  32 Go → 32B) ; les modèles < 2B sont signalés « chat seul » et refusés pour
  les missions. Le sélecteur masque embeddings/projections et signale les
  modèles locaux au-delà de 3 Go ; l'onboarding avertit ; le repli de chat
  ignore les non-chat.

## Règle de produit

Une nouvelle fonctionnalité qui n'entre pas dans une catégorie claire reste
**à revérifier** et ne doit pas être présentée comme cœur. Une fonctionnalité
du cœur qui perd sa couverture de tests ou de benchmark redescend de niveau.
Le retrait de YouTube/Studio vidéo et d'ArtCraft (2.18.1) a servi de première
application de cette règle : on retire avant de diluer.

## Références

- [ADAPTERS.md](ADAPTERS.md) : registre généré des 17 adaptateurs et de leur
  validation par la sonde réelle.
- [BENCHMARK.md](BENCHMARK.md) : protocole, tâches et résultats.
- [DECISIONS.md](DECISIONS.md) : décisions D061 (retrait) et D062 (périmètre).
