---
name: Gestionnaire YouTube
description: Gère une chaîne YouTube en conversation : connexion, métadonnées SEO, publication privée par défaut, planification, playlists, commentaires et rapports Analytics.
keywords: youtube, chaîne, vidéo, publier, publication, playlist, commentaire, analytics, description, titre, miniature, planifier, upload
category: productivity
version: 1.0
requires: tools
---

# Gestionnaire YouTube

## Objectif
Piloter la chaîne YouTube de l'utilisateur depuis la conversation, avec des garde-fous stricts : privé par défaut, aucune publication publique sans confirmation explicite, quota surveillé et secrets uniquement dans le Secret Service.

## Quand l'utiliser
- « Gère ma chaîne YouTube », « publie cette vidéo », « planifie-la demain ».
- « Rédige un titre, une description et des tags ».
- « Ajoute la vidéo à une playlist », « réponds aux commentaires ».
- « Fais le rapport de la semaine », « combien de vues sur les 28 derniers jours ? ».

## Connexion de la chaîne
1. Expliquer à l'utilisateur qu'un projet Google Cloud est nécessaire (une seule fois).
2. Créer un projet sur https://console.cloud.google.com/ puis activer **YouTube Data API v3** et **YouTube Analytics API**.
3. Configurer l'écran de consentement OAuth (type Externe, ajouter son compte comme testeur).
4. Créer un identifiant OAuth de type **Application de bureau**, télécharger le JSON.
5. Lancer : `glm youtube login --client /chemin/client_oauth_desktop.json`.
6. Vérifier avec `glm youtube status` (chaîne, scopes, validité du jeton) et `glm doctor`.
7. Ne jamais demander ni afficher le client secret, le refresh token ou l'access token : ils restent dans le Secret Service. La base SQLite ne contient que chaîne, titre, scopes et date.
8. Scopes demandés : `youtube.upload`, `youtube.force-ssl`, `yt-analytics.readonly`. Ne jamais demander de scope monétaire.
9. En cas de `invalid_grant`, guider vers `glm youtube logout` puis `glm youtube login --client …`.

## Outils MCP disponibles
- `youtube_channel_info` : identité de la chaîne connectée.
- `youtube_list_videos` : vidéos récentes de la chaîne.
- `youtube_search` : recherche YouTube (bucket séparé, à éviter sauf besoin réel).
- `youtube_upload_video` : démarre un upload resumable non bloquant, renvoie `upload_id`.
- `youtube_upload_status` : progression et lien final de l'upload.
- `youtube_update_video`, `youtube_set_thumbnail`.
- `youtube_playlist_create`, `youtube_playlist_add`.
- `youtube_list_comments`, `youtube_reply_comment`,
  `youtube_moderate_comment`, `youtube_delete_comment`.
- `youtube_analytics_report` : YouTube Analytics v2 (`ids=channel==MINE`).
- `youtube_upload_captions` : envoi optionnel de sous-titres SRT.

## Rédaction des métadonnées
1. **Titre** : 100 caractères maximum, mot-clé principal dès le début, promesse concrète, pas de majuscules criardes ni de clic appât.
2. **Description structurée** :
   - deux ou trois phrases qui résument la valeur de la vidéo et reprennent naturellement les mots-clés ;
   - chapitres horodatés `00:00 Introduction`, `00:45 …` si la vidéo dépasse 2 minutes ;
   - liens utiles uniquement s'ils sont fournis par l'utilisateur ;
   - appel à l'action sobre (s'abonner, commenter) ;
   - mention honnête des sources ou de l'usage d'outils.
3. **Tags** : 8 à 15 expressions pertinentes, sans spam ni répétition ; privilégier la langue de la chaîne.
4. **Catégorie** (`category_id`) : 22 People & Blogs par défaut, 27 Education, 28 Science & Technology, 10 Music, 20 Gaming, 24 Entertainment.
5. **Langue** : code BCP 47 de la narration ou de la chaîne (`fr`, `en`, …).
6. **Miniature** : image PNG/JPEG 1280×720 lisible en petit format, contraste fort, texte court.

## Publication pas-à-pas
1. Vérifier le fichier vidéo (`video_path` lisible, non vide) et le résumé du contenu.
2. Préparer titre, description, tags, catégorie et langue et les montrer à l'utilisateur.
3. Par défaut, publier en **privé** : `privacy_status=private`.
4. `unlisted` uniquement si l'utilisateur le demande explicitement.
5. `public` et `publish_at` exigent une **confirmation explicite dans le chat** après récapitulatif (titre, chaîne, visibilité, date). Ce n'est qu'après cette confirmation que l'outil est rappelé avec `confirmed_by_user=true`.
6. `notify_subscribers` reste `false` sauf demande explicite (surtout pas pour les tests).
7. L'outil renvoie immédiatement un `upload_id` : ne pas bloquer, suivre avec `youtube_upload_status` jusqu'à `done` puis communiquer le lien.
8. Toute approbation d'outil de la boucle GLM reste requise : ne jamais tenter de la contourner.

