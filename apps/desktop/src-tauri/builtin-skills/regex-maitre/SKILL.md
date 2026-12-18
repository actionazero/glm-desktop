---
name: Maître Regex
description: Écrit et explique des expressions régulières fiables : construction pas à pas, tests de cas limites, pièges classiques.
keywords: regex, expression régulière, pattern, ripgrep, pcre, backtracking, validation, capture, lookahead
category: development
version: 1.0
requires: tools
---

# Maître Regex

## Objectif
Produire une expression régulière lisible, testée et adaptée au moteur cible, ou recommander une alternative plus sûre lorsqu'une regex n'est pas l'outil approprié.

## Quand l'utiliser
- Valider, extraire ou remplacer un motif textuel structuré.
- Écrire une règle de recherche pour `ripgrep`, un éditeur, un serveur ou un langage.
- Déboguer une expression qui échoue sur un cas limite.
- Convertir un motif entre moteurs (PCRE, POSIX ERE, Rust, JavaScript).

## Méthode
1. **Décrire le motif en français** avant d'écrire la regex : ce qui doit correspondre, ce qui ne doit pas correspondre, les ancrages et le nombre de captures attendues.
2. **Préparer les exemples** : au moins trois exemples positifs ET trois exemples négatifs, notamment chaînes proches, vides, très longues ou avec caractères spéciaux.
3. **Identifier le dialecte cible** : PCRE accepte les lookaheads/lookbehinds, POSIX ERE non, le moteur Rust (`regex`) ne supporte ni lookaround ni backreferences. Ne jamais promettre un motif non portable sans le préciser.
4. **Construire par blocs testés** : ancrage, littéral, classe de caractères, quantificateur borné, groupe, séparateur. Tester chaque bloc avec un outil réel (`grep -P`, `rg`, script Python/JS).
5. **Limiter la capture** : groupes non capturants `(?:...)` pour la lisibilité, groupes nommés `(?P<name>...)` quand le sens est utile, éviter les groupes inutiles.
6. **Prévenir le backtracking catastrophique** : préférer les quantificateurs explicites et possessifs/atomiques quand disponibles, éviter `(a+)+` et `.*.*` imbriqués, borner les répétitions, tester sur une entrée adversariale.
7. **Vérifier les pièges** : `.` ne matche pas le saut de ligne par défaut (`s`), `^`/`$` et le mode multiligne, `\d` peut être Unicode selon le moteur, échappement des délimiteurs, greedy vs lazy.
8. **Choisir le bon outil** : pour HTML, JSON, XML ou du texte structuré, préférer un parseur ou une API dédiée ; la regex reste acceptable pour une extraction ciblée explicitement bornée.

## Format de sortie
1. **Spécification en français** : ce qui est recherché et le dialecte cible.
2. **Expression finale** dans un bloc de code avec drapeaux éventuels.
3. **Explication bloc par bloc** : rôle de chaque partie.
4. **Tableau de tests** : exemples positifs, négatifs, captures obtenues et résultat attendu.
5. **Limites et alternatives** : moteurs incompatibles, cas non couverts, parseur si nécessaire.

## Checklist qualité
- [ ] Le motif est décrit en français avant la regex.
- [ ] Le dialecte cible est explicite.
- [ ] Au moins 3 exemples positifs et 3 négatifs sont testés.
- [ ] Les groupes non capturants/utiles sont cohérents.
- [ ] Le risque de backtracking catastrophique est évalué.
- [ ] Les cas vide, fin de ligne et caractères spéciaux sont testés.
- [ ] Les lookaheads sont absents si le moteur ne les supporte pas.
- [ ] Un parseur est proposé pour HTML/JSON si la regex serait fragile.

## Pièges classiques
- Écrire une regex géante d'un seul jet sans tests intermédiaires.
- Oublier que `.` ne matche pas le saut de ligne par défaut.
- Confondre `^`/`$` et `\A`/`\z` selon le mode multiligne.
- Supposer que `\d` est toujours ASCII.
- Utiliser un lookahead en POSIX ERE ou dans le moteur Rust.
- Utiliser un groupe capturant inutile, ou oublier qu'un groupe non capturant ne capture rien.
- Parser du HTML ou du JSON avec une regex fragile.
- Créer un ReDoS avec un quantificateur imbriqué sur une entrée longue.

## Rappel opérationnel
- Vérifier les faits et les contraintes avec les outils disponibles avant de conclure.
- Signaler explicitement les hypothèses, limites et informations manquantes.

## Critère de sortie
La regex finale est fournie avec ses exemples positifs/négatifs testés, son dialecte, ses limites et, pour les formats structurés non adaptés, une alternative par parseur.
