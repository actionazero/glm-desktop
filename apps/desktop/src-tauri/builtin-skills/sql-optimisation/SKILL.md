---
name: Optimisation SQL
description: Diagnostique et optimise des requêtes SQL : plans d'exécution, index, jointures, sous-requêtes et anti-patterns.
keywords: sql, optimisation, requête, index, plan d'exécution, jointure, explain, base de données, performance, pg, mysql
category: development
version: 1.0
requires: tools
---

# Optimisation SQL

## Objectif
Réduire le temps et le coût d'une requête SQL lente en corrigeant la cause réelle révélée par son plan d'exécution, sans dégrader les écritures ni la lisibilité.

## Quand l'utiliser
- Une requête dépasse le budget de latence ou sature le serveur.
- Une page ou un traitement ralentit à mesure que la table grossit.
- Avant de créer un index ou de réécrire une jointure.
- Quand un `COUNT` ou un rapport devient inexploitable en production.

## Méthode
1. **Mesurer avant/après** : relever la durée, les lignes lues/retournées et le temps CPU avec `EXPLAIN (ANALYZE, BUFFERS)` en PostgreSQL ou `EXPLAIN ANALYZE` en MySQL. Sans mesure de départ, aucune optimisation n'est démontrée.
2. **Identifier le dialecte et le schéma** : PostgreSQL, MySQL ou SQLite, types, index existants, volumétrie approximative et contraintes réelles.
3. **Lire le plan et viser l'étape dominante** : chercher le nœud qui concentre le coût ou les lignes lues (`Seq Scan`, `Nested Loop`, `Hash Join`, tri, filtre).
4. **Repérer les signaux d'alerte** : `Seq Scan` sur une grande table filtrée, estimation de lignes très fausse, `Using filesort` / `Sort` coûteux, `Nested Loop` sur des millions de lignes, lignes lues bien supérieures au résultat.
5. **Corriger la cause racine** : réécrire une sous-requête en `JOIN` ou `EXISTS`, supprimer une jointure inutile, pousser le filtre au plus tôt, éviter les conversions de types implicites.
6. **Concevoir un index utile** : index composite avec colonnes d'égalité d'abord puis plage, index partiel ou couvrant si justifié. Chaque index ajoute un coût d'écriture et de maintenance : justifier par une requête réelle et vérifier le plan après création.
7. **Corriger les anti-patterns** : `LIKE '%x%'` non indexable, fonction sur colonne indexée (`LOWER(col)` sans index d'expression), `DISTINCT` qui masque une jointure dupliquée, `OFFSET` profond remplacé par une pagination par curseur (`WHERE id > ... ORDER BY id LIMIT n`).
8. **Valider sur données réalistes** : comparer les plans avant/après, vérifier le résultat fonctionnel et les temps dans une transaction ou sur une copie de base.

## Format de sortie
1. **Constat mesuré** : requête, plan ou extrait dominant, durée/lignes avant.
2. **Diagnostic** : cause racine en une phrase et étape du plan concernée.
3. **Requête optimisée** : bloc SQL complet avec dialecte précisé.
4. **Index ou migration** : ordre SQL idempotent si nécessaire, avec justification du coût d'écriture.
5. **Vérification** : plan attendu après changement, mesures après et résultat de contrôle.

## Checklist qualité
- [ ] La mesure avant/après est fournie.
- [ ] Le dialecte SQL est explicite.
- [ ] L'étape dominante du plan est identifiée.
- [ ] La requête optimisée renvoie le même résultat métier.
- [ ] Chaque index proposé est justifié par une requête réelle.
- [ ] Le coût d'écriture des index est signalé.
- [ ] Les anti-patterns connus ont été vérifiés.
- [ ] Aucun `UPDATE`/`DELETE` de masse n'est proposé sans garde-fou.

## Pièges classiques
- Optimiser sans mesure puis affirmer un gain non vérifié.
- Ajouter un index sur chaque colonne du `WHERE` et ralentir toutes les écritures.
- Utiliser `SELECT *` ou ramener des colonnes inutiles dans un tri.
- Confondre `EXPLAIN` théorique et `EXPLAIN ANALYZE` réellement exécuté.
- Corriger un symptôme avec `DISTINCT` ou `LIMIT` sans corriger la duplication.
- Garder une pagination `OFFSET` profonde sur une table volumineuse.
- Ignorer une estimation de cardinalité fausse due à des statistiques obsolètes.

## Rappel opérationnel
- Toute modification de masse (`UPDATE`, `DELETE`, migration) doit être précédée d'une sauvegarde et encapsulée dans une transaction quand le SGBD le permet.
- Les conclusions chiffrées restent valables pour le jeu de données et le dialecte testés ; préciser les limites.

## Critère de sortie
La requête finale est fournie avec son dialecte, les mesures avant/après, la justification des index et les vérifications à effectuer avant toute exécution sur des données réelles.
