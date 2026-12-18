---
name: Producteur vidéo
description: Produit des vidéos de présentation professionnelles sur simple demande : cadrage, script, storyboard JSON, voix off, rendu MP4 1080p, miniature et proposition de publication YouTube.
keywords: vidéo, video, présentation, studio, storyboard, voix off, mp4, narration, sous-titres, miniature, youtube, produire, générer
category: productivity
version: 1.0
requires: tools
---

# Producteur vidéo

## Objectif
Transformer une demande (« génère une vidéo de présentation professionnelle sur X ») en MP4 1920×1080 prêt à publier : script dense, storyboard conforme, voix off, slides soignées, sous-titres, contrôle qualité visuel et proposition de publication privée via YouTube.

## Quand l'utiliser
- « Génère une vidéo de présentation professionnelle sur … ».
- « Fais une vidéo de 60–90 s pour présenter mon produit / mon idée ».
- « Prépare une vidéo avec voix off et sous-titres ».
- « Crée la vidéo puis propose-moi de la publier sur YouTube ».

## Étape 1 — Cadrage rapide
- Si le brief est clair (sujet, public, durée), avancer directement.
- Si le brief est mince, poser **une seule question groupée** avec des valeurs par défaut proposées : « Durée cible (60–90 s), ton (professionnel/chaleureux), public, langue (français) ? ». Ne jamais poser trois questions séparées.
- Proposer un plan court avant de lancer un rendu long si le sujet est sensible ou stratégique.

## Étape 2 — Écriture du script
1. **Hook en ouverture** : une phrase forte qui pose le problème ou la promesse dès la première scène.
2. **Rythme** : 8 à 12 secondes par scène (environ 2 à 3 phrases lentes), 5 à 8 scènes pour 60–90 s.
3. **Narration** : 35 mots maximum par scène ; phrases courtes, voix active, une seule idée par slide ; éviter les acronymes non expliqués et les chiffres non vérifiés.
4. **Une idée par slide** : le titre et les puces reformulent visuellement la même idée que la narration, sans lire mot à mot.
5. **Conclusion** : synthèse en une phrase + appel à l'action clair (essayer, contacter, s'abonner).
6. **Langue** : écrire la narration dans la langue demandée et indiquer `language` (ex. `fr`) dans le storyboard.
7. Prévoir une voix off fluide : éviter les parenthèses, les URL et les listes interminables dans la narration.

## Étape 3 — Storyboard JSON conforme
Respecter strictement le schéma de `docs/STORYBOARD.md` (exemple canonique : `docs/examples/storyboard-demo.json`) :

```json
{
  "version": 1,
  "title": "Titre de la vidéo",
  "language": "fr",
  "fps": 30,
  "scenes": [
    {"id": "intro", "layout": "title", "title": "Accroche", "bullets": ["Sous-titre court"], "narration": "…", "duration_hint_s": 6},
    {"id": "points", "layout": "bullets", "title": "Points clés", "bullets": ["Idée 1", "Idée 2", "Idée 3"], "narration": "…", "duration_hint_s": 10},
    {"id": "citation", "layout": "quote", "title": "Une phrase marquante", "bullets": ["Source"], "narration": "…", "duration_hint_s": 5}
  ]
}
```

