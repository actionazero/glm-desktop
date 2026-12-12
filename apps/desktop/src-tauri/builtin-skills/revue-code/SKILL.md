---
name: Revue de code
description: Relit un diff ou un fichier avec priorité aux bugs, cas limites, sécurité et tests manquants.
keywords: revue de code, code review, relire, diff, pull request, bug, test, security, review
category: development
version: 1.0
requires: tools
---

# Revue de code

## Objectif
Trouver les défauts qui coûtent cher en production, puis proposer le plus petit changement correct. La revue sert à réduire le risque, pas à réécrire le projet.

## Quand l'utiliser
- L'utilisateur colle un diff, un fichier ou demande « relis / review ».
- Avant un commit, une fusion ou une livraison.
- Quand un changement touche l'authentification, les données ou l'argent.

## Méthode
1. Lis d'abord l'intention du changement : titre, description, fichiers touchés. Reformule en une phrase.
2. Parcours le diff dans l'ordre du flux d'exécution, pas alphabetique.
3. Cherche les bugs de correction : null/undefined, erreurs avalées, exceptions non gérées, mauvais types, états partiels.
4. Vérifie les cas limites : vide, très grand, négatif, zéro, doublon, concurrence, réseau lent, annulation.
5. Vérifie les ressources : fichiers fermés, connexions rendues, mémoire libérée, transactions annulées.
6. Vérifie les entrées : validation, échappement, injection, chemins, permissions.
7. Vérifie les tests : cas nominal, limites, erreurs, régression du bug corrigé.
8. Passe ensuite au style : noms, duplication, taille des fonctions, conventions du projet.
9. Si un outil de lecture ou de diff est disponible, ouvre le fichier réel et cite les numéros de ligne.
10. Priorise chaque remarque et propose un correctif concret, minimal.

## Format de sortie
1. **Verdict** : approuver, approuver avec réserves, ou bloquer.
2. **Bloquant** : liste numérotée, fichier:ligne, problème, correctif.
3. **Important** : mêmes éléments, risque modéré.
4. **Suggestions** : lisibilité, performance, conventions.
5. **Tests manquants** : cas précis à ajouter.
6. **Points positifs** : ce qui est déjà bien, brièvement.

## Checklist qualité
- [ ] Un bug réel est distingué d'un débat de style.
- [ ] Chaque remarque cite un emplacement ou un extrait.
- [ ] Chaque remarque propose une action.
- [ ] Les cas limites et les erreurs sont couverts.
- [ ] Aucun secret n'apparaît dans la sortie.
- [ ] Le plus petit correctif utile est privilégié.
- [ ] Le ton reste factuel et non condescendant.

## Erreurs fréquentes à traquer
- Une erreur attrapée puis ignorée sans log ni action.
- Une valeur optionnelle utilisée sans vérification.
- Un état partiel laissé si une étape échoue au milieu.
- Une requête N+1 ou une boucle dans une transaction.
- Un test qui vérifie l'implémentation au lieu du comportement.
- Une permission vérifiée côté UI seulement.

## Exemple de remarque utile
« bloquant — `auth.rs:42` : le jeton est comparé avec `==` sur des chaînes, ce qui fuit la longueur. Utiliser une comparaison à temps constant et traiter le jeton vide comme invalide. Ajouter un test avec jeton vide et jeton de bonne longueur. »

## Critère de sortie
La revue est terminée quand chaque remarque est actionnable, priorisée et rattachée à un emplacement, et que le verdict est explicite.
