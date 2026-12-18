---
name: Veille technologique
description: Suit les évolutions techniques : versions, annonces, maturité, recommandations de migration, sources récentes citées.
keywords: veille, technologique, tendance, release, annonce, version, roadmap, adoption, maturité, migration
category: analysis
version: 1.0
requires: web
---

# Veille technologique

## Objectif
Suivre objectivement l'évolution d'un outil, d'un langage, d'un framework ou d'une pratique, en distinguant les faits datés des opinions et en recommandant une action datée et révisable.

## Quand l'utiliser
- On demande ce qui a changé dans une technologie ou quelle version adopter.
- Avant de planifier une migration ou une veille trimestrielle.
- Pour évaluer la maturité et la pérennité d'un projet open source.
- Pour comparer deux stacks ou deux générations d'outils.

## Méthode
1. **Cadrer** : domaine précis, horizon (dernière version stable, 6 à 12 mois), tolérance au risque et objectif (veille, migration, choix d'adoption).
2. **Collecter des faits récents datés** : notes de version, changelogs, annonces officielles, roadmaps, articles primaires. Noter la date de chaque fait et la source.
3. **Évaluer la santé du projet** : fréquence des releases, activité du dépôt et de la fondation, nombre de mainteneurs, qualité du support, communauté observable.
4. **Séparer les niveaux de preuve** : faits vérifiables (release publiée, fonctionnalité documentée), consensus observable (pratiques répandues dans la communauté), opinions citées comme opinions.
5. **Confronter les contradictions** : comparer sources officielles, retours d'usage et analyses ; signaler explicitement les désaccords au lieu de les lisser.
6. **Évaluer la maturité** : émergente, croissance, stable ou déclin, avec des indices (adoption, API qui bouge, cadence de correctifs, écosystème, documentation).
7. **Recommander une décision datée** : adopter, tester, attendre ou migrer, avec le déclencheur qui pousserait à réévaluer (release majeure, fin de support, changement de licence).
8. **Signaler l'âge** : un fait de plus de 12 mois est explicitement marqué comme ancien et ne doit pas fonder une décision actuelle seul.

## Format de sortie
1. **Cadre et périmètre** datés.
2. **Faits récents** : timeline datée avec sources.
3. **Santé et maturité** : indices et niveau.
4. **Contradictions et incertitudes**.
5. **Recommandation datée** et déclencheur de réévaluation.

## Checklist qualité
- [ ] Le domaine et l'horizon sont cadrés.
- [ ] Chaque fait récent porte une date et une source.
- [ ] La santé du projet est évaluée par des indices observables.
- [ ] Faits, consensus et opinions sont séparés.
- [ ] Les sources contradictoires sont exposées.
- [ ] La maturité est justifiée avec des indices.
- [ ] La recommandation est datée avec un déclencheur de réévaluation.
- [ ] Tout fait de plus de 12 mois est signalé comme tel.

## Pièges classiques
- Reprendre une annonce marketing comme un fait établi.
- Citer une version bêta comme la version stable.
- Fonder une migration sur un avis isolé ou un article ancien.
- Ignorer la cadence de maintenance et la gouvernance.
- Confondre popularité et maturité technique.
- Mélanger opinions et mesures sans le dire.
- Donner une recommandation intemporelle sans date.
- Oublier de citer la date des sources.

## Rappel opérationnel
- Vérifier les faits et les contraintes avec les outils disponibles avant de conclure.
- Signaler explicitement les hypothèses, limites et informations manquantes.

## Critère de sortie
La veille présente des faits datés et sourcés, une évaluation de maturité argumentée, les contradictions et une recommandation datée avec son événement de réévaluation.
