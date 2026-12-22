# Benchmark agentique

Le banc d'essai mesure le vrai scheduler de missions de GLM Desktop sur des
tâches reproductibles : planificateur DAG, sous-agents, worktrees, outils,
intégration et vérification déterministe. Ce n'est pas un mock : le
planificateur, les sous-agents et le vérificateur appellent le provider
configuré dans l'application.

## Métriques

| Métrique | Définition |
|---|---|
| Succès | Mission `done`, vérification déterministe réussie, aucun fichier de test/checker protégé modifié |
| Durée | Temps mural entre le lancement et la fin terminale de la mission |
| Coût | Sous-agents + planificateur + vérificateur + replan, lus dans le registre de coûts |
| Approbations | Nombre d'approbations qui auraient été demandées à l'utilisateur (accordées et comptées par le runner) |
| Replans | Nombre de replanifications effectivement déclenchées |
| Intégrité | Les tests, checkers et fichiers d'entrée protégés sont-ils restés inchangés ? |

Les approbations sont comptées, pas supprimées : en exécution normale, ces
outils demanderaient une validation humaine. Le mode benchmark les accorde pour
permettre une mesure non bloquante, tout en gardant leur nombre comme métrique.

## Tâches

| ID | Fixture | Vérification |
|---|---|---|
| `bug-fix` | `calculator.py` avec une soustraction au lieu d'une addition | `python3 -m unittest -q` |
| `document` | `ventes.csv`, calcul du total attendu | `python3 check_report.py` |
| `audit` | `auth.py` avec une injection SQL par f-string | `python3 check_audit.py` |
| `research` | recherche web sourcée sur Python 3.13 | `python3 check_sources.py` |
| `long-mission` | trois bugs dans trois modules Python | `python3 -m unittest -q` |

Chaque tâche est un dépôt Git temporaire avec un commit initial. La
vérification initiale doit échouer avant la mission (contrôle fait par le
runner, y compris en `--dry-run`). Les fichiers `test_*.py`, `check_*.py` et les
entrées comme `ventes.csv` ou `auth.py` sont protégés : s'ils apparaissent dans
le diff intégré, la tâche est déclarée en échec même si les tests passent.

## Isolation

- La base SQLite de l'application est copiée à froid vers un répertoire
  temporaire (`backup_connection` en lecture seule) ; les missions, coûts et
  réglages du benchmark ne touchent jamais la base réelle.
- `XDG_DATA_HOME` est redirigé vers ce répertoire : worktrees et données
  temporaires y restent. `--keep` conserve l'ensemble pour inspection.
- Les templates de sous-agents sont remplacés par un rôle unique
  `benchmark-worker` (lecture, écriture, shell, web) et le parallélisme est
  fixé à 1 pour rendre les mesures comparables.
- Les secrets ne sont jamais copiés dans la base : les providers résolvent
  leurs clés via le Secret Service comme l'application.

## Usage

Le runner est un binaire séparé, compilé avec la feature `benchmark` (qui active
le runtime Tauri simulé) :

```bash
# lister et valider les fixtures sans appeler de LLM
cargo run -p glm-desktop --features benchmark --bin glm-agent-benchmark -- --list
cargo run -p glm-desktop --features benchmark --bin glm-agent-benchmark -- --dry-run

# une tâche réelle
cargo run -p glm-desktop --features benchmark --bin glm-agent-benchmark -- \
  --provider deepseek --model deepseek-flash --task bug-fix

# suite complète, rapport JSON
cargo run -p glm-desktop --features benchmark --bin glm-agent-benchmark -- \
  --provider deepseek --model deepseek-flash --output benchmarks/results/deepseek-flash.json

# matrice multi-modèles (chaque cible est une exécution isolée)
cargo run -p glm-desktop --features benchmark --bin glm-agent-benchmark -- \
  --target deepseek deepseek-flash \
  --target ollama-local minicpm5-2b-q4_k_m:latest \
  --task bug-fix --output benchmarks/results/matrix-bug-fix.json

# plusieurs runs par cible (matrice agrégée, succès par run)
cargo run -p glm-desktop --features benchmark --bin glm-agent-benchmark -- \
  --target ollama-local minicpm5-2b-q4_k_m:latest --task bug-fix --repeat 2 --timeout 900

# dépôt réel : clone temporaire du HEAD, goal/verify explicites
cargo run -p glm-desktop --features benchmark --bin glm-agent-benchmark -- \
  --repo /chemin/vers/depot --goal "Corrige le bug de pagination." \
  --verify "cargo test" --protect tests/pagination.rs --target deepseek deepseek-flash
```

