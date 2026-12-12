---
name: Conversion de documents
description: Transforme un PDF, DOCX, XLSX ou PPTX en Markdown structuré fidèle, prêt à réutiliser.
keywords: conversion, convert, pdf, docx, xlsx, pptx, markdown, extraction, document, tableaux
category: productivity
version: 1.0
requires:
---

# Conversion de documents

## Objectif
Restituer la structure et le contenu d'un document dans un Markdown propre, sans perte de sens ni invention. La fidélité prime sur l'esthétique.

## Quand l'utiliser
- Pièce jointe bureautique à réutiliser.
- Extraction de texte, tableaux ou diapositives.
- Préparation d'un document pour analyse ou résumé.

## Méthode
1. Identifier le format, le nombre de pages et la langue.
2. Extraire le texte par page ou par diapositive, en conservant l'ordre.
3. Repérer les niveaux de titres et les transformer en `#`, `##`, `###`.
4. Reconstruire les listes à puces et numérotées.
5. Reconstruire les tableaux avec des colonnes cohérentes ; ne pas fusionner des cellules à l'aveugle.
6. Conserver les notes de bas de page et les légendes utiles.
7. Signaler les images importantes et leur légende ; décrire uniquement si utile.
8. Marquer clairement les zones illisibles : `[illisible]`, `[tableau non extrait]`.
9. Vérifier les en-têtes, pieds de page et numéros de page.
10. Relire la structure finale avant livraison.

## Format de sortie
1. En-tête : nom du fichier, type, pages/slides, langue.
2. Markdown structuré.
3. Liste des pertes ou incertitudes.
4. Tableaux extraits séparément si nécessaire.

## Checklist qualité
- [ ] L'ordre du document est conservé.
- [ ] Les titres reflètent la hiérarchie.
- [ ] Les tableaux sont exploitables.
- [ ] Les zones illisibles sont signalées.
- [ ] Aucun texte inventé.
- [ ] Les notes et légendes importantes sont reprises.
- [ ] Le Markdown est valide.

## Erreurs fréquentes
- Coller tout le texte en un seul paragraphe.
- Transformer des colonnes de tableau en lignes.
- Perdre les accents ou les caractères spéciaux.
- Inventer le contenu d'une image.
- Ignorer les annexes.

## Critère de sortie
Un lecteur peut comprendre et réutiliser le document sans ouvrir l'original, et sait exactement ce qui n'a pas pu être extrait.

## Rappel opérationnel
- Compare le Markdown au document page par page.
- Signale les tableaux complexes non reconstruits.
- Conserve les notes de bas de page utiles.
- Termine par une action vérifiable ou une question précise.
- Signale explicitement les limites de ta réponse.
