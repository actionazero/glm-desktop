---
name: Accessibilité web
description: Applique WCAG en pratique : sémantique, clavier, contrastes, formulaires, focus et tests outillés réels.
keywords: accessibilité, wcag, a11y, rgaa, clavier, contraste, aria, lecteur d'écran, focus, formulaire, alt
category: development
version: 1.0
requires: tools
---

# Accessibilité web

## Objectif
Rendre une interface web utilisable par tous, notamment au clavier, au lecteur d'écran et avec une vue basse, en s'appuyant sur WCAG 2.2 et des vérifications manuelles réelles.

## Quand l'utiliser
- Concevoir ou relire un composant, une page ou un formulaire.
- Corriger des violations axe/Lighthouse ou un parcours clavier cassé.
- Préparer une mise en conformité RGAA/WCAG.
- Vérifier un dialogue modal, un menu, un combobox ou une grille de données.

## Méthode
1. **Partir du HTML sémantique** : `button` pour une action, `a href` pour une navigation, `h1` unique puis hiérarchie cohérente, `label` relié au contrôle, `fieldset`/`legend` pour les groupes de radios.
2. **Limiter l'ARIA au strict nécessaire** : préférer l'élément natif ; si ARIA est requis, respecter le motif complet (`aria-expanded`, `aria-controls`, `aria-modal`, gestion du focus) et ne jamais poser un rôle sans comportement clavier associé.
3. **Garantir le clavier** : ordre de tabulation logique, toutes les actions atteignables, `:focus-visible` visible en permanence, jamais `outline: none` sans remplacement, piège de focus dans les dialogues et échappement par Échap.
4. **Mesurer les contrastes** : 4,5:1 minimum pour le texte normal, 3:1 pour le grand texte et les composants graphiques essentiels ; vérifier aussi les états focus, hover, disabled et les textes sur images.
5. **Écrire les alternatives** : `alt` descriptif pour une image porteuse de sens, `alt=""` pour une image purement décorative, pas de texte utile uniquement dans une image, icônes décoratives en `aria-hidden`.
6. **Soigner les formulaires** : chaque champ a un label, les erreurs sont reliées par `aria-describedby`, le message d'erreur est annoncé (`role="alert"` ou zone live), les champs obligatoires sont indiqués autrement que par la couleur.
7. **Tester réellement** : lancer axe/Lighthouse, puis parcourir la page au clavier seul, vérifier avec un lecteur d'écran ou un mode vocal si possible, contrôler le zoom 200 % et le mode sombre/clair.
8. **Documenter les limites** : ce qui n'a pas pu être testé (lecteur d'écran, appareil) est signalé honnêtement.

## Format de sortie
1. **Constats priorisés** : bloquant, majeur, mineur, avec localisation et impact.
2. **Corrections** : extrait HTML/CSS/JS concret par constat.
3. **Résultats outillés** : violations axe/Lighthouse avant/après.
4. **Parcours clavier** : ce qui a été testé et le résultat.
5. **Points restant à vérifier manuellement**.

## Checklist qualité
- [ ] Le HTML sémantique est privilégié avant ARIA.
- [ ] Toutes les actions sont atteignables au clavier.
- [ ] Le focus visible n'est jamais supprimé sans remplacement.
- [ ] Les contrastes 4,5:1 et 3:1 sont vérifiés.
- [ ] Les `alt` sont descriptifs ou décoratifs selon le cas.
- [ ] Les erreurs de formulaire sont reliées aux champs.
- [ ] Les motifs ARIA (dialog, combobox) gèrent le focus.
- [ ] Les tests outillés et manuels sont distingués.

## Pièges classiques
- Mettre `onClick` sur une `div` sans rôle ni clavier.
- Ajouter `role="button"` sans gérer Entrée/Espace.
- Utiliser `aria-label` à la place d'un texte visible cohérent.
- Supprimer le focus pour des raisons esthétiques.
- Utiliser la couleur seule pour signaler une erreur ou un état.
- Mettre un `alt` générique « image » ou un long paragraphe.
- Ouvrir un dialogue sans piéger le focus ni le restituer.
- Déclarer « accessible » après un seul score Lighthouse.

## Rappel opérationnel
- Vérifier les faits et les contraintes avec les outils disponibles avant de conclure.
- Signaler explicitement les hypothèses, limites et informations manquantes.

## Critère de sortie
Les corrections sont concrètes, les violations outillées ont baissé, le parcours clavier a été réellement testé et les vérifications manuelles restantes sont listées.
