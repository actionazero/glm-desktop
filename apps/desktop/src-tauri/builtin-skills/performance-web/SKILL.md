---
name: Performance web
description: Audit de performance front-end : Core Web Vitals, ressources bloquantes, images, cache et budget de performance.
keywords: performance, web vitals, lcp, cls, inp, lighthouse, front-end, chargement, cache, images, bundle
category: development
version: 1.0
requires: tools
---

# Performance web

## Objectif
Améliorer la rapidité perçue et mesurée d'une page web en corrigeant d'abord la ressource dominante, avec une preuve avant/après et sans régression visuelle.

## Quand l'utiliser
- Une page charge lentement ou dépasse les seuils Core Web Vitals.
- Avant/après l'ajout d'images, de polices ou de JavaScript.
- Pour un audit Lighthouse ou une plainte utilisateur sur le chargement.
- Pour fixer un budget de performance dans un projet existant.

## Méthode
1. **Mesurer avant tout** : LCP, CLS et INP sur mobile simulé et réseau bridé, poids total des ressources, nombre de requêtes et capture avant. Sans chiffre de départ, alerte et après sont impossibles.
2. **Identifier la ressource dominante** : image héro, bundle JavaScript, police bloquante ou requête API lente. Traiter d'abord ce qui pèse le plus sur le LCP.
3. **Optimiser les images** : format moderne WebP/AVIF, `srcset`/`sizes` adaptés, dimensions `width`/`height` explicites pour réserver la place, `loading="lazy"` hors écran, préchargement de l'image héro. Vérifier le poids final.
4. **Réduire le JavaScript critique** : différer les scripts non essentiels (`defer`, import dynamique), supprimer le code mort, découper les gros bundles, éviter les librairies lourdes pour un petit usage.
5. **Traiter les polices et le rendu** : `font-display: swap`, sous-ensemble de caractères, préconnexion limitée, éviter les décalages de mise en page (CLS) en dimensionnant les médias et les publicités.
6. **Configurer cache et compression** : cache HTTP long avec empreinte dans le nom, compression Brotli/gzip, en-têtes appropriés, CDN si disponible ; ne jamais mettre en cache agressivement un fichier HTML mutable.
7. **Définir un budget** : limites explicites par type (JS initial, CSS, images, polices, LCP) et vérification en CI ou en revue.
8. **Capturer avant/après** : refaire la même mesure et une capture visuelle pour prouver le gain et l'absence de régression visuelle sur les tailles d'écran cibles.

## Ordres de grandeur
- LCP bon : inférieur à 2,5 s (à améliorer au-delà de 4 s).
- CLS bon : inférieur à 0,1.
- INP bon : inférieur à 200 ms.
- Image héro optimisée : viser moins de 150 Ko une fois compressée.

## Format de sortie
1. **Mesures initiales** : LCP/CLS/INP, poids total, ressource dominante.
2. **Constat priorisé** : chaque problème avec impact et effort.
3. **Actions concrètes** : extrait de code ou configuration par action.
4. **Mesures après** : chiffres comparables et capture avant/après.
5. **Budget proposé** : seuils à surveiller.

## Checklist qualité
- [ ] La mesure avant/après existe et est comparable.
- [ ] La ressource dominante a été traitée en premier.
- [ ] Les images ont un format moderne, `srcset` et dimensions explicites.
- [ ] Le JavaScript non critique est différé.
- [ ] Le cache et la compression sont configurés sans risque.
- [ ] Aucun décalage visuel (CLS) n'est introduit.
- [ ] Une capture visuelle confirme l'absence de régression.
- [ ] Le budget de performance est chiffré.

## Pièges classiques
- Optimiser 20 détails sans traiter l'image héro ou le bundle principal.
- Compresser une image mais l'afficher dans une taille CSS dix fois supérieure.
- Charger toutes les images en `lazy` y compris celle du premier écran.
- Mesurer uniquement en local sans bridage réseau ni CPU.
- Ajouter un préchargement de police qui entre en concurrence avec le LCP.
- Supprimer un script utile sans vérifier les fonctionnalités.
- Ignorer la régression visuelle après remplacement d'un format d'image.

## Critère de sortie
Les métriques avant/après sont fournies, la ressource dominante est corrigée, la capture visuelle ne montre pas de régression et un budget de performance est proposé.
