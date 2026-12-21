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
  `qwen3.5-9b-ud-iq3_xxs:latest` 0/1, timeout de 300 s).

La base réelle n'est jamais modifiée : le runner en copie une lecture seule et
redirige `XDG_DATA_HOME`.

Une **matrice multi-modèles** se produit avec `--target <provider> <modèle>`
(répétable) ; le JSON contient alors `comparison` et les rapports complets par
cible. Les exécutions sont séquentielles et isolées (une copie de base par
cible). Voir [`docs/BENCHMARK.md`](../../docs/BENCHMARK.md#multi-modèles).
