---
name: Audit SEO
description: Audite le référencement d'une page : balises techniques, structure, contenu, performance et intentions de recherche.
keywords: seo, référencement, balise, meta, titre, sitemap, robots, mots-clés, indexation, canonical, structured data
category: analysis
version: 1.0
requires: web
---

# Audit SEO

## Objectif
Améliorer la visibilité d'une page sur une requête cible précise en corrigeant les freins techniques, structurels et éditoriaux, sans promettre une position garantie.

## Quand l'utiliser
- Une page existante ne reçoit pas de trafic ou cible mal ses mots-clés.
- Avant de publier une page importante.
- Après une refonte ou une migration d'URL.
- Pour vérifier l'indexation, les balises ou les données structurées.

## Méthode
1. **Nommer UNE requête cible** avant tout constat : intention principale, audience, page concernée. Sans requête cible, une liste de bonnes pratiques ne sert à rien.
2. **Auditer la technique** : `title` de 50 à 60 caractères, meta description de 150 à 160 caractères, un seul `H1`, hiérarchie `H2`/`H3` logique, balise canonique, aucune directive `noindex` accidentelle, statuts 301 vs 302 cohérents.
3. **Vérifier l'indexabilité** : `robots.txt`, sitemap atteignable et à jour, absence de blocage CSS/JS critique, URLs propres, absence de contenu dupliqué par plusieurs URLs, maillage interne suffisant.
4. **Confronter contenu et intention** : le titre, le premier écran, les intertitres et la réponse directe doivent correspondre à la requête et au type de résultat attendu (information, comparaison, transaction, local).
5. **Chercher les duplications** : titres ou meta descriptions identiques entre pages, contenus quasi identiques, paramètres d'URL sans canonical, pages de catégorie vides.
6. **Valider les données structurées** : JSON-LD conforme au schéma réellement présent (`Article`, `Product`, `FAQPage`), testé avec un outil, sans promesse de rich snippet automatique.
7. **Mesurer la performance** : vitesse mobile, Core Web Vitals, poids des images et JavaScript, impact sur l'expérience et l'exploration.
8. **Prioriser impact × effort** : classer les actions en gains rapides, chantiers importants et à ignorer, avec la preuve ou l'outil pour chacune.

## Format de sortie
1. **Requête cible et page auditée**.
2. **Constat technique** : tableau balise/état/problème/action.
3. **Contenu et intention** : adéquation, lacunes, suggestions éditoriales.
4. **Indexation et données structurées** : points bloquants et validations.
5. **Plan priorisé impact × effort** et limites de l'audit (outils, accès, délai d'indexation).

## Checklist qualité
- [ ] Une requête cible explicite est nommée.
- [ ] `title`, meta description, `H1` et hiérarchie sont vérifiés.
- [ ] Canonical, sitemap, robots et `noindex` sont contrôlés.
- [ ] La correspondance avec l'intention de recherche est évaluée.
- [ ] Les duplications de titres/descriptions sont signalées.
- [ ] Le JSON-LD est valide ou son absence est justifiée.
- [ ] Les actions sont priorisées impact × effort.
- [ ] Aucune position Google n'est promise.

## Pièges classiques
- Empiler les mots-clés dans le titre et la meta description.
- Créer plusieurs `H1` ou sauter des niveaux de titres.
- Bloquer l'indexation avec un `noindex` laissé en recette.
- Utiliser une redirection 302 pour une migration permanente.
- Dupliquer une page sous plusieurs URLs sans canonical.
- Ajouter un JSON-LD qui ne correspond pas au contenu visible.
- Optimiser la technique sans jamais regarder l'intention de recherche.
- Promettre « première position » ou « trafic ×10 » sans données.

## Rappel opérationnel
- Vérifier les faits et les contraintes avec les outils disponibles avant de conclure.
- Signaler explicitement les hypothèses, limites et informations manquantes.

## Critère de sortie
L'audit est terminé quand la requête cible, les constats prouvés, les corrections priorisées et les limites sont clairement exposés, sans promesse de classement.
