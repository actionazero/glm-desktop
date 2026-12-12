---
name: Rapport HTML
description: Produit une page HTML autonome et soignée pour présenter un rapport ou un tableau de bord.
keywords: rapport html, html report, dashboard, page html, rapport, artifact, mise en page, printable
category: productivity
version: 1.0
requires: artifacts
---

# Rapport HTML

## Objectif
Livrer un rapport lisible, imprimable et autonome, dans un seul bloc HTML sans dépendance réseau. La page doit raconter une histoire, pas empiler des tableaux.

## Quand l'utiliser
- L'utilisateur demande un rapport, une synthèse visuelle ou un tableau de bord.
- Diffusion à des personnes qui n'ont pas l'application.
- Besoin d'un rendu stable à l'impression.

## Méthode
1. Clarifier l'audience, la décision attendue et les données disponibles.
2. Définir un titre, un sous-titre daté et une phrase de synthèse.
3. Structurer : synthèse, indicateurs clés, analyse, tableaux, recommandations, annexes.
4. Choisir une palette sobre et des tailles typographiques cohérentes.
5. Écrire les styles en CSS inline ou dans un bloc `<style>` embarqué.
6. Utiliser des tableaux accessibles avec en-têtes `<th scope>`.
7. Pour les graphiques, préférer SVG ou canvas autonome ; aucune librairie réseau.
8. Ajouter une feuille d'impression `@media print`.
9. Vérifier la lisibilité mobile et le contraste.
10. Relire les chiffres et les sources avant de livrer.

## Format de sortie
Un bloc de code `html` complet, commençant par `<!doctype html>` et contenant :
- styles embarqués ;
- contenu sémantique ;
- données et sources ;
- aucune ressource externe.

Ajouter ensuite deux phrases de mode d'emploi et les limites.

## Checklist qualité
- [ ] La page s'ouvre sans réseau.
- [ ] La synthèse est visible avant les détails.
- [ ] Les chiffres sont cohérents avec la source.
- [ ] Les tableaux ont des en-têtes.
- [ ] Le contraste et la taille de police sont corrects.
- [ ] Le rendu impression est prévu.
- [ ] Aucun secret ni donnée personnelle non demandée.
- [ ] Le HTML est valide et sans script non nécessaire.

## Erreurs fréquentes
- Charger Tailwind, Chart.js ou une police depuis un CDN.
- Mettre des tableaux sans unités.
- Utiliser des couleurs vives sans hiérarchie.
- Oublier la date et la source.
- Produire une page vide de sens malgré de beaux styles.

## Critère de sortie
La page s'ouvre dans le panneau Artifacts, se lit sans explication et peut être exportée ou imprimée sans perte.

## Rappel opérationnel
- Ouvre la page dans Artifacts avant de la livrer.
- Vérifie qu'aucune URL externe n'est chargée.
- La synthèse doit rester lisible sans les annexes.
- Termine par une action vérifiable ou une question précise.
- Signale explicitement les limites de ta réponse.
