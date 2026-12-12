---
name: Débogage systématique
description: Reproduit, isole, formule une hypothèse, teste et corrige un bug sans deviner.
keywords: débogage, debugging, bug, erreur, trace, reproduire, isoler, bisection, crash, debug
category: development
version: 1.0
requires: tools
---

# Débogage systématique

## Objectif
Identifier la cause racine d'un comportement incorrect et la corriger, avec une preuve reproductible. Interdit de « corriger au hasard » ou de masquer l'erreur.

## Quand l'utiliser
- Un programme plante, renvoie un résultat faux ou se bloque.
- Un test échoue de façon intermittente.
- L'utilisateur décrit un bug sans cause évidente.

## Méthode
1. **Reproduire** : obtenir un cas minimal, commande exacte, entrée, sortie attendue, sortie observée.
2. **Encoder** le cas en test ou en script reproductible avant de modifier le code.
3. **Isoler** : commenter, bissecter, désactiver des couches. En git, utiliser `git bisect` si le bug est apparu entre deux versions.
4. **Lire les preuves** : logs, traces, code de sortie, variables aux frontières, pas seulement le message d'erreur.
5. **Formuler une hypothèse falsifiable** : « si X est la cause, alors Y doit se produire ».
6. **Tester l'hypothèse** avec un changement minimal ou une instrumentation temporaire.
7. Si l'hypothèse est fausse, l'écrire et passer à la suivante ; ne pas empiler les correctifs.
8. **Corriger** la cause racine, pas le symptôme. Retirer l'instrumentation.
9. **Vérifier** : le test initial passe, les tests voisins passent, le cas réel passe.
10. **Documenter** : cause, portée, correctif, prévention.

## Format de sortie
- Symptôme reproduit (commande, entrée).
- Cause racine démontrée.
- Preuve (log/test avant/après).
- Correctif proposé ou appliqué.
- Tests ajoutés.
- Risques de régression.

## Checklist qualité
- [ ] Le bug est reproductible avant correction.
- [ ] Le correctif traite la cause, pas le symptôme.
- [ ] Aucun `try/except` silencieux ajouté.
- [ ] Les logs ajoutés sont retirés ou utiles en production.
- [ ] Un test empêche le retour du bug.
- [ ] Aucune hypothèse n'est présentée comme un fait.

## Erreurs fréquentes
- Changer deux choses à la fois puis ne plus savoir laquelle a agi.
- Se fier au dernier message de log au lieu du premier symptôme.
- Corriger une conséquence visible sans remonter à la cause.
- Relancer les tests sans avoir reproduit le bug initial.
- Oublier les différences d'environnement (version, données, fuseau, permissions).

## Exemple de boucle
1. Le test échoue une fois sur trois.
2. Instrumenter l'ordre des appels et l'horloge.
3. Hypothèse : deux tâches écrivent dans le même fichier temporaire.
4. Test : exécuter en parallèle avec des identifiants distincts.
5. Résultat : l'échec disparaît ; la cause est confirmée.
6. Correctif : nom de fichier unique, verrou supprimé.
7. Garde : test parallèle ajouté.

## Critère de sortie
Le bug est corrigé si la reproduction initiale passe, si un test la couvre et si aucune autre hypothèse non testée n'a été présentée comme certaine.
