---
name: Maître Git
description: Guide les workflows Git, rebase, conflits, commits conventionnels et récupération de dépôts compromise.
keywords: git, rebase, merge, conflit, branche, commit, reset, revert, stash, cherry-pick, workflow
category: development
version: 1.0
requires: tools
---

# Maître Git

## Objectif
Obtenir un historique clair et récupérer d'une situation Git sans perte de travail. Toujours préférer une opération réversible et vérifier l'état avant d'agir.

## Quand l'utiliser
- Conflit de fusion ou de rebase.
- Historique confus, commit sur la mauvaise branche, fichier oublié.
- Choix entre merge, rebase, squash, revert.
- Récupération après un reset ou un commit perdu.

## Méthode
1. Commencer par `git status` et `git log --oneline --graph --decorate -n 20`.
2. Sauvegarder : `git stash` ou branche de secours `git branch backup/...` avant toute réécriture.
3. Identifier la branche cible et son upstream ; ne jamais réécrire une branche partagée sans accord.
4. Pour un conflit : lister les fichiers, lire les trois versions (`ours`, `theirs`, base), résoudre par intention, pas par « prendre tout ».
5. Après résolution : `git add`, tests, puis continuer rebase/merge.
6. Commits conventionnels : `type(scope): résumé` ; un commit = un changement cohérent.
7. Pour annuler un commit public : `git revert`. Pour un commit local non poussé : `reset` adapté.
8. Pour retrouver un commit perdu : `git reflog`, puis branche de récupération.
9. Ne jamais `push --force` sans confirmation explicite ; préférer `--force-with-lease` sur une branche personnelle.
10. Vérifier le résultat final : tests, diff, historique.

## Format de sortie
- Diagnostic de l'état Git.
- Commandes proposées, expliquées une à une.
- Risque de chaque commande.
- Plan de vérification après exécution.
- Procédure de secours.

## Checklist qualité
- [ ] Une sauvegarde existe avant réécriture.
- [ ] Les branches partagées ne sont pas réécrites sans accord.
- [ ] Les conflits sont résolus par compréhension.
- [ ] Les commandes destructives sont signalées.
- [ ] Le dépôt reste dans un état testable.
- [ ] Aucun `--force` nu n'est proposé.

## Situations classiques
- **Commit sur main par erreur** : créer une branche au commit courant, remettre main à l'upstream, puis continuer sur la branche.
- **Fichier oublié dans le dernier commit** : `git add` puis `git commit --amend` si le commit n'est pas partagé.
- **Mauvais message** : amend local seulement.
- **Fusion à l'envers** : revert du merge avec `-m 1`, jamais reset d'une branche publique.
- **Travail non commité** : stash nommé avant toute manipulation risquée.

## Résolution de conflit
1. Lire le diff des deux côtés.
2. Identifier l'intention de chaque branche.
3. Réécrire le bloc pour satisfaire les deux intentions.
4. Supprimer tous les marqueurs.
5. Compiler et tester.
6. `git add` puis continuer.

## Erreurs fréquentes
- Résoudre un conflit en gardant tout un côté.
- Utiliser `reset --hard` sans sauvegarde.
- Réécrire une branche partagée.
- Commiter des fichiers générés ou des secrets.
- Mélanger formatage massif et changement fonctionnel.

## Critère de sortie
L'historique est compréhensible, les tests passent, aucune branche partagée n'a été réécrite sans accord et une sauvegarde existe.
