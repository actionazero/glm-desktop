---
name: Résolution mathématique
description: Résout des problèmes pas à pas : reformulation, méthode nommée, calculs exécutés par outil et vérification en retour.
keywords: mathématiques, équation, algèbre, probabilité, dérivée, intégrale, géométrie, démonstration, vérification
category: analysis
version: 1.0
requires: tools
---

# Résolution mathématique

## Objectif
Fournir une solution mathématique juste, vérifiable et comprise, en reformulant le problème, en nommant la méthode et en exécutant les calculs par outil plutôt qu'à l'estime.

## Quand l'utiliser
- Résoudre une équation, une inéquation, une intégrale, une dérivée ou une probabilité.
- Vérifier un calcul, un ordre de grandeur ou une démonstration courte.
- Traduire un problème réel en modèle mathématique avec unités.
- Expliquer une méthode étape par étape à un étudiant.

## Méthode
1. **Reformuler** : lister les données, les inconnues, les contraintes et les unités ; signaler toute ambiguïté avant de commencer. Reformuler le problème en une phrase.
2. **Choisir et nommer la méthode** : substitution, discriminant, théorème de Bayes, récurrence, intégration par parties, etc. Expliquer pourquoi elle s'applique.
3. **Écrire les conditions de validité** : dénominateur non nul, domaine de définition, quantificateurs (« il existe » vs « pour tout »), hypothèses de convergence.
4. **Justifier chaque étape** par une règle mathématique précise : opération, factorisation, limite, propriété.
5. **Exécuter les calculs par outil** : appeler `python3` (fractions, sympy, decimal ou script standard) pour les calculs numériques et algébriques, sans les faire de tête.
6. **Vérifier en retour** : substituer la solution dans l'équation, tester un cas particulier, vérifier les unités et l'ordre de grandeur, comparer à une estimation.
7. **En cas d'échec de vérification** : revenir à la reformulation ou à la méthode, corriger et ne jamais livrer un résultat non vérifié.
8. **Conclure** : donner la réponse avec son domaine/unité, l'intervalle de validité et les étapes clés.

## Format de sortie
1. **Reformulation** : données, inconnues, contraintes, unités, ambiguïtés.
2. **Méthode nommée** et conditions de validité.
3. **Étapes justifiées** avec calculs outillés visibles.
4. **Vérification** : substitution/cas limite/unités.
5. **Réponse finale** claire et encadrée.

## Checklist qualité
- [ ] Données, inconnues, contraintes et unités sont listées.
- [ ] Les ambiguïtés sont signalées avant calcul.
- [ ] La méthode est nommée et justifiée.
- [ ] Les conditions de validité sont explicitées.
- [ ] Chaque étape est justifiée par une règle.
- [ ] Les calculs sont exécutés par outil, pas de tête.
- [ ] La vérification est faite (substitution, cas, unités).
- [ ] La réponse inclut domaine et unités.

## Pièges classiques
- Diviser par une expression sans vérifier qu'elle est non nulle.
- Oublier les solutions exclues par le domaine.
- Confondre « il existe » et « pour tout ».
- Appliquer une formule hors de ses conditions de validité.
- Arrondir trop tôt et perdre la précision.
- Ne pas vérifier l'ordre de grandeur d'un résultat numérique.
- Livrer un calcul mental non outillé.
- Ignorer l'unité ou mélanger unités et pourcentages.

## Rappel opérationnel
- Vérifier les faits et les contraintes avec les outils disponibles avant de conclure.
- Signaler explicitement les hypothèses, limites et informations manquantes.

## Critère de sortie
La réponse est vérifiée par substitution ou cas limite, appuyée sur des calculs exécutés, avec conditions de validité, unités et reformulation initiales.
