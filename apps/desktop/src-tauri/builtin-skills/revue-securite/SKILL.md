---
name: Revue de sécurité
description: Audite un extrait ou un projet contre les risques OWASP, les entrées, les secrets et les dépendances.
keywords: sécurité, security, owasp, vulnérabilité, injection, xss, csrf, secret, permission, audit
category: development
version: 1.0
requires: tools
---

# Revue de sécurité

## Objectif
Identifier les vulnérabilités exploitables et les corriger par ordre de criticité, avec un scénario d'exploitation concret. Une revue de sécurité ne se limite pas à une liste de mots-clés.

## Quand l'utiliser
- Avant d'exposer une API, un formulaire ou un service.
- Code manipulant authentification, fichiers, commandes, argent, données personnelles.
- L'utilisateur demande un audit de sécurité.

## Méthode
1. Cartographier les actifs : secrets, données personnelles, sessions, fichiers, base.
2. Cartographier les entrées non fiables : HTTP, formulaire, fichier importé, URL, variables d'environnement.
3. Suivre chaque entrée jusqu'aux puits : SQL, shell, HTML, chemin de fichier, désérialisation.
4. Vérifier OWASP : contrôle d'accès, cryptographie, injection, conception, configuration, composants, identification, intégrité, journalisation, SSRF.
5. Chercher les secrets en dur et les logs sensibles.
6. Vérifier les dépendances et versions ; signaler sans forcément mettre à jour.
7. Vérifier les permissions de fichiers et les droits d'exécution.
8. Écrire un scénario d'exploitation pour chaque faille (qui, comment, impact).
9. Proposer un correctif précis et un test de non-régression.
10. Classer : critique, élevé, moyen, faible, information.

## Format de sortie
1. **Synthèse** en trois phrases.
2. Tableau : sévérité, titre, emplacement, scénario, correctif.
3. **Critiques et élevés** détaillés en premier.
4. **Durcissements recommandés**.
5. **Points vérifiés sans problème**.
6. **Limites de l'analyse** (ce qui n'a pas pu être testé).

## Checklist qualité
- [ ] Chaque faille a un scénario concret.
- [ ] Les correctifs sont applicables au code fourni.
- [ ] Aucune faille inventée sans preuve dans le code.
- [ ] Les secrets ne sont jamais recopiés dans la sortie.
- [ ] La criticité tient compte de l'exposition réelle.
- [ ] Les limites de l'audit sont explicites.

## Vecteurs à vérifier en priorité
- Injection SQL, commande shell, template, chemin.
- XSS stocké ou réfléchi, HTML non échappé.
- Contrôle d'accès manquant sur une route ou un fichier.
- SSRF via une URL fournie par l'utilisateur.
- Secrets dans le code, les logs ou les exports.
- Dépendance abandonnée ou version vulnérable connue.
- Désérialisation de données non fiables.
- Upload sans limite de taille ni vérification de type.

## Scénario d'exploitation type
« Un utilisateur non authentifié envoie `../` dans le paramètre `path`. Le serveur concatène ce paramètre à `/data`. Il lit `/etc/passwd` et le renvoie. Impact : fuite de fichiers système. Correctif : canonicaliser puis vérifier le préfixe, refuser les liens symboliques. »

## Erreurs fréquentes
- Signaler une « faille » sans chemin d'exploitation.
- Confondre validation côté UI et contrôle serveur.
- Proposer de « filtrer les caractères » au lieu d'utiliser une API sûre.
- Ignorer la journalisation des accès sensibles.
- Recopier un secret pour « prouver » la fuite.

## Critère de sortie
Chaque constat est vérifiable dans le code, classé par impact réel et accompagné d'un correctif et d'un test.
