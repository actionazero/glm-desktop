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
Le poste actuel contient `qwen3.5:4b`, `qwen3.5-0.8b-bf16`,
`mmproj-bf16` et `nomic-embed-text` ; `minicpm5-2b` n'est plus retenu. Les 9B
et 3B restent retirés.

## Capacité planificateur (2.22.0)

`glm-agent-benchmark --planner-only --provider <id> --model <modèle>` exécute
le planificateur sur les cinq objectifs du benchmark, valide le JSON et écrit
le résultat dans la base (`fleet.plannerCapability`). Le seuil d'admission est
**3/5**. L'interface propose la même validation dans Réglages → Flotte →
Planificateur.

Résultats réels sur le poste de validation :

| Planificateur | Génération max | Validés | Commentaire |
|---|---:|---:|---|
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

## Limites connues

- Les tâches intégrées sont synthétiques et courtes ; `--repo` permet un dépôt
  réel, mais le clone ne prend que le HEAD (les modifications non commitées ne
  sont pas copiées) et la vérification initiale doit échouer.
- Un modèle qui modifie un test ou un checker est détecté et compté en échec,
  mais le benchmark ne juge pas la qualité sémantique d'un rapport au-delà de
  ses vérifications déterministes.
- Le runner exécute une mission à la fois, les tâches d'une mission restent
  séquentielles, et les runs d'une cible `--repeat` sont séquentiels.
- Le local 4B prend 348–509 s sur `bug-fix` et 2 443,7 s pour la suite
  complète ; le 0,8B est plus rapide en chat mais échoue au planificateur.
  Pour une latence inférieure, un provider cloud reste préférable.
- Le 0,8B est utilisable en chat simple ; sa capacité planificateur réelle est
  de 2/5 et il reste refusé pour les missions. Le projet `mmproj` seul n'est
  pas un modèle de chat.
