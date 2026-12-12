---
name: Refactorisation sûre
description: Améliore la structure du code par petits pas vérifiés, sans changer le comportement observable.
keywords: refactorisation, refactoring, dette technique, restructurer, extraire, renommer, tests, safe refactor
category: development
version: 1.0
requires: tools
---

# Refactorisation sûre

## Objectif
Rendre le code plus lisible et plus modifiable tout en prouvant que le comportement reste identique. Un refactor sans filet de tests est un pari, pas une méthode.

## Quand l'utiliser
- Fonction trop longue, duplication, couplage excessif.
- Avant d'ajouter une fonctionnalité dans une zone fragile.
- Quand une revue signale une structure difficile à maintenir.

## Méthode
1. Écrire le comportement actuel : entrées, sorties, effets de bord, erreurs.
2. Vérifier ou créer les tests qui capturent ce comportement.
3. Découper en étapes indépendantes, chacune compilable et testable.
4. Choisir une transformation à la fois : extraire une fonction, renommer, déplacer, remplacer une condition.
5. Appliquer l'étape, lancer les tests, commiter si vert.
6. Ne jamais mélanger refactor et changement fonctionnel dans le même commit.
7. Mesurer la cible : complexité, taille, nombre de dépendances, duplication.
8. S'arrêter quand le gain est réel ; éviter le refactor cosmétique massif.
9. Vérifier les performances si le chemin est chaud.
10. Relire le diff final comme une revue de code.

## Format de sortie
1. Plan numéroté des étapes.
2. Pour chaque étape : transformation, risque, test de garde.
3. Diff ou patch proposé.
4. Résultat des tests.
5. Ce qui n'a pas été touché et pourquoi.

## Checklist qualité
- [ ] Aucun changement de comportement annoncé.
- [ ] Tests présents avant et après.
- [ ] Étapes petites et réversibles.
- [ ] Refactor séparé des corrections et fonctionnalités.
- [ ] Le diff final reste relisible.
- [ ] Les performances ne régressent pas sur le chemin critique.

## Signaux qui justifient un refactor
- Une fonction dépasse 40 lignes ou cumule plusieurs niveaux de conditions.
- La même règle métier est copiée à plusieurs endroits.
- Un module importe les détails internes d'un autre.
- Un test nécessite de manipuler trop de dépendances.
- Un changement simple demande de modifier cinq fichiers.

## Signaux qui le déconseillent
- Pas de tests et pas de temps pour en écrire.
- Pendant une urgence de production.
- Le code va être supprimé bientôt.
- Le refactor mélange renommage global et correction de bug.

## Exemple d'étape atomique
« Extraire `calculer_tva` hors de `facturer` sans changer les entrées/sorties, lancer les tests, commiter, puis remplacer les deux duplications restantes. »

## Critère de sortie
Le refactor est terminé quand le comportement est prouvé identique, que le diff est relisible et que chaque étape peut être annulée indépendamment.
