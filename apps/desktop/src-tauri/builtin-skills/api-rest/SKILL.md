---
name: Conception API REST
description: Conçoit et documente des API REST cohérentes : ressources, verbes, statuts, pagination, versionnement et erreurs.
keywords: api, rest, http, endpoint, verbe, statut, pagination, versionnement, openapi, json
category: development
version: 1.0
requires:
---

# Conception API REST

## Objectif
Concevoir une API REST prévisible, cohérente et documentée, où les ressources, les verbes, les statuts et les erreurs suivent les mêmes règles du premier endpoint jusqu'au dernier.

## Quand l'utiliser
- Créer une API ou ajouter un domaine à une API existante.
- Auditer une API dont les URLs, statuts ou erreurs sont incohérents.
- Rédiger un contrat OpenAPI avant l'implémentation.
- Préparer une évolution compatible ou une rupture de version.

## Méthode
1. **Nommer les ressources** : pluriel, sans verbe dans l'URL (`/v1/articles`, `/v1/articles/{id}`), hiérarchie limitée aux relations réelles. Les actions spéciales deviennent des sous-ressources ou des opérations explicitement nommées.
2. **Choisir les verbes corrects** : GET lecture sans effet de bord, POST création ou action non idempotente, PUT remplacement complet idempotent, PATCH modification partielle, DELETE suppression idempotente. Ne jamais utiliser GET pour modifier l'état.
3. **Utiliser les statuts exacts** : 200 lecture/mise à jour réussie, 201 avec en-tête `Location` pour une création, 204 sans corps pour une suppression, 400 requête mal formée, 401 authentification absente/invalide, 403 droits insuffisants, 404 ressource absente, 409 conflit d'état, 422 validation métier, 429 quota/débit, 500 erreur serveur.
4. **Paginer dès la première liste** : limite + curseur opaque (`limit`, `cursor`), jamais de tableau non borné. Pour les listes simples, documenter clairement le tri par défaut et les paramètres de filtre.
5. **Structurer les erreurs** : enveloppe stable `{ "error": { "code": "...", "message": "...", "details": [...] } }`, codes stables indépendants de la langue, pas de stack trace en production.
6. **Versionner explicitement** : préfixe `/v1/`, politique de compatibilité écrite (ajouts tolérés, suppressions et changements de sens réservés à `/v2/`), en-têtes de dépréciation si utile.
7. **Sécuriser** : authentification par en-tête `Authorization`, jamais de secret dans l'URL ou les logs, validation stricte des entrées, limites de taille et de débit, CORS maîtrisé.
8. **Documenter** : OpenAPI conforme à l'implémentation réelle (schémas, statuts, exemples, erreurs), mise à jour dans le même changement que le code.

## Format de sortie
1. **Ressources et endpoints** : tableau méthode, chemin, description, statuts possibles.
2. **Modèles** : schéma de requête et de réponse avec exemple JSON.
3. **Erreurs** : catalogue de codes stables et statuts associés.
4. **Pagination et filtres** : contrat exact.
5. **Extrait OpenAPI** ou spécification complète cohérente avec l'implémentation.

## Checklist qualité
- [ ] Les URLs sont des ressources au pluriel sans verbe.
- [ ] Les verbes HTTP ont le bon caractère idempotent.
- [ ] Les statuts couvrent succès, validation, auth, conflit et erreur serveur.
- [ ] La pagination existe sur toutes les listes.
- [ ] Les erreurs ont des codes stables et documentés.
- [ ] Le versionnement et la politique de rupture sont explicites.
- [ ] Aucun secret n'apparaît dans l'URL ou un exemple.
- [ ] OpenAPI correspond aux exemples et aux statuts réels.

## Pièges classiques
- Verbe dans l'URL (`/getUsers`, `/createOrder`).
- Renvoyer 200 avec un champ `success: false` au lieu d'un statut HTTP correct.
- Utiliser 403 pour une ressource inexistante alors qu'il faut 404, ou l'inverse sans justification.
- Exposer des identifiants internes séquentiels sans réflexion.
- Mettre une liste non paginée qui explose en production.
- Changer silencieusement le sens d'un champ sans nouvelle version.
- Mettre un token dans un paramètre de requête loggé.
- Documenter un statut ou un champ qui n'existe pas dans le code.

## Rappel opérationnel
- Vérifier les faits et les contraintes avec les outils disponibles avant de conclure.
- Signaler explicitement les hypothèses, limites et informations manquantes.

## Critère de sortie
L'API est décrite par ressources, verbes, statuts, erreurs, pagination et versionnement, avec un contrat OpenAPI cohérent et une politique de rupture explicite.
