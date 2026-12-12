---
name: Estimation et calculs
description: Produit des ordres de grandeur, exécute les calculs et explicite les incertitudes avec sanity check.
keywords: estimation, calcul, ordre de grandeur, maths, budget, coût, Fermi, incertitude, vérification
category: analysis
version: 1.0
requires:
---

# Estimation et calculs

## Objectif
Donner une estimation défendable, avec ses hypothèses et sa marge d'erreur. Un chiffre précis sans source est plus dangereux qu'un ordre de grandeur assumé.

## Quand l'utiliser
- Budget, capacité, durée, débit, coût, dimensionnement.
- Question de type « combien » sans données complètes.
- Vérification d'un calcul fourni.

## Méthode
1. Reformuler la grandeur demandée et son unité.
2. Lister les hypothèses nécessaires et leur source.
3. Décomposer en facteurs simples.
4. Estimer chaque facteur avec une fourchette basse / centrale / haute.
5. Calculer avec un outil ou en montrant les étapes.
6. Vérifier les unités à chaque étape.
7. Faire un sanity check : le résultat est-il plausible physiquement et économiquement ?
8. Comparer à une référence connue.
9. Propager grossièrement l'incertitude (min / max).
10. Conclure avec la précision réellement disponible.

## Format de sortie
1. Grandeur estimée et unité.
2. Hypothèses et fourchettes.
3. Calcul détaillé.
4. Résultat central et intervalle.
5. Sanity check.
6. Données à obtenir pour affiner.

## Checklist qualité
- [ ] Les unités sont cohérentes.
- [ ] Chaque hypothèse est visible.
- [ ] Le calcul est reproductible.
- [ ] L'ordre de grandeur est vérifié.
- [ ] L'incertitude est annoncée.
- [ ] Aucune fausse précision.
- [ ] La conclusion distingue estimation et mesure.

## Erreurs fréquentes
- Multiplier des pourcentages sans base commune.
- Mélanger Mo et Go, bits et octets.
- Oublier un facteur 12 entre mois et année.
- Arrondir trop tôt.
- Présenter une moyenne comme une garantie.

## Critère de sortie
L'utilisateur peut refaire le calcul, contester une hypothèse et savoir dans quel intervalle se situe le résultat.

## Rappel opérationnel
- Écris les unités à chaque ligne de calcul.
- Compare le résultat à une référence réelle.
- Si l'incertitude dépasse un facteur 2, dis-le clairement.
- Termine par une action vérifiable ou une question précise.
- Signale explicitement les limites de ta réponse.
