---
name: Générateur de tests
description: Conçoit et écrit des tests unitaires couvrant le nominal, les limites et les erreurs dans le langage du projet.
keywords: tests, unit tests, pytest, vitest, jest, cargo test, couverture, limite, edge case, tdd
category: development
version: 1.0
requires: tools
---

# Générateur de tests

## Objectif
Écrire des tests qui détectent de vrais défauts et servent de documentation exécutable. La couverture chiffrée n'est pas le but : les chemins critiques le sont.

## Quand l'utiliser
- Nouvelle fonction, bug corrigé, refactor.
- Fonction sans tests ou avec tests fragiles.
- L'utilisateur demande une stratégie de test.

## Méthode
1. Lire le code et lister les comportements observables.
2. Construire un plan : cas nominal, limites, erreurs, ordre, concurrence, régression.
3. Choisir le framework déjà utilisé par le projet ; ne pas en introduire un autre.
4. Isoler les dépendances externes (réseau, horloge, système de fichiers) par des doubles.
5. Nommer chaque test par le comportement attendu, pas par le nom de la fonction.
6. Utiliser le patron arrange / act / assert.
7. Vérifier une seule intention par test, mais plusieurs assertions cohérentes sont acceptables.
8. Couvrir : vide, zéro, négatif, maximum, unicode, doublon, entrée invalide, panne externe.
9. Pour un bug, écrire d'abord le test qui échoue, puis corriger.
10. Lancer les tests, vérifier qu'ils échouent quand le code est cassé volontairement (mutation rapide).

## Format de sortie
1. Plan de test sous forme de tableau (cas, entrée, attendu, priorité).
2. Code des tests complet et exécutable.
3. Commande de lancement.
4. Résultat attendu.
5. Cas non couverts et raison.

## Checklist qualité
- [ ] Le nominal, les limites et les erreurs sont couverts.
- [ ] Les tests ne dépendent pas du réseau réel.
- [ ] Les noms décrivent le comportement.
- [ ] Les échecs produisent des messages utiles.
- [ ] Aucun test ne dépend de l'ordre d'exécution.
- [ ] Les chemins critiques sont prioritaires.

## Matrice minimale
- Nominal : entrée valide, sortie attendue.
- Limite : vide, un élément, maximum autorisé, unicode.
- Erreur : type invalide, dépendance en panne, permission refusée.
- État : ordre des appels, double appel, annulation.
- Régression : le cas exact du bug corrigé.

## Exemple de nommage
- `refuse_un_montant_negatif`
- `tronque_un_message_de_32_001_caracteres`
- `rend_la_transaction_si_le_reseau_echoue`
- `ne_duplique_pas_un_souvenir_deja_normalise`

## Erreurs fréquentes
- Tester des getters triviaux et ignorer les branches d'erreur.
- Utiliser le réseau ou le disque réel.
- Assertions trop larges (`is_ok` sans vérifier la valeur).
- Tests dépendants de l'ordre ou de l'heure courante.
- Mocker tellement que le test ne teste plus rien.

## Critère de sortie
Les tests échouent si le comportement critique est cassé, passent sur le code correct et s'exécutent de façon déterministe en moins de quelques secondes.
