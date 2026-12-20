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

La base réelle n'est jamais modifiée : le runner en copie une lecture seule et
redirige `XDG_DATA_HOME`.
