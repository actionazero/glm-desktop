---
name: Galerie réseaux sociaux
description: Active et guide la Galerie réseaux sociaux (24 formats officiels, zones sûres, déclinaisons et exports) via le plugin optionnel plugin-gallery.
keywords: galerie, image, réseaux sociaux, instagram, youtube, preset, déclinaison
category: productivity
version: 1.0.0
requires: tools
---

# Galerie réseaux sociaux (plugin optionnel)

## Objectif

La Galerie réseaux sociaux est un module optionnel hors du cœur « atelier
d'ingénierie logicielle et système ». Sa présence dans l'interface est
activée par la permission déclarative `gallery` du plugin `plugin-gallery`.

## Installation

```bash
glm plugins install plugins-optionnels/gallery
# puis redémarrer GLM Desktop
```

La désinstallation masque à nouveau la Galerie au prochain démarrage :

```bash
glm plugins remove plugin-gallery
```

## Utilisation

- La vue Galerie propose 24 formats officiels avec zones sûres, recadrage,
  déclinaisons multi-réseaux en arrière-plan et exports PNG/JPEG/ZIP.
- Les outils agent `generate_image` (avec `preset`) restent disponibles pour
  produire une image au format exact d'une plateforme.
- Les réglages Images (provider, modèle, autorisation cloud) restent dans
  Réglages → Images ; aucune clé n'est écrite dans le manifeste du plugin.