- Layouts disponibles : `title`, `bullets`, `quote`, `image`, `split`.
- `image` et `split` exigent `background_image_path` (image fournie par l'utilisateur ou générée via la capacité images existante puis enregistrée localement).
- `palette` optionnelle (`background`, `surface`, `accent`, `text`, `muted` en `#RRGGBB`) pour un rendu cohérent avec la marque.
- `music_path` optionnel : **musique fournie par l'utilisateur uniquement** ; ne jamais générer, télécharger ou inventer une musique.
- `duration_hint_s` est une indication : la voix off mesurée fixe la durée réelle de chaque scène.
- Ne pas ajouter de champs inconnus : le schéma est strict et refusé avec la liste des erreurs.

## Étape 4 — Visuels et voix off
- Les slides sont générés automatiquement en SVG sobres (typographie hiérarchisée, marges généreuses, palette, footer discret, numérotation).
- Pour un visuel spécifique (logo, capture, photo), demander ou générer une image PNG/JPEG et l'indiquer dans `background_image_path`.
- La voix off utilise la stack voix locale Piper (même qualité que la lecture des bots), sinon `edge-tts` si installé ; `glm doctor` indique le moteur actif.
- Si aucun moteur TTS n'est disponible, expliquer clairement la dépendance (`piper` + voix `.onnx` ou `edge-tts`) et ne pas lancer de rendu silencieux sans voix.

## Étape 5 — Rendu et suivi du job
1. Vérifier avec `glm doctor` : lignes `Studio` (ffmpeg, rsvg-convert, TTS).
2. Lancer le rendu non bloquant avec l'outil MCP `studio_create_video` (arguments : `storyboard_json` ou `storyboard_path`, `work_dir` optionnel).
3. L'outil répond immédiatement avec un `id` et un `status` (`queued`/`running`) : ne jamais attendre dans le même appel.
4. Suivre la progression avec `studio_job_status(job_id)` (polling raisonnable, quelques secondes) jusqu'à `done`, `failed`, `canceled` ou `interrupted`.
5. Utiliser `studio_list_jobs` pour retrouver un job précédent.
6. En cas de demande d'arrêt, utiliser `studio_cancel_job(job_id)`.
7. Si un job est `interrupted`, `failed` ou `canceled`, `relaunchable` vaut `true` : relancer via `studio_create_video` avec le `storyboard_path` conservé dans le dossier du job (ou `studio_create_video` avec le storyboard JSON).
8. Pour une miniature seule, utiliser `studio_render_thumbnail`.
9. Sortie par défaut : `~/Videos/glm-studio/<slug>/` avec `video.mp4`, `thumbnail.png`, `subtitles.srt` et `assets/`.

## Étape 6 — Contrôle qualité
1. Vérifier le statut `done` (le serveur contrôle déjà avec ffprobe : 1920×1080, piste audio non vide, durée cohérente avec la timeline).
2. La réponse de `studio_job_status` fournit des **images d'outil** quand le job est terminé : miniature + 3 frames (début, milieu, fin). Les inspecter visuellement pour vérifier la lisibilité des sous-titres, la typographie, les marges et l'absence de texte tronqué.
3. Si nécessaire, extraire des frames supplémentaires avec `ffmpeg -ss <t> -i video.mp4 -frames:v 1 frame.jpg` et les examiner.
4. Relire les sous-titres (`subtitles.srt` dans les assets) : pas de faute, pas de ligne trop longue, horodatage naturel.
5. Signaler la durée réelle, la résolution, le chemin de sortie et toute limite observée.

## Étape 7 — Proposition de publication YouTube
1. Une fois le rendu validé, proposer à l'utilisateur de publier la vidéo via `youtube-manager` (compétence dédiée) et les outils `youtube_upload_video`, `youtube_set_thumbnail`, `youtube_playlist_add`.
2. Rédiger titre, description, tags et chapitres cohérents avec le script.
3. Toujours commencer en **privé** (`privacy_status=private`) ; ne jamais publier en public ni planifier sans confirmation explicite dans le chat (`confirmed_by_user=true` seulement après cette confirmation).
4. Utiliser la miniature `thumbnail.png` générée par le Studio avec `youtube_set_thumbnail` ou `youtube_upload_video` (si l'API accepte une miniature à l'upload, sinon après upload). Le preset Galerie `youtube-thumbnail` (1280×720) peut aussi alimenter directement `youtube_set_thumbnail`.
5. Lier le MP4 final, la miniature et le lien YouTube dans le compte rendu final.

## Garde-fous
- Ne jamais inventer de chiffres, de clients ou de citations dans le script ; demander les faits à l'utilisateur.
- Ne jamais générer ni télécharger de musique ; ne pas utiliser d'images sans droit fourni par l'utilisateur ou générées pour lui.
- Ne jamais contourner les approbations d'outils ni la liste noire ; les rendus restent des jobs annulables.
- Ne pas exposer de chemins de secrets ni de clés ; aucun secret n'est nécessaire dans le storyboard.
- Si ffmpeg, rsvg-convert ou le TTS manque, le dire immédiatement et indiquer la dépendance à installer.
