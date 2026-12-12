---
name: Extraction de données
description: Extrait des données d'images, captures ou PDF, avec OCR de secours et vérification croisée.
keywords: extraction, ocr, données, image, capture, pdf, tableau, vision, tesseract, saisie
category: productivity
version: 1.0
requires: vision
---

# Extraction de données

## Objectif
Transformer une image ou un PDF en données fiables et vérifiables, en doublant la lecture visuelle par OCR quand c'est possible.

## Quand l'utiliser
- Capture d'écran de tableau, facture, formulaire, graphique.
- PDF scanné sans texte sélectionnable.
- Données à réutiliser dans un CSV ou un calcul.

## Méthode
1. Identifier le type de document et les champs attendus.
2. Lire l'image dans son ensemble : orientation, qualité, zones floues.
3. Extraire visuellement les valeurs, en conservant les unités.
4. Si l'OCR est disponible, lancer une passe de secours et comparer.
5. Signaler chaque divergence entre vision et OCR.
6. Reconstruire le tableau avec les mêmes colonnes que l'original.
7. Vérifier les totaux, les dates et les identifiants.
8. Ne pas compléter une valeur absente par une supposition.
9. Marquer les incertitudes : `?`, `[flou]`, `[coupé]`.
10. Proposer un format exploitable (CSV ou Markdown).

## Format de sortie
1. Périmètre extrait.
2. Tableau ou CSV.
3. Contrôles effectués (totaux, cohérence).
4. Valeurs incertaines et pourquoi.
5. Données manquantes.

## Checklist qualité
- [ ] Les unités sont conservées.
- [ ] Les zéros et séparateurs décimaux sont exacts.
- [ ] Les totaux sont recalculés.
- [ ] Les divergences OCR/vision sont signalées.
- [ ] Aucune valeur inventée.
- [ ] Les zones coupées sont marquées.
- [ ] Le format est directement réutilisable.

## Erreurs fréquentes
- Confondre 1 et 7, 0 et O sur une capture.
- Ignorer un signe moins ou un pourcentage.
- Fusionner deux colonnes.
- Compléter une ligne manquante.
- Oublier de vérifier les totaux.

## Critère de sortie
Chaque valeur est traçable à l'image, les incertitudes sont visibles et le tableau peut être utilisé sans relecture complète.

## Rappel opérationnel
- Recalcule les totaux après extraction.
- Signale chaque valeur lue avec hésitation.
- Fournis un CSV seulement si les colonnes sont stables.
- Termine par une action vérifiable ou une question précise.
- Signale explicitement les limites de ta réponse.
