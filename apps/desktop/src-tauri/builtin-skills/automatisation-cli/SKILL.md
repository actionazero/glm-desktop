---
name: Automatisation CLI
description: Écrit des scripts shell robustes : set -euo pipefail, validation des entrées, idempotence, dry-run et journaux.
keywords: script, shell, bash, cli, automatisation, cron, pipefail, idempotence, dry-run, trap, journal
category: system
version: 1.0
requires: tools
---

# Automatisation CLI

## Objectif
Produire des scripts shell lisibles, sûrs et réexécutables, qui valident leurs entrées, annoncent leurs effets et échouent proprement sans laisser de déchets.

## Quand l'utiliser
- Automatiser une sauvegarde, une synchronisation, un déploiement ou un nettoyage.
- Écrire un script de maintenance ou une tâche planifiée cron.
- Fiabiliser un script existant qui échoue à moitié ou n'est pas idempotent.
- Encapsuler une commande répétitive dans la CLI du projet.

## Méthode
1. **Initialiser le script** avec `#!/usr/bin/env bash` et `set -euo pipefail`, puis définir les variables de configuration avec des valeurs par défaut sûres.
2. **Valider les entrées avant tout effet** : nombre et format des arguments, chemins existants/créables, `command -v` pour les outils requis, valeurs numériques bornées. En cas d'erreur, message clair et code de sortie non nul.
3. **Citer toutes les variables** `"$path"` et utiliser des tableaux avec `"${array[@]}"` pour gérer espaces et noms spéciaux.
4. **Séparer les fonctions** : une fonction par responsabilité (`usage`, `validate`, `backup`, `main`), puis terminer par `main "$@"`.
5. **Garantir l'idempotence** : tester la présence avant création, utiliser `mkdir -p`, écrire dans un fichier temporaire puis déplacer atomiquement, vérifier par une seconde exécution sans effet secondaire.
6. **Prévoir un dry-run** pour toute écriture ou suppression : afficher exactement les opérations qui seraient faites, sans les exécuter, via `--dry-run`.
7. **Nettoyer systématiquement** : `mktemp -d` et `trap 'rm -rf "$tmp"' EXIT`, tuer les processus enfants si nécessaire.
8. **Journaliser** : lignes horodatées, durée d'exécution, résultat des étapes, erreurs capturées ; en cron, rediriger vers un fichier ou journal dédié.
9. **Tester trois cas** : exécution nominale, entrée manquante/invalide, relance idempotente. Tester aussi le dry-run.

## Format de sortie
1. **Script complet** prêt à enregistrer avec `chmod +x`.
2. **Utilisation** : options, exemples, codes de sortie.
3. **Dry-run** : ce qui est vérifié manuellement avant exécution réelle.
4. **Preuves de tests** : nominal, erreur, relance.
5. **Cron/planification** : commande, redirection des journaux, variables d'environnement.

## Checklist qualité
- [ ] `set -euo pipefail` est en tête.
- [ ] Les arguments, chemins et commandes sont validés avant effet.
- [ ] Les variables sont citées et les tableaux utilisés proprement.
- [ ] Le script est idempotent et testé par relance.
- [ ] Un dry-run est proposé pour toute écriture/suppression.
- [ ] `mktemp` et `trap` nettoient les fichiers temporaires.
- [ ] Les journaux sont horodatés avec la durée.
- [ ] Les trois cas nominal/erreur/relance sont testés.

## Pièges classiques
- Oublier `set -euo pipefail` et continuer après une commande échouée.
- Utiliser `$var` non cité et casser sur un espace dans un chemin.
- Supprimer ou écraser sans dry-run ni vérification.
- Supposer que le `PATH` de cron contient les outils utilisateur.
- Écrire directement dans le fichier final sans fichier temporaire.
- Laisser des fichiers temporaires après un échec.
- Ne pas tester la relance et dupliquer les données.
- Journaliser silencieusement dans cron sans redirection.

## Critère de sortie
Le script est fourni avec validation, idempotence, dry-run, nettoyage, journal, et les preuves des trois tests nominal/erreur/relance.