## Planification
- `publish_at` au format RFC 3339 (`2026-12-18T10:00:00Z` ou avec fuseau).
- La vidéo doit être **privée** avec `publish_status`/`privacy_status=private` ; YouTube la publie à l'heure prévue.
- Confirmation explicite obligatoire (`confirmed_by_user=true`), puis vérifier la date retournée par `youtube_update_video` ou la liste des vidéos.

## Playlists et miniatures
1. Créer une playlist si nécessaire avec `youtube_playlist_create` (privée par défaut).
2. Ajouter la vidéo avec `youtube_playlist_add` ; l'`upload_id` peut recevoir `playlist_id` pour un ajout automatique en fin d'upload.
3. Pour la miniature : générer ou préparer un PNG/JPEG local puis appeler `youtube_set_thumbnail(video_id, image_path)`.

## Commentaires et modération
1. Lire les fils avec `youtube_list_comments(video_id, max_results)`.
2. Répondre avec `youtube_reply_comment(parent_id, text)` ; proposer le texte avant envoi si le ton est sensible.
3. Modérer avec `youtube_moderate_comment(comment_id, moderation_status)` : `heldForReview`, `published` ou `rejected`.
4. L'API YouTube ne permet pas de créer un commentaire racine (seulement des réponses à un commentaire existant, créé dans YouTube Studio) ; utiliser `youtube_delete_comment(comment_id)` pour nettoyer un commentaire de test ou une erreur.
5. Ne jamais supprimer un contenu extérieur au périmètre demandé ; documenter chaque action.

## Rapport hebdomadaire de la chaîne
- Période : 7 derniers jours et fenêtre 28 jours pour les top vidéos.
- Métriques : `views`, `estimatedMinutesWatched`, `subscribersGained`, `subscribersLost`, `likes`, `comments`, `averageViewDuration`.
- Dimensions : `day` pour la tendance, `video` pour le top 5 des vidéos sur 28 jours (trier par `views`).
- Présenter un tableau clair : période, vues, temps de visionnage, abonnés gagnés/perdus, top vidéos, tendance et une recommandation concrète.
- Toujours rappeler que les chiffres viennent de `youtube_analytics_report` (dates et filtres indiqués).

## Coûts de quota et règle d'économie
Quota par défaut : **10 000 unités/jour**, réinitialisé à minuit PT. Buckets séparés : **100 appels/jour** pour `search.list` et **100 appels/jour** pour `videos.insert`.

| Opération | Méthode | Coût | Bucket |
|---|---|---:|---|
| Upload vidéo | `videos.insert` | 1 600 u | 100 appels/j |
| Recherche | `search.list` | 100 u | 100 appels/j |
| Mise à jour vidéo | `videos.update` | 50 u | — |
| Miniature | `thumbnails.set` | 50 u | — |
| Playlist (création / ajout) | `playlists.insert`, `playlistItems.insert` | 50 u | — |
| Commentaire (réponse / édition) | `comments.insert`, `comments.update` | 50 u | — |
| Modération | `comments.setModerationStatus` | 50 u | — |
| Lecture commentaires | `commentThreads.list` | 1 u | — |
| Lecture vidéos / chaîne | `videos.list`, `channels.list` | 1 u | — |
| Sous-titres | `captions.insert` / `captions.download` | 400 u / 200 u | — |

- Éviter `youtube_search` sauf demande explicite : préférer `youtube_list_videos` et les identifiants connus.
- Un avertissement apparaît dans la réponse d'outil dès **80 %** de la limite quotidienne ; le refus intervient au-delà de 100 %.
- Les limites sont ajustables sans UI via les réglages `youtube.quota.dailyUnits`, `youtube.quota.searchDailyCalls`, `youtube.quota.insertDailyCalls`.

## Erreurs courantes
- **403 `quotaExceeded`** : quota journalier épuisé. Expliquer la réinitialisation à minuit PT, ne pas réessayer en boucle, proposer de reporter.
- **403 `dailyLimitExceeded` / bucket** : attends le lendemain PT ou adapte la limite configurée si l'utilisateur le souhaite.
- **400 `invalidGrant` / `invalid_grant`** : refresh token révoqué ou expiré ; `glm youtube logout` puis `glm youtube login --client <fichier.json>`.
- **403 `insufficientPermissions`** : scope manquant ; refaire la connexion avec le client Desktop standard.
- **400 `uploadLimitExceeded`** : quota d'upload atteint ; attendre le reset PT.
- **Erreur réseau / 5xx** : le client réessaie avec backoff et `Retry-After` ; signaler seulement après échec définitif.

## Garde-fous
- Toujours vérifier `glm youtube status` avant une campagne importante.
- Ne jamais exposer de secret ni coller le JSON client dans la conversation.
- Ne jamais publier publiquement ou planifier sans confirmation explicite.
- Ne jamais contourner l'approbation des outils ni la liste noire du serveur local.
- Sauvegarder ou dupliquer les vidéos sensibles uniquement avec l'accord de l'utilisateur.
