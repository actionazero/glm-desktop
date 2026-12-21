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
  --provider deepseek --model deepseek-chat --task bug-fix

# suite complète, rapport JSON
cargo run -p glm-desktop --features benchmark --bin glm-agent-benchmark -- \
  --provider deepseek --model deepseek-chat --output benchmarks/results/deepseek-chat.json

# matrice multi-modèles (chaque cible est une exécution isolée)
cargo run -p glm-desktop --features benchmark --bin glm-agent-benchmark -- \
  --target deepseek deepseek-flash \
  --target ollama-local qwen3.5-9b-ud-iq3_xxs:latest \
  --task bug-fix --output benchmarks/results/matrix-bug-fix.json
```

Options principales : `--provider`, `--model` (cible unique), `--target` (deux
arguments `provider modèle`, répétable), `--task` (répétable), `--timeout`,
`--db` (base source alternative), `--output`, `--keep`, `--json`. Si le planner
de la Flotte a déjà un provider/modèle stocké, `--provider`/`--model` peuvent
être omis ; sinon le runner refuse de deviner un modèle.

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
  "tasksTotal": 5,
  "comparison": [
    {
      "providerId": "deepseek",
      "model": "deepseek-flash",
      "tasksTotal": 5,
      "tasksSuccess": 5,
      "successRate": 1.0,
      "totalDurationMs": 182500,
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
sont une mesure unique par modèle ; la variance entre exécutions n'est pas
quantifiée.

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
moment du timeout. Le modèle local 9B n'est donc pas encore concluant pour
cette tâche dans ce contexte ; il faudra un timeout plus long ou un modèle
local plus petit avant d'en tirer une conclusion de qualité.

## Limites connues

- Les tâches sont synthétiques et courtes ; elles ne remplacent pas une
  évaluation sur des dépôts réels volumineux.
- Un modèle qui modifie un test ou un checker est détecté et compté en échec,
  mais le benchmark ne juge pas la qualité sémantique d'un rapport au-delà de
  ses vérifications déterministes.
- Le runner exécute une mission à la fois et les tâches d'une mission restent
  séquentielles.
