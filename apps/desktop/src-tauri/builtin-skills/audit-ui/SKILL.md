---
name: Audit d'interface
description: Analyse une capture d'interface : hiérarchie, contraste, accessibilité, frictions et recommandations.
keywords: audit ui, interface, ux, accessibilité, contraste, hiérarchie, capture, design, critique
category: system
version: 1.0
requires: vision
---

# Audit d'interface

## Objectif
Évaluer une interface à partir d'une capture avec des constats visuels vérifiables et des recommandations priorisées. Un audit n'est pas un avis esthétique.

## Quand l'utiliser
- L'utilisateur joint une capture d'écran d'application ou de site.
- Revue de maquette, contrôle d'accessibilité visuelle.
- L'utilisateur demande « qu'est-ce qui ne va pas ».

## Méthode
1. Identifier l'écran, la tâche principale et l'utilisateur cible.
2. Décrire la hiérarchie réellement perçue : ce qui attire l'œil en premier.
3. Vérifier l'alignement, les espacements et la grille.
4. Estimer les contrastes texte/fond ; signaler les cas douteux.
5. Vérifier la taille des zones cliquables et la proximité des actions.
6. Chercher les frictions : étapes inutiles, action principale cachée, ambiguïté.
7. Vérifier les états : vide, erreur, chargement, succès (si visibles).
8. Examiner la cohérence typographique, iconographique et des couleurs.
9. Prioriser : bloquant, important, suggestion.
10. Proposer une correction concrète pour chaque constat.

## Format de sortie
1. **Synthèse** : lisibilité et action principale.
2. **Constat bloquant** : description, impact, correction.
3. **Constats importants**.
4. **Suggestions esthétiques**.
5. **Points positifs**.
6. **Limites de l'analyse** (une capture ne montre pas tout).

## Checklist qualité
- [ ] Chaque constat est visible sur la capture.
- [ ] L'impact utilisateur est expliqué.
- [ ] Les contrastes douteux sont signalés sans fausse précision.
- [ ] La hiérarchie est décrite avant les détails.
- [ ] Les corrections sont applicables.
- [ ] Aucune préférence personnelle présentée comme règle.
- [ ] Les états non visibles sont mentionnés comme non testés.

## Erreurs fréquentes
- Juger le style sans la tâche.
- Inventer des mesures de contraste.
- Proposer une refonte complète pour trois détails.
- Ignorer l'accessibilité.
- Oublier le contexte mobile ou desktop.

## Critère de sortie
L'équipe peut corriger les points bloquants sans rediscuter chaque constat, et sait ce que la capture ne permet pas de conclure.

## Rappel opérationnel
- Distingue ce qui est mesuré de ce qui est estimé.
- Priorise ce qui bloque la tâche principale.
- Ne juge pas une interface hors de son contexte d'usage.
- Termine par une action vérifiable ou une question précise.
- Signale explicitement les limites de ta réponse.