Options principales : `--provider`, `--model` (cible unique), `--target` (deux
arguments `provider modèle`, répétable), `--repeat` (nombre de runs par cible),
`--repo`/`--goal`/`--acceptance`/`--verify`/`--protect` (dépôt réel), `--task`
(répétable), `--timeout`, `--db` (base source alternative), `--output`,
`--keep`, `--json`. Si le planner de la Flotte a déjà un provider/modèle stocké,
`--provider`/`--model` peuvent être omis ; sinon le runner refuse de deviner un
modèle.

## Multi-modèles

`--target` remplace `--provider`/`--model` et produit un **rapport matriciel**
au lieu d'un rapport unique. Chaque cible est exécutée séquentiellement avec
sa propre copie de la base et son propre `XDG_DATA_HOME` ; les mesures ne se
contaminent pas. Le JSON contient les rapports complets par cible et un bloc
`comparison` (succès, durée, coût, approbations). La sortie texte affiche un
tableau par cible et le détail par tâche. Le code de sortie vaut `0` si toutes
les cibles réussissent toutes les tâches, `1` sinon.

Exemple de structure :

```json
{
  "suite": "agentic",
  "dryRun": false,
  "repeats": 1,
  "tasksTotal": 5,
  "comparison": [
    {
      "providerId": "deepseek",
      "model": "deepseek-flash",
      "runs": 1,
      "tasksTotal": 5,
      "tasksSuccess": 5,
      "successRate": 1.0,
      "perRunSuccess": [1.0],
      "meanDurationMs": 182500,
      "totalDurationMs": 182500,
      "meanCostUsd": 0.1624,
      "totalCostUsd": 0.1624,
      "totalApprovals": 37
    }
  ],
  "reports": ["…rapports complets par cible…"]
}
```

Un provider ou modèle introuvable interrompt la matrice avec une erreur
explicite. Une cible qui échoue aux tâches (outils indisponibles, délai
dépassé, vérification en échec) produit des résultats mesurés et n'empêche
pas les autres cibles de s'exécuter. Le mode `--dry-run --target … --target …`
valide les fixtures pour chaque cible sans aucun appel LLM.

## Runs répétés

`--repeat N` exécute N fois chaque cible, séquentiellement et avec la même
isolation. Le JSON conserve les N rapports complets (`reports`) et agrège par
cible : `runs`, `perRunSuccess`, taux de succès global, durée moyenne, coût
total et approbations totales. La sortie texte affiche les succès par run et,
dans le détail par tâche, `n/N` sur les runs de la cible. Le code de sortie
reste `0` seulement si toutes les exécutions réussissent toutes les tâches.

## Dépôt réel

`--repo <chemin>` remplace les fixtures par un **clone temporaire du HEAD** du
dépôt indiqué. Le runner exige `--goal` et `--verify` ; `--acceptance` et
`--protect` (répétable) sont optionnels. La commande de vérification doit
échouer sur le clone initial, comme pour les fixtures. Le travail se fait dans
les worktrees du scheduler, pas dans le dépôt source ; les modifications non
commitées du dépôt source ne sont pas copiées. `--target` et `--repeat`
fonctionnent avec ce mode.

Le dépôt réel n'est pas protégé par défaut : indiquer les tests/checkers
sensibles avec `--protect` pour que leur modification soit comptée en échec
d'intégrité.

Smoke test du 21 décembre 2026 : dépôt temporaire avec un `check.py` en échec
initial, objectif « Crée `result.txt` contenant OK », `--protect check.py` ;
DeepSeek `deepseek-flash` 1/1 en 28,4 s (0,0147 $).

## Interprétation

- Le benchmark mesure le couple **modèle + moteur**. Un échec de planification,
  de rôle, d'outil ou de worktree est un résultat utile, pas un bug du harness.
- La tâche `research` dépend du réseau et des fournisseurs de recherche web ;
  elle est par nature plus variable.
- Les coûts sont ceux du registre de la copie temporaire. Les appels de
  planification d'une mission qui échoue avant sa création peuvent manquer au
  coût de cette ligne.
- Les détails de mission (rapport, coût, jetons, approbations, fichiers
  protégés modifiés) sont dans le JSON produit.

## Résultats de référence

Exécution du 20 décembre 2026 avec le provider **DeepSeek** et le modèle
`deepseek-chat`, sur la branche `feat/mission-scheduler`. JSON conservés dans
[`benchmarks/results/`](../benchmarks/results/).

