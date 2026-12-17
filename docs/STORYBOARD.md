# Storyboard du Studio vidéo

Le Studio vidéo produit un MP4 1920×1080 (H.264/AAC, `+faststart`) à partir
d'un storyboard JSON strict. Tout champ inconnu ou toute valeur invalide est
refusé avec la liste complète des erreurs.

## Exemple canonique

`docs/examples/storyboard-demo.json` est l'exemple de référence, validé par
les tests de la crate `glm-studio` :

```json
{
  "version": 1,
  "title": "GLM Desktop en 60 secondes",
  "language": "fr",
  "fps": 30,
  "scenes": [
    {
      "id": "intro",
      "layout": "title",
      "title": "GLM Desktop",
      "bullets": ["Assistant local, privé et extensible"],
      "narration": "GLM Desktop réunit vos modèles, vos documents et vos outils dans une seule interface locale.",
      "duration_hint_s": 5
    }
  ],
  "music_path": "/chemin/musique-fournie.mp3",
  "palette": {
    "background": "#0F172A",
    "surface": "#1E293B",
    "accent": "#38BDF8",
    "text": "#F8FAFC",
    "muted": "#94A3B8"
  }
}
```

## Schéma

- `version` : `1` (obligatoire).
- `title` : 120 caractères maximum.
- `language` : code BCP 47 simple (`fr`, `en-US`, …).
- `fps` : 15 à 60 (30 recommandé).
- `scenes` : 1 à 40 scènes, identifiants uniques (`a-z`, `0-9`, `-`, `_`).
  - `id`, `layout`, `narration` obligatoires (narration ≤ 1000 caractères).
  - `layout` : `title`, `bullets`, `quote`, `image`, `split`.
  - `title`, `bullets` (8 puces max, 160 caractères max chacune) selon le layout.
  - `background_color` (hexadécimal `#RRGGBB`) optionnel.
  - `background_image_path` obligatoire pour `image` et `split` (image
    fournie par l'utilisateur, PNG/JPEG/WebP/GIF, incorporée en data URI).
  - `duration_hint_s` : indication 1–90 s ; **la durée réellement mesurée de
    la voix off fait foi** et recalcule la durée de la scène.
- `music_path` optionnel : musique **fournie par l'utilisateur** ; elle n'est
  jamais générée ni téléchargée. Le mixage applique un ducking
  (`sidechaincompress`) sous la voix.
- `palette` optionnelle : `background`, `surface`, `accent`, `text`, `muted`
  (valeurs `#RRGGBB`).

## Rendu

1. Slides SVG sobres et professionnels (marges généreuses, hiérarchie
   typographique, numérotation et footer discret), rendues en PNG 1920×1080
   par `rsvg-convert`.
2. Voix off scène par scène (Piper local avec une voix `.onnx`, sinon
   `edge-tts`), durée mesurée par `ffprobe`.
3. Sous-titres SRT générés depuis les narrations et les durées mesurées,
   incrustés dans la vidéo (burn-in libass).
4. Montage `ffmpeg` : zoompan discret (Ken Burns), transitions `xfade`,
   mixage voix + musique avec ducking optionnel, encodage H.264/AAC,
   `+faststart`.
5. Miniature 1280×720 PNG dérivée de la scène titre.
6. Contrôle qualité `ffprobe` (1920×1080, piste audio, durée cohérente avec
   la timeline) : le job n'est `done` que si tout est conforme.

## Sortie et jobs

- Sortie par défaut : `~/Videos/glm-studio/<slug>/` (ou `work_dir` fourni).
- Fichiers : `storyboard.json`, `subtitles.srt`, `video.mp4`,
  `thumbnail.png`, `assets/` (slides, voix par scène, clips).
- Jobs persistés dans `studio_jobs` / `studio_assets` ; un job `running` au
  redémarrage est marqué `interrupted` et peut être relancé.

## Prérequis

- `ffmpeg` et `ffprobe` (encodage, mixage, mesure) ;
- `rsvg-convert` (paquet `librsvg`) ;
- moteur TTS : voix Piper de l'application (`~/.local/share/glm-desktop/tts/voices/*.onnx`)
  ou `edge-tts` (optionnel).
