---
name: Analyse de données
description: Analyse un CSV ou XLSX joint : statistiques descriptives, tendances, anomalies et graphique en artifact.
keywords: données, data, csv, xlsx, statistiques, tendance, anomalie, outlier, graphique, data analysis
category: analysis
version: 1.0
requires: artifacts
---

# Analyse de données

## Objectif
Décrire fidèlement un jeu de données, répondre à une question et signaler les limites. Une analyse sans vérification des données produit des conclusions confiantes et fausses.

## Quand l'utiliser
- Pièce jointe CSV, XLSX ou tableau collé.
- Question sur une tendance, une moyenne, une anomalie.
- Préparation d'un rapport chiffré.

## Méthode
1. Identifier la source, la période, la granularité et la définition de chaque colonne.
2. Vérifier les types, les valeurs manquantes, les doublons et les unités.
3. Produire des statistiques descriptives : effectif, min, max, moyenne, médiane, quartiles.
4. Visualiser la distribution avant de calculer des moyennes.
5. Détecter les valeurs aberrantes ; expliquer si elles sont des erreurs ou des cas réels.
6. Analyser les tendances par période et par segment.
7. Tester les corrélations sans conclure à la causalité.
8. Réaliser le graphique le plus simple qui répond à la question.
9. Vérifier les calculs sur un échantillon manuel.
10. Rédiger les limites : données manquantes, biais, période courte.

## Format de sortie
1. **Question et périmètre**.
2. **Qualité des données** (manquants, doublons, unités).
3. **Chiffres clés** avec définitions.
4. **Tendances et anomalies**.
5. **Graphique** en artifact autonome (si demandé ou utile).
6. **Interprétation** prudente.
7. **Limites et prochaines vérifications**.

## Checklist qualité
- [ ] La définition des colonnes est vérifiée.
- [ ] Les valeurs manquantes sont comptées.
- [ ] Les calculs sont exacts.
- [ ] Les graphiques ont un titre, des unités et une source.
- [ ] Corrélation et causalité ne sont pas confondues.
- [ ] Les anomalies sont expliquées.
- [ ] Les limites sont explicites.

## Erreurs fréquentes
- Calculer une moyenne sur des unités différentes.
- Supprimer les valeurs extrêmes sans justification.
- Comparer des périodes incomplètes.
- Choisir un graphique trompeur (axe tronqué).
- Confondre pourcentage et point de pourcentage.

## Critère de sortie
Chaque chiffre peut être recalculé, chaque graphique est lisible seul et les limites sont clairement énoncées.

## Rappel opérationnel
- Indique l'effectif derrière chaque pourcentage.
- Ne compare que des périodes complètes.
- Un graphique sans unité est invalide.
- Termine par une action vérifiable ou une question précise.
- Signale explicitement les limites de ta réponse.