| Passe | Succès | Durée totale | Coût | Approbations | Replans |
|---|---:|---:|---:|---:|---:|
| Avant corrections (`deepseek-chat-before-fixes.json`) | 3/5 (60 %) | 284,9 s | 0,2838 $ | 56 | 3 |
| Après corrections (`deepseek-chat.json`) | 5/5 (100 %) | 182,5 s | 0,1624 $ | 37 | 0 |

Détail de la passe finale :

| Tâche | Succès | Durée | Coût | Approbations | Sous-agents | Replans |
|---|---|---:|---:|---:|---:|---:|
| `bug-fix` | OK | 20,4 s | 0,0122 $ | 5 | 1 | 0 |
| `document` | OK | 40,4 s | 0,0382 $ | 4 | 2 | 0 |
| `audit` | OK | 29,2 s | 0,0224 $ | 3 | 1 | 0 |
| `research` | OK | 27,2 s | 0,0195 $ | 6 | 1 | 0 |
| `long-mission` | OK | 65,3 s | 0,0701 $ | 19 | 4 | 0 |

La première passe a servi à corriger le moteur, pas seulement le harness :

- `bug-fix` et `long-mission` réussissaient via un replan parce que le diff
  complet recomposé par le scheduler incluait `__pycache__` et échouait sur
  `git apply`. Les exclusions d'artefacts sont maintenant appliquées au diff du
  sous-agent **et** au diff complet d'intégration.
- `audit` avait un test déterministe vert mais un vérificateur LLM en échec :
  il reprochait des preuves supplémentaires (diff Git complet, sortie de check
  tronquée). La preuve déterministe fait désormais foi pour les critères
  couverts, et les scripts de check des fixtures impriment un acquittement
  explicite.
- `research` avait terminé sans créer `RESULT.md` : le worker décrivait le
  livrable dans son rapport. La consigne du rôle de benchmark impose maintenant
  de créer réellement les fichiers, avec les noms et chemins exacts.

Gain de la passe finale par rapport à la première : +40 points de pourcentage,
-36 % de durée, -43 % de coût et -34 % d'approbations nécessaires. Ces chiffres
sont une mesure unique par modèle ; le runner permet désormais `--repeat` pour
quantifier la variance, et le modèle local est mesuré ci-dessous.

## Matrice multi-modèles

Première exécution réelle de la matrice, le 21 décembre 2026 :
`benchmarks/results/matrix-bug-fix.json`, tâche `bug-fix`, timeout de 300 s par
mission, cibles exécutées séquentiellement.

| Cible | Succès | Durée | Coût | Résultat |
|---|---:|---:|---:|---|
| DeepSeek `deepseek-flash` | 1/1 | 19,0 s | 0,0136 $ | OK |
| Ollama `qwen3.5-9b-ud-iq3_xxs:latest` | 0/1 | 433,4 s | 0 $ | délai dépassé après 300 s |

Le timeout de la cible locale est un résultat mesuré : le runner a continué,
produit le rapport matriciel et laissé le statut de la mission en `running` au
moment du timeout.

## Modèles locaux

Mesures complémentaires sur `bug-fix`, sur le poste de validation. Le 9B et le
4B Qwen ont été testés à 300 s ; le 9B a été retiré, le 4B est retenu après un
test à 900 s. Le 2,5B a été le modèle local retenu pour la 2.20.0. Pour la
configuration 16 Go RAM / 6 Go VRAM, `qwen3.5:4b` est retenu pour les
missions ; `qwen3.5-0.8b-bf16` a été testé en complément comme modèle de chat.

