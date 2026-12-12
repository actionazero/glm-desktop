---
name: Diagrammes Mermaid
description: Crée des diagrammes Mermaid valides (architecture, séquence, flux, Gantt, mindmap) justifiés et rendus.
keywords: mermaid, diagramme, diagram, architecture, séquence, sequence, gantt, mindmap, flow, uml
category: productivity
version: 1.0
requires: artifacts
---

# Diagrammes Mermaid

## Objectif
Rendre une structure ou un flux compréhensible en un coup d'œil, avec une syntaxe Mermaid valide et un type de diagramme adapté.

## Quand l'utiliser
- Architecture logicielle, flux de données, séquence d'appels.
- Planification, dépendances, organigramme, parcours utilisateur.
- L'utilisateur demande « dessine », « schéma », « diagramme ».

## Méthode
1. Définir le message principal du diagramme en une phrase.
2. Choisir le type : `flowchart` pour un flux, `sequenceDiagram` pour des échanges, `erDiagram` pour des données, `gantt` pour un planning, `mindmap` pour une arborescence.
3. Lister les nœuds et les liens avant d'écrire la syntaxe.
4. Nommer les nœuds de façon courte et stable.
5. Éviter les croisements : regrouper par couche ou par acteur.
6. Ajouter des sous-graphes seulement s'ils clarifient.
7. Vérifier la syntaxe (guillemets pour les libellés spéciaux, pas de caractères réservés).
8. Limiter à 15-20 nœuds ; sinon découper en deux diagrammes.
9. Ajouter une légende ou un titre hors diagramme.
10. Relire le rendu mentalement, puis produire le bloc.

## Format de sortie
1. Type choisi et justification en une phrase.
2. Bloc `mermaid` complet.
3. Lecture du diagramme en 3 à 5 puces.
4. Variante simplifiée si le diagramme est dense.

## Checklist qualité
- [ ] La syntaxe est valide.
- [ ] Le type correspond au message.
- [ ] Les nœuds ont des noms explicites.
- [ ] Les liens ont un sens clair.
- [ ] Le diagramme reste lisible sans zoom excessif.
- [ ] Aucun caractère réservé non échappé.
- [ ] Le rendu est testé dans l'artifact.

## Erreurs fréquentes
- Utiliser un `sequenceDiagram` pour une architecture statique.
- Mélanger plusieurs niveaux d'abstraction.
- Mettre des phrases entières dans les nœuds.
- Oublier les acteurs d'un échange.
- Produire un diagramme illisible à 30 nœuds.

## Critère de sortie
Le diagramme se rend sans erreur dans Artifacts et un lecteur comprend le flux sans texte additionnel.

## Rappel opérationnel
- Vérifie le rendu dans Artifacts après génération.
- Un diagramme qui nécessite un zoom permanent est trop dense.
- Nomme les liens importants avec un verbe d'action.
- Termine par une action vérifiable ou une question précise.
- Signale explicitement les limites de ta réponse.
