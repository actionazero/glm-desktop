# Résultats du benchmark agentique

Ces fichiers sont produits par `glm-agent-benchmark` (voir
[`docs/BENCHMARK.md`](../../docs/BENCHMARK.md)). Ils contiennent les métriques
par tâche, les rapports de mission et les fichiers protégés modifiés ; aucune
clé API n'est incluse.

- `deepseek-chat-before-fixes.json` : première passe complète (3/5, 284,9 s,
  0,2838 $, 56 approbations), avant les corrections de diffs générés, de
  vérificateur et de consigne de création de fichiers.
- `deepseek-chat.json` : passe complète après ces corrections (5/5, 182,5 s,
  0,1624 $, 37 approbations).
- `matrix-bug-fix.json` : première matrice réelle à deux cibles sur `bug-fix`
  (DeepSeek `deepseek-flash` 1/1 en 19,0 s ; Ollama local
  `qwen3.5-9b-ud-iq3_xxs:latest` 0/1, timeout de 300 s). Le modèle 9B a été
  retiré depuis.
- `minicpm5-2b-bug-fix.json` : run local `minicpm5-2b-q4_k_m:latest` sur
  `bug-fix` à 300 s, en échec (423,2 s, timeout). Un premier run à 300 s avait
  réussi en 240,1 s (non sauvegardé) : la variance est réelle.
- `minicpm5-2b-repeat.json` : deux runs du même modèle à 900 s, 2/2 (820,1 s
  puis 335,4 s, moyenne 577,7 s), produit avec `--repeat 2`.
- `qwen3.5-0.8b-bug-fix.json` : test complémentaire après la 2.20.0 avec
  `qwen3.5-0.8b-bf16:latest` sur `bug-fix` à 300 s. Échec en 470,9 s :
  « réponse vide du planificateur », 0 sous-agent. Un appel `glm chat` simple
  a répondu `OK` (353 tokens de prompt, 69 d'évaluation) : le 0,8B est
  utilisable en chat, pas pour les missions.
- `qwen3.5-4b-bug-fix-repeat.json` : deux runs de `qwen3.5:4b` sur `bug-fix`
  à 900 s, **2/2** (348,9 s puis 432,4 s, moyenne 390,7 s). C'est le modèle
  retenu pour les missions sur la configuration 16 Go RAM / 6 Go VRAM.
- `qwen3.5-4b-full.json` : suite complète de `qwen3.5:4b` à 900 s, **5/5**
  en 2 443,7 s (bug-fix 509,4 s, document 380,7 s, audit 595,1 s, research
  355,2 s, long-mission 603,2 s).
- `qwen3.5-0.8b-guard.json` : vérification du garde-fou 2.21.0 sur
  `qwen3.5-0.8b-bf16` : échec en 0,0 s avec le message « trop petit pour
  planifier une mission fiable », sans appel au planificateur.

La base réelle n'est jamais modifiée : le runner en copie une lecture seule et
redirige `XDG_DATA_HOME`.

Une **matrice multi-modèles** se produit avec `--target <provider> <modèle>`
(répétable) ; le JSON contient alors `comparison` et les rapports complets par
cible. `--repeat N` agrège plusieurs runs par cible (succès par run, moyenne,
total) et `--repo` exécute un dépôt réel avec `--goal`/`--verify`/`--protect`.
Les exécutions sont séquentielles et isolées (une copie de base par cible ou
par run). Voir [`docs/BENCHMARK.md`](../../docs/BENCHMARK.md#multi-modèles).
- `fleet-2.22.6.json` : benchmark reproductible de la Flotte
  (`glm benchmark agents`), 18 agents × 5 tâches réelles (`bug-fix`,
  `long-mission`, `feature`, `document`, `audit`) : **90/90 réussis** (100 %),
  0 échec de vérification, 0 fichier protégé modifié, 829,1 s cumulées. Pi est
  le plus rapide (3,6 s/tâche en moyenne), OpenClaw le plus lent (22,1 s).
  Voir [`docs/BENCHMARK.md`](../../docs/BENCHMARK.md#benchmark-de-la-flotte-glm-benchmark-agents).
- `fleet-real-itsdangerous.json`, `fleet-real-more-itertools.json`,
  `fleet-real-sqlparse.json`, `fleet-real-chalk.json` : campagne 2.22.7 sur
  4 dépôts réels (18 agents × 4 dépôts = 72 runs, timeout 180 s) : **71/72**
  réussis, 0 fichier protégé modifié, 1270,3 s, 3,1574 $ de coût suivi
  (OpenRouter annoncé + DeepSeek estimé), 7,95 M jetons d'entrée dont 89 % en
  cache. Seul échec : Gemini CLI en timeout sur `more-itertools`. Détail et
  lecture du coût dans [`docs/BENCHMARK.md`](../../docs/BENCHMARK.md#dépôts-réels-2227).
- `planner-lfm3-1.7b.json`, `planner-gemma4-e2b.json` : validations réelles
  du planificateur local (2.22.9) sur les 5 objectifs : `gemma4:e2b` **5/5**
  en 62,8 s cumulées ; `lfm3:1.7b` **4/5** en 204,6 s (research en échec).
- `lfm3-1.7b-bug-fix.json` : mission locale `bug-fix` avec `lfm3:1.7b` comme
  planificateur et worker, timeout 600 s : échec (638,1 s, 2 sous-agents).
- `gemma4-e2b-bug-fix.json` : mission locale `bug-fix` avec `gemma4:e2b`
  comme planificateur et worker, timeout 600 s : correction réussie et tests
  déterministes OK en 218,4 s (3 sous-agents), mais benchmark compté en échec
  (243,2 s) car le vérificateur LLM a renvoyé un JSON invalide.
- `lfm3-1.7b-worker-gemma4-planner-bug-fix.json` : mission `bug-fix` avec
  `lfm3:1.7b` comme worker et `gemma4:e2b` comme planificateur, timeout 300 s :
  échec (308,2 s, 2 sous-agents), le worker lfm3 reste trop lent en boucle
  d'outils.
