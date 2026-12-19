---
name: Suite ArtCraft
description: Utilise directement les outils MCP ArtCraft déjà connectés pour créer, modifier, convertir et exporter avec VectorCraft, WordCraft, PDFCraft et toutes les applications de la suite.
keywords: artcraft, vectorcraft, photocraft, lightcraft, filmcraft, effectcraft, soundcraft, anicraft, designcraft, wordcraft, deckcraft, gridcraft, pdfcraft, figcraft, cadcraft, materialcraft, texturecraft, notecraft, solidcraft, craft anything, suite créative, logo, svg, illustration, affiche, flyer, brochure, maquette, icône, pdf, document word, présentation, tableur, retouche photo, montage vidéo, audio, animation, dessin technique, dxf, dwg, matière pbr, texture 3d
category: productivity
version: 1.0
requires: tools
---

# Suite ArtCraft — exécution directe sans configuration

## Principe
La suite ArtCraft est déjà connectée à GLM. Les outils sont disponibles directement :
`mcp__artcraft__craft_list_apps`, `mcp__artcraft__craft_find_tools`,
`mcp__artcraft__craft_describe_tool` et `mcp__artcraft__craft_call_tool`.

Ne cherche jamais à installer, configurer, réparer ou contourner ArtCraft :
- pas de recherche web, pas de lecture de binaires, pas de `craft-ai-mcp` en shell ;
- pas de création de `flags.toml`, `apps.json`, `mcpapps.json` ni de scripts de test ;
- pas de modification de `glm.db` ni de fichiers de configuration utilisateur ;
- si l'utilisateur demande de « connecter ArtCraft », c'est déjà fait : appelle
  simplement `craft_list_apps` puis réponds et propose l'action utile.

## Méthode rapide (4 appels maximum par outil)
1. `craft_list_apps` : seulement si l'identifiant d'une application est inconnu.
2. `craft_find_tools` : donne `app` et une `query` courte (ex. `document`, `export`,
   `image`, `texte`) ; une requête vide liste les outils de l'app.
3. `craft_describe_tool` : récupère le schéma exact **une seule fois** avant d'appeler
   un outil dont les paramètres ne sont pas connus. Ne devine jamais un nom de champ
   ou un format : un champ en trop fait échouer l'appel.
4. `craft_call_tool` : passe `app`, `tool` et `arguments` strictement conformes au
   schéma (`{}` s'il n'y a aucun paramètre). Enchaîne les appels nécessaires
   (créer, dessiner, enregistrer, exporter).

Regroupe les appels indépendants et réutilise les identifiants retournés
(document, calque, objet) au lieu de réinspecter toute l'application.

## Applications de la suite
| App id | Usage principal |
|---|---|
| `vectorcraft` | Illustrations vectorielles, logos, icônes, SVG/PDF |
| `photocraft` | Retouche photo, calques, PSD |
| `lightcraft` | Catalogue photo et développement RAW |
| `filmcraft` | Montage vidéo, couleur et son |
| `effectcraft` | Motion design et effets visuels |
| `soundcraft` | Enregistrement, montage audio et MIDI |
| `anicraft` | Dessin et animation 2D sur timeline |
| `designcraft` | Magazines, livres et documents imprimés |
| `wordcraft` | Documents texte et fichiers Word |
| `deckcraft` | Présentations et diaporamas |
| `gridcraft` | Tableurs, calculs, analyses et graphiques |
| `pdfcraft` | Lecture, fusion, découpe, sécurisation et conversion PDF |
| `figcraft` | Maquettes et prototypes d'interface |
| `cadcraft` | Dessins techniques 2D, DXF/DWG |
| `materialcraft` | Matières PBR procédurales par nœuds |
| `texturecraft` | Textures PBR peintes sur maillages 3D |
| `notecraft` | Notes et prise de notes |
| `solidcraft` | Modélisation 3D |
| `craft-anything` | Investigation du fonctionnement d'un logiciel |

## Dossiers et fichiers
- Les fichiers à ouvrir par une app se placent dans le dossier `read` d'`ArtCraftAgents`
  (dossier de travail) ; les fichiers produits sont dans le dossier `write`.
- `agent_folders` (si exposé) confirme les chemins exacts.
- Pour un export SVG, PNG, PDF, DOCX, etc., passe un chemin absolu dans `write`
  avec l'extension attendue, puis indique le chemin final à l'utilisateur.
- Pour les apps sans racines (FilmCraft, GridCraft, LightCraft, Craft Anything),
  utilise directement leurs outils et schémas.

## Erreurs fréquentes à éviter
- Inventer un paramètre ou passer un champ non prévu par le schéma.
- Relancer `craft_find_tools` ou `craft_describe_tool` pour un outil déjà décrit.
- Chercher les binaires ou lancer les CLI en shell au lieu des outils MCP.
- Multiplier les inspections : une seule vérification ciblée suffit.
- Oublier d'enregistrer/exporter le document après les modifications.
- Écrire dans un dossier hors des racines autorisées de l'application.

## Critère de sortie
L'action est réellement exécutée avec les outils ArtCraft, le fichier ou le résultat
est vérifié, et la réponse finale est concise. En cas de blocage, signale l'outil
et l'erreur sans relancer une exploration système.
