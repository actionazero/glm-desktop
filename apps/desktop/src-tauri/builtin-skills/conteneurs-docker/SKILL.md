---
name: Conteneurs Docker
description: Écrit et débogue des Dockerfiles et compose : images légères multi-étapes, secrets, volumes, réseau et diagnostic.
keywords: docker, dockerfile, conteneur, image, compose, volume, réseau, entrypoint, alpine, registry
category: development
version: 1.0
requires: tools
---

# Conteneurs Docker

## Objectif
Construire des images reproductibles, légères et sûres, et diagnostiquer un conteneur ou un compose qui échoue sans modifier l'hôte par accident.

## Quand l'utiliser
- Écrire ou relire un Dockerfile ou un fichier compose.
- Réduire la taille d'une image ou accélérer les builds.
- Diagnostiquer un conteneur qui redémarre, un volume vide ou un réseau inaccessible.
- Préparer un déploiement local ou CI reproductible.

## Méthode
1. **Épingler la base** : image de base versionnée (jamais `latest`), variante slim/alpine si compatible avec les dépendances, architecture précisée.
2. **Construire en multi-étapes** : étape de build avec dépendances et compilation, étape finale minimale qui ne copie que les artefacts nécessaires. Ne pas laisser les outils de compilation dans l'image finale.
3. **Ordonner les couches pour le cache** : copier d'abord les fichiers de dépendances (`package.json`, `Cargo.toml`, `requirements.txt`) et installer avant de copier le code source.
4. **Utiliser un utilisateur non root** : créer un utilisateur dédié, changer les permissions nécessaires, déclarer `USER` avant l'entrée.
5. **Gérer les secrets correctement** : jamais de secret en couche, dans `ARG`/`ENV` persistants ou dans l'historique ; utiliser `--mount=type=secret` au build et un gestionnaire de secrets à l'exécution.
6. **Respecter le modèle du conteneur** : un processus principal par conteneur, logs sur stdout/stderr, `ENTRYPOINT` pour l'exécutable et `CMD` pour les arguments par défaut, gestion de SIGTERM par un init/trap si nécessaire.
7. **Écrire un `.dockerignore`** : exclure `.git`, `node_modules`, `target`, artefacts locaux, fichiers d'environnement et secrets.
8. **Composer proprement** : réseau explicite, volumes nommés pour les données persistantes, `depends_on` avec `healthcheck` quand l'ordre compte, limites de ressources et redémarrage réfléchi.
9. **Diagnostiquer par preuves** : `docker logs`, `docker inspect`, `docker history`, `docker compose config`, taille d'image et test de démarrage sur volume vierge.

## Format de sortie
1. **Dockerfile ou compose** complet avec commentaires ciblés.
2. **Justification des choix** : base, multi-étapes, cache, sécurité, secrets.
3. **Commandes de build et de lancement** reproductibles.
4. **Diagnostic** : commandes de vérification et résultat attendu.
5. **Risques restants** : volumes, ports, dépendances externes.

## Checklist qualité
- [ ] La base est versionnée et pas `latest`.
- [ ] Le build est multi-étapes quand pertinent.
- [ ] Les dépendances sont copiées avant le code pour le cache.
- [ ] L'image finale s'exécute en `USER` non root.
- [ ] Aucun secret n'apparaît en couche ou dans l'historique.
- [ ] `.dockerignore` exclut les fichiers sensibles et lourds.
- [ ] `ENTRYPOINT`/`CMD` sont cohérents et SIGTERM est géré.
- [ ] Les logs partent sur stdout/stderr et un healthcheck protège les dépendances.

## Pièges classiques
- Mettre la clé API dans `ENV` ou `ARG` et croire qu'elle est supprimée par la suite.
- Copier tout le dépôt avant `npm install`/`cargo build`, ce qui casse le cache.
- Exécuter en root et monter des volumes accessibles à l'hôte.
- Utiliser `depends_on` sans healthcheck et lancer l'application avant la base.
- Stocker des données dans le conteneur sans volume nommé.
- Laisser un processus secondaire en arrière-plan et un PID 1 qui ignore SIGTERM.
- Publier une image alpine incompatible avec un binaire glibc.
- Utiliser `docker exec` pour corriger manuellement un conteneur au lieu de corriger l'image.

## Critère de sortie
Le Dockerfile/compose final est minimal, sécurisé, reproductible, avec une procédure de build, de lancement et de diagnostic vérifiable.