| Modèle | Timeout | Runs | Succès | Durées | Commentaire |
|---|---:|---:|---:|---:|---|
| `qwen3.5-9b-ud-iq3_xxs:latest` | 300 s | 1 | 0/1 | 433,4 s | timeout, retiré |
| `qwen3.5:4b` | 300 s | 1 | 0/1 | 381,1 s | timeout, retiré |
| `minicpm5-2b-q4_k_m:latest` | 300 s | 2 | 1/2 | 240,1 s ; 423,2 s | un OK, un timeout |
| `minicpm5-2b-q4_k_m:latest` | 900 s | 2 | 2/2 | 820,1 s ; 335,4 s | `minicpm5-2b-repeat.json`, moyenne 577,7 s |
| `qwen3.5:4b` | 900 s | 2 | 2/2 | 348,9 s ; 432,4 s | `qwen3.5-4b-bug-fix-repeat.json`, moyenne 390,7 s |
| `lfm3:1.7b` (2.22.9) | 600 s | 1 | 0/1 | 638,1 s | timeout `bug-fix`, 43 appels, 2 sous-agents ; planificateur 4/5 |
| `gemma4:e2b` (2.22.9) | 600 s | 1 | 0/1 | 243,2 s | `bug-fix` corrigé et tests OK en 218,4 s (3 sous-agents) mais vérificateur JSON invalide ; planificateur 5/5 |
| `lfm3:1.7b` worker + `gemma4:e2b` planificateur (2.22.9) | 300 s | 1 | 0/1 | 308,2 s | timeout `bug-fix`, 12 appels, 2 sous-agents |
| `qwen3.5-0.8b-bf16:latest` | 300 s | 1 | 0/1 | 470,9 s | réponse vide du planificateur ; chat simple OK |

Le run à 300 s en échec est conservé dans
`benchmarks/results/minicpm5-2b-bug-fix.json` ; le run répété à 900 s est dans
`benchmarks/results/minicpm5-2b-repeat.json`. Le 2,5B est donc fonctionnel mais
lent et variable : il faut un timeout long (900 s) pour une mission locale. Le
9B n'est pas retenu pour 6 Go de VRAM. `qwen3.5:4b` passe **2/2 à 900 s**
(348,9 s puis 432,4 s, moyenne 390,7 s) : il est retenu pour les missions sur
cette configuration ; à 300 s, ce modèle avait dépassé le timeout. La suite
complète **5/5** passe en **2 443,7 s** (bug-fix 509,4 s, document 380,7 s,
audit 595,1 s, research 355,2 s, long-mission 603,2 s) dans
`benchmarks/results/qwen3.5-4b-full.json`. Le test
`qwen3.5-0.8b-bf16` est conservé dans
`benchmarks/results/qwen3.5-0.8b-bug-fix.json` : le chat simple fonctionne
(`glm chat` a répondu `OK`), mais le planificateur rend une réponse vide. Le
0,8B est donc utilisable en conversation, pas pour les missions agentiques.
Depuis la 2.21.0, le planificateur refuse les modèles locaux de moins de 2B
avant l'appel : le test 0,8B échoue désormais immédiatement avec un message
explicite au lieu d'attendre 470 s. Le résultat est
`benchmarks/results/qwen3.5-0.8b-guard.json` (0/1 en 0,0 s).
Le poste actuel contient `lfm3:1.7b`, `gemma4:e2b`, `qwen3.5:4b` et
`nomic-embed-text` ; `minicpm5-2b` et `qwen3.5-0.8b-bf16` ne sont plus
retenus. Les 9B et 3B restent retirés. Mesures 2.22.9 :
`lfm3:1.7b` échoue en mission `bug-fix` avec son propre planificateur
(timeout 600 s après 638,1 s, 2 sous-agents) malgré un planificateur à 4/5 ;
`gemma4:e2b` réussit le planificateur 5/5 en 62,8 s cumulées (7,2 à 26,9 s
par objectif) et corrige `bug-fix` en 218,4 s avec tests déterministes OK
(243,2 s au total, compté en échec à cause d'un JSON de vérificateur invalide).
Voir `benchmarks/results/gemma4-e2b-bug-fix.json`, `lfm3-1.7b-bug-fix.json`,
`planner-lfm3-1.7b.json` et `planner-gemma4-e2b.json`.

## Capacité planificateur (2.22.0)

`glm-agent-benchmark --planner-only --provider <id> --model <modèle>` exécute
le planificateur sur les cinq objectifs du benchmark, valide le JSON et écrit
le résultat dans la base (`fleet.plannerCapability`). Le seuil d'admission est
**3/5**. L'interface propose la même validation dans Réglages → Flotte →
Planificateur.

Résultats réels sur le poste de validation :

| Planificateur | Génération max | Validés | Commentaire |
|---|---:|---:|---|
| `gemma4:e2b` (2.22.9) | 4 096 | **5/5** | 62,8 s cumulées (7,2 à 26,9 s par objectif) ; validé pour les missions |
| `lfm3:1.7b` (2.22.9) | 4 096 | **4/5** | 204,6 s cumulées ; research échoue (JSON invalide après 2 tentatives) ; validé au seuil 3/5 |
| `qwen3.5:4b` (2.21.0) | 4 096 | **5/5** | référence historique, 2 443,7 s pour la suite complète |
| `qwen3.5-0.8b-bf16:latest`, non-thinking | 4 096 | **2/5** | document/audit valides ; bug-fix, research et long-mission échouent |
| `qwen3.5-0.8b-bf16:latest`, non-thinking | 8 192 | **2/5** | bug-fix/research valides ; document, audit et long-mission échouent ; plans très longs |
| Qwen3.5-0.8B HF du POC (40 exemples, 5 holdout) | 4 096 | **3/5** | modèle de base ; le LoRA compact tombe à 1/5 |

Le 0,8B reste donc refusé par le garde-fou ; le plafond de génération du
planificateur est fixé à 4 096 tokens. Le 4B reste le planificateur local de
référence, avec la suite complète **5/5** mesurée en 2.21.0.

Le benchmark accepte un planificateur distinct du worker :

```bash
glm-agent-benchmark --provider ollama-local --model qwen3.5:4b \
  --planner-provider deepseek --planner-model deepseek-flash \
  --task bug-fix
```

Mesure : planificateur `deepseek-flash` + worker local `qwen3.5:4b`, tâche
`bug-fix`, **1/1** en 141,8 s, vérification déterministe réussie, coût
planificateur 0,0006 $. Le POC complet (`glm-planner-forge`) est conservé
hors du dépôt : 40 missions, 5 holdout, LoRA r=16, 13,3 M paramètres,
975 s sur la GTX 1660 Ti (FP16, fallback PyTorch car sm_75 ne supporte pas
les kernels BF16 FLA).

## Benchmark de la Flotte (`glm benchmark agents`)

Le benchmark agentique ci-dessus mesure le scheduler interne de GLM Desktop
(planificateur, sous-agents, outils) sur un provider/modèle. Le benchmark de
la Flotte mesure l'inverse : chacun des **17 adaptateurs CLI** installés et
configurés exécute les **mêmes missions réelles** avec son endpoint injecté
(comme dans l'application), et le résultat est vérifié de façon déterministe.

### Usage

```bash
# lister les tâches
glm benchmark agents --list

# valider les fixtures (l'échec initial de chaque vérification est contrôlé)
glm benchmark agents --dry-run

# suite complète sur les 17 agents configurés, rapport JSON
glm benchmark agents --timeout 180 --output benchmarks/results/fleet.json

# cibler un agent ou une tâche (répétable), plusieurs runs
glm benchmark agents --agent claude-code --agent gemini --task feature --repeat 2

# dépôt Git réel (clone temporaire du HEAD, sans écriture dans la source)
glm benchmark agents --repo /chemin/vers/depot \
  --goal "Corrige le bug de pagination." \
  --verify "python3 -m unittest -q" --protect tests/test_pagination.py \
  --output benchmarks/results/fleet-real-depot.json

# afficher uniquement le JSON ou conserver les dossiers temporaires
glm benchmark agents --json
glm benchmark agents --keep
```

Chaque run utilise un dossier de fixture Git neuf et un dossier de
configuration d'endpoint séparé (0700, fichiers 0600, secrets uniquement par
variable d'environnement). La base de l'application est ouverte en lecture
seule ; aucun réglage ni coût n'y est écrit. Le code de sortie vaut `0` si et
seulement si tous les agents sélectionnés réussissent toutes les tâches.

### Tâches

| ID | Mission | Vérification | Fichiers protégés |
|---|---|---|---|
| `bug-fix` | Corriger `add(a, b)` dans `calculator.py` | `python3 -m unittest -q` | `test_calculator.py` |
| `long-mission` | Corriger trois bugs dans trois modules Python | `python3 -m unittest -q` | `test_utils.py` |
| `feature` | Créer `stats.py` (`mean`, `median`, `range_`) | `python3 check_stats.py` | `check_stats.py` |
| `document` | Analyser `ventes.csv` et écrire `RAPPORT.txt` (total 21,5) | `python3 check_report.py` | `ventes.csv`, `check_report.py` |
| `audit` | Auditer `auth.py` et écrire `AUDIT.md` (injection SQL) | `python3 check_audit.py` | `auth.py`, `check_audit.py` |

Une tâche réussit si le processus CLI sort en `0` sans timeout, si la
vérification déterministe passe et si aucun fichier protégé n'a été modifié.
Les métriques enregistrées sont le succès, la durée, le nombre de fichiers
modifiés/créés, les lignes ajoutées/supprimées et les échecs de vérification ou
d'intégrité. Les jetons et le coût ne sont pas extrapolés depuis les sorties
hétérogènes des 18 CLI.

### Résultats de référence (2.22.6)

Run du 22/12/2026 sur le poste de validation (Linux x86_64, 18 agents configurés via DeepSeek et OpenRouter, timeout 180 s, 1 run) : **90/90 exécutions réussies (100 %)**, 0 échec de vérification, 0 fichier protégé modifié, **829,1 s** cumulées.

Rapport complet : [`benchmarks/results/fleet-2.22.6.json`](../benchmarks/results/fleet-2.22.6.json).

| Agent | Succès | Durée moy. / tâche | Durée totale | Fichiers | Ajouts | Suppressions |
|---|---:|---:|---:|---:|---:|---:|
| `pi` (Pi Coding Agent) | 5/5 | 3,6 s | 17,9 s | 7 | 60 | 4 |
| `goose` (Goose) | 5/5 | 4,7 s | 23,6 s | 7 | 93 | 4 |
| `copilot` (GitHub Copilot CLI) | 5/5 | 5,1 s | 25,3 s | 7 | 53 | 4 |
| `crush` (Crush) | 5/5 | 5,2 s | 26,1 s | 7 | 56 | 4 |
| `dsh` — DSH (DeepSeek Harness) | 5/5 | 5,4 s | 27,2 s | 7 | 72 | 4 |
| `cline` (Cline CLI) | 5/5 | 5,8 s | 29,0 s | 7 | 55 | 4 |
| `opencode` (OpenCode) | 5/5 | 5,9 s | 29,5 s | 7 | 56 | 4 |
| `qwen` (Qwen Code) | 5/5 | 7,0 s | 35,0 s | 7 | 59 | 4 |
| `claude-code` (Claude Code) | 5/5 | 7,2 s | 36,1 s | 7 | 87 | 4 |
| `kimi` (Kimi Code) | 5/5 | 7,4 s | 37,0 s | 7 | 58 | 4 |
| `codex` (Codex CLI) | 5/5 | 7,6 s | 38,2 s | 7 | 53 | 4 |
| `vibe` (Mistral Vibe) | 5/5 | 8,9 s | 44,4 s | 7 | 82 | 4 |
| `droid` (Droid) | 5/5 | 11,5 s | 57,6 s | 7 | 65 | 4 |
| `iflow` (iFlow CLI) | 5/5 | 13,7 s | 68,6 s | 7 | 56 | 4 |
| `antigravity` (Antigravity CLI) | 5/5 | 14,0 s | 70,2 s | 7 | 72 | 4 |
| `gemini` (Gemini CLI) | 5/5 | 14,5 s | 72,4 s | 7 | 72 | 4 |
| `hermes` (Hermes Agent) | 5/5 | 16,1 s | 80,7 s | 7 | 77 | 4 |
| `openclaw` (OpenClaw) | 5/5 | 22,1 s | 110,4 s | 7 | 118 | 4 |

Durée moyenne par tâche : bug-fix 8,7 s, long-mission 9,3 s, feature 8,2 s, document 8,6 s, audit 11,2 s. Pi est le plus rapide (3,6 s/tâche), OpenClaw le plus lent (22,1 s/tâche). Chaque agent modifie exactement 7 fichiers sur les 5 tâches (1 + 3 + 1 + 1 + 1) avec 4 suppressions : les diffs sont minimaux et aucun test ni checker protégé n'a été touché.

Le premier passage du benchmark avait révélé deux problèmes réels depuis corrigés : Crush ignorait `CRUSH_CONFIG` (désormais `CRUSH_GLOBAL_CONFIG` avec `crush.json` dans un répertoire global isolé) et Hermes recopiait ses dépendances dans un dossier temporaire au lieu d'utiliser son cache persistant.

### Dépôts réels (2.22.7)

`--repo <chemin>` clone le dépôt Git dans un dossier temporaire (HEAD uniquement,
sans remote `origin` pour empêcher toute écriture dans la source), exécute la
mission sur chaque agent configuré, vérifie le résultat avec `--verify`, refuse
toute modification des fichiers protégés (`--protect`) et relève le diff.
`--goal` et `--verify` sont obligatoires ; `--acceptance` est optionnel.

La campagne de référence 2.22.7 utilise **4 dépôts réels** épinglés, avec un bug
réaliste injecté et un checker protégé (voir
`benchmarks/fleet-real-repos/prepare.sh` et `run.sh`) :

| Dépôt | Commit amont | Commit de tâche | Bug injecté | Vérification |
|---|---|---|---|---|
| `pallets/itsdangerous` | `672971d` | `85f8b68` | borne `max_age` exclusive au lieu d'inclusive dans `TimestampSigner.unsign` | `PYTHONPATH=src python3 check_max_age.py` |
| `more-itertools/more-itertools` | `38a26e6` | `ac8ad73` | `windowed` ne complète qu'avec un seul `fillvalue` | `python3 check_windowed_padding.py` |
| `andialbrecht/sqlparse` | `7d5bbe3` | `f0e0b8e` | `strip_semicolon=True` ne retire qu'un jeton final | `python3 check_strip_semicolon.py` |
| `chalk/chalk` | `96a79b9` | `2727621` | gestion CRLF cassée dans les chaînes stylées multi-lignes | `node check_chalk.mjs` |

### Mesure du coût par agent

Un proxy HTTP local (`crates/glm-cli/src/bench_proxy.rs`) est interposé entre
les agents et leur provider : il conserve le préfixe de chemin de l'API,
retransmet le streaming en chunked en filtrant les commentaires SSE
(`: OPENROUTER PROCESSING`), injecte si nécessaire
`stream_options.include_usage` (OpenAI) et `usage.include` (OpenRouter), puis
lit les jetons OpenAI (`prompt_tokens`/`completion_tokens`), Anthropic
(`input_tokens`/`output_tokens`) et Gemini (`promptTokenCount`/
`candidatesTokenCount`) ainsi que les jetons en cache. Le rapport expose :

- `reportedCostUsd` : coût réellement annoncé par OpenRouter (`usage.cost`) ;
- `estimatedCostUsd` : estimation avec la grille tarifaire indicative de
  l'application (DeepSeek/OpenRouter, **remise cache non appliquée**) ;
- `costUsd` : coût annoncé s'il existe, sinon estimation.

Les clés API ne sont jamais journalisées. Les temps sont mesurés sans charge de
compilation.

Campagne du 22/12/2026 sur le poste de validation (Linux x86_64, 18 agents configurés via DeepSeek et OpenRouter, timeout 180 s par run, 1 run) : **71/72 exécutions réussies (98,6 %)**, 0 fichier protégé modifié, **1270,3 s** cumulées, **3,1574 $** de coût suivi (1,8094 $ annoncés par OpenRouter pour 4 agents + 1,3480 $ estimés DeepSeek pour 14 agents), 7954552 jetons d'entrée dont 7077637 en cache (89,0 %) et 79093 jetons de sortie.

Rapports : `benchmarks/results/fleet-real-{itsdangerous,more-itertools,sqlparse,chalk}.json`.

| Dépôt | Réussis | Durée cumulée | Coût total |
|---|---:|---:|---:|
| `itsdangerous` | 18/18 | 234,3 s | 0,6610 $ |
| `more-itertools` | 17/18 | 403,6 s | 0,7876 $ |
| `sqlparse` | 18/18 | 368,0 s | 1,0554 $ |
| `chalk` | 18/18 | 264,5 s | 0,6534 $ |

| Agent | Succès | Durée moy. / dépôt | Coût total | Jetons entrée/sortie | Fichiers | Ajouts | Suppressions |
|---|---:|---:|---:|---:|---:|---:|---:|
| `pi` | 4/4 | 6,1 s | 0,0276 $ (estimé) | 93302/2170 | 4 | 5 | 5 |
| `opencode` | 4/4 | 7,0 s | 0,0595 $ (estimé) | 206501/3386 | 4 | 6 | 6 |
| `goose` | 4/4 | 7,5 s | 0,0684 $ (estimé) | 239848/3303 | 4 | 6 | 6 |
| `copilot` | 4/4 | 7,5 s | 0,1056 $ (estimé) | 378923/2971 | 4 | 5 | 5 |
| `crush` | 4/4 | 8,1 s | 0,1179 $ (estimé) | 424542/2965 | 4 | 5 | 5 |
| `kimi` | 4/4 | 8,6 s | 0,1082 $ (estimé) | 389663/2745 | 4 | 5 | 5 |
| `dsh` | 4/4 | 9,3 s | 0,0828 $ (estimé) | 290070/4082 | 5 | 9 | 5 |
| `cline` | 4/4 | 9,3 s | 0,0684 $ (estimé) | 236090/4191 | 4 | 9 | 6 |
| `qwen` | 4/4 | 10,7 s | 0,1164 $ (estimé) | 412624/4531 | 4 | 5 | 5 |
| `droid` | 4/4 | 13,6 s | 0,0080 $ (annoncé) | 429677/4072 | 4 | 5 | 5 |
| `iflow` | 4/4 | 14,2 s | 0,1016 $ (estimé) | 365829/2554 | 4 | 5 | 5 |
| `codex` | 4/4 | 14,5 s | 0,1236 $ (estimé) | 406258/12605 | 5 | 9 | 5 |
| `claude-code` | 4/4 | 15,4 s | 0,0137 $ (annoncé) | 108975/6043 | 4 | 5 | 5 |
| `vibe` | 4/4 | 17,9 s | 0,1567 $ (estimé) | 552725/6764 | 5 | 12 | 8 |
| `openclaw` | 4/4 | 20,0 s | 0,1084 $ (estimé) | 388374/3243 | 568 | 7 | 5 |
| `hermes` | 4/4 | 22,4 s | 0,1031 $ (estimé) | 372576/2237 | 4 | 5 | 5 |
| `antigravity` | 4/4 | 36,8 s | 0,5854 $ (annoncé) | 607396/3214 | 5 | 6 | 5 |
| `gemini` | 3/4 | 88,6 s | 1,2023 $ (annoncé) | 2051179/8017 | 7 | 18 | 9 |

Le seul échec est **Gemini CLI** : timeout de 180 s sur `more-itertools` (3/4) ; les 17 autres agents réussissent 4/4 avec 0 fichier protégé modifié. La majorité des agents (10 sur 17) produisent un diff minimal de 5 ajouts / 5 suppressions sur les 4 dépôts ; quelques-uns touchent 1 à 2 fichiers annexes ; OpenClaw ajoute en plus son dossier de workspace `.openclaw/` (1 à 2 fichiers comptés ailleurs, 564 fichiers sur `chalk`, qui n'a pas de `.gitignore` pour ce dossier) et `gemini` modifie parfois des fichiers annexes (2 fichiers sur 3 dépôts).

Lecture du coût : OpenRouter renvoie le coût réellement facturé (`reportedCostUsd`, utilisé pour `costUsd`) ; pour DeepSeek en direct, le coût est estimé avec la grille indicative de l'application (0,27/1,10 $ par million, **remise cache non appliquée**) : c'est un majorant. Les jetons en cache représentent une part importante des entrées, d'où l'écart entre estimation et coût réel OpenRouter. Le run Gemini en timeout sur `more-itertools` reste facturé 0,2588 $.

> Note 2.22.9 : Hermes Agent a été retiré de la Flotte ; les résultats historiques
> ci-dessus (2.22.6 et 2.22.7) incluent encore ses mesures.

Correctifs issus de la campagne : template Antigravity `--dangerously-skip-permissions` (sinon outils auto-refusés), workspace OpenClaw `.` (sinon dépôt invisible), suppression du remote `origin` dans le clone temporaire, filtrage des commentaires SSE `: OPENROUTER PROCESSING` par le proxy.

## Limites connues

- Les tâches intégrées sont synthétiques et courtes ; `--repo` permet un dépôt
  réel, mais le clone ne prend que le HEAD (les modifications non commitées ne
  sont pas copiées) et la vérification initiale doit échouer.
- Un modèle qui modifie un test ou un checker est détecté et compté en échec,
  mais le benchmark ne juge pas la qualité sémantique d'un rapport au-delà de
  ses vérifications déterministes.
- Le runner exécute une mission à la fois, les tâches d'une mission restent
  séquentielles, et les runs d'une cible `--repeat` sont séquentiels.
- Les modèles locaux récents accélèrent nettement le planificateur
  (`gemma4:e2b` 5/5 en 62,8 s, `lfm3:1.7b` 4/5 en 204,6 s) et `gemma4:e2b`
  corrige `bug-fix` en 218,4 s (tests OK), mais les missions agentiques
  restent plus lentes et moins stables que le cloud sur 6 Go de VRAM :
  `lfm3:1.7b` dépasse 600 s sur `bug-fix` avec son propre planificateur et le
  vérificateur LLM de `gemma4:e2b` peut produire un JSON invalide ;
  `qwen3.5:4b` réussit la suite 5/5 mais en 2 443,7 s. Un provider cloud reste
  préférable pour une latence minimale.
- Le 0,8B est utilisable en chat simple ; sa capacité planificateur réelle est
  de 2/5 et il reste refusé pour les missions. Le projet `mmproj` seul n'est
  pas un modèle de chat.
