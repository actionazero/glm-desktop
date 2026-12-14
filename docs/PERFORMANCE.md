# Performance

Cible : ASUS TUF Gaming A15, 16 Go RAM, GTX 1660 Ti 6 Go, Omarchy/Hyprland.

## Méthode

```bash
scripts/measure-startup.sh /usr/bin/glm-desktop
glm doctor benchmark
```

- **Démarrage** : marqueur `GLM_STARTUP_MS` émis par le backend au premier
  `app_info` (process → interface prête), capturé au lancement.
- **RAM idle** : somme des RSS du processus et de ses descendants (WebKit)
  après 6 s.
- **Premier token / débit** : `glm doctor benchmark` envoie un vrai prompt au
  studio local (SSE, usage du dernier chunk). Le chargement du modèle est géré
  par le studio avant l'appel : `modelLoadMs` vaut 0 et n'est pas compté.
- **VRAM** : `nvidia-smi` avant/après.

## Budgets et mesures

| Métrique | Budget | Mesuré |
|---|---|---|
| Démarrage (interface prête) | ≤ 2 s | **0,46 s** |
| RAM idle PSS (app + WebKit) | ≤ 400 Mo | **310 Mo** ✅ |
| RAM idle RSS (somme) | ≤ 400 Mo | 523 Mo (pages partagées comptées 3×) |
| Premier token (`unsloth/LFM2.5-VL-3B-GGUF`) | ≤ 800 ms | **138 ms** ✅ |
| Débit (`unsloth/LFM2.5-VL-3B-GGUF`, GPU) | — | **120,4 tok/s** |
| VRAM libre pendant le benchmark | ≤ 6 Go utilisés | 912 Mio libres sur 6 144 |
| Bundle JS initial | ≤ 3 Mo gz | **0,099 Mo gz** |

Mesure réelle du 14 décembre 2026 (`glm doctor benchmark --json`) : 26 tokens de
prompt, 81 tokens générés, 811 ms au total, studio déjà chargé.

## Optimisations en place

- Vues secondaires (Botothèque, MCP, Compétences, Flotte) chargées à la demande.
- `shiki`, `mermaid` et Chart.js chargés uniquement quand un bloc en a besoin.
- Tokens de streaming bufferisés par frame ; messages terminés mémoïsés.
- `nvidia-smi` n'est appelé qu'à l'ouverture du sélecteur de modèle.
- Fonts embarquées (pas de requête réseau), CSP stricte, aucun télémétrie.
- Build release : LTO thin, `codegen-units = 1`, `strip = true`.

## Notes

- Mesures sur l'application **installée** (release, `strip`, LTO thin), GTX
  1660 Ti 6 Go, 16 Go RAM, Omarchy/Hyprland.
- **RAM** : la somme des RSS compte les bibliothèques partagées (GTK/WebKit)
  plusieurs fois ; le PSS (proportionnel) est la mesure pertinente du coût réel.
  Répartition typique : WebKitWebProcess ~130 Mo PSS, processus GLM ~150 Mo,
  WebKitNetworkProcess ~25 Mo. Sans le renderer DMA-BUF
  (`WEBKIT_DISABLE_DMABUF_RENDERER=1`), le RSS descend à ~443 Mo et le PSS à
  ~274 Mo.
- Le studio local charge le modèle avant le premier appel ; une fois chargé,
  le premier token mesuré est de ~138 ms sur le GPU. Un redémarrage du studio
  ou un changement de modèle réintroduit le chargement, hors mesure.
- Les vues secondaires et les gros composants (Markdown/shiki, mermaid,
  Chart.js, artifacts) sont chargés à la demande : le bundle initial est passé
  de 234 ko à 99 ko gzip.

## Virtualisation des messages (M8)

Session de test réelle : **500 messages** persistés (alternance question/réponse).

| Métrique | Avant M8 | M8 |
|---|---|---|
| Lignes montées dans le DOM | 500 | **13 à 16** |
| Ouverture de la session | haut de liste | **dernier message** (calibration ≈ 2,5 s) |
| Défilement | monte les 500 messages | virtualisé, overscan 6 lignes |

Test automatisé (`apps/desktop/src/components/MessageList.test.tsx`) : 500
messages en store → moins de 40 lignes rendues. Le défilement manuel a été
vérifié sur l'application (session « Perf 500 messages ») sans blocage visible.

## GPU et studio local (2.4)

Le studio Unsloth utilise le GPU NVIDIA présent (GTX 1660 Ti, `compute=7.5`).
Mesure réelle `glm doctor benchmark` avec `unsloth/LFM2.5-VL-3B-GGUF`
(UD-Q4_K_XL, contexte 128k) :

| Modèle | Premier token | Débit | Durée totale | VRAM libre |
|---|---|---|---|---|
| `unsloth/LFM2.5-VL-3B-GGUF` | 138 ms | **120,4 tok/s** | 811 ms | 912 Mio |

Le benchmark ne compare plus deux moteurs : Unsloth Studio est le seul backend
local depuis la 2.4.0. Un studio arrêté, une clé refusée ou un modèle non chargé
font échouer `glm doctor` avec les actions correctives.

Tool-calling vérifié en local avec `unsloth/LFM2.5-VL-3B-GGUF` : tool-call
`read_file` relayé par l'API locale, exécution côté client.

## Paquet installé (M12, historique)

Paquet Arch/Omarchy construit avec `makepkg -f --nodeps` puis installé avec
`pacman -U` :

| Métrique | Valeur |
|---|---|
| Version | `glm-desktop 1.2.0-1` |
| Archive | 13 Mo (`.pkg.tar.zst`) |
| Taille installée | **24,4 MiB** (22 fichiers) |
| AppImage | 110 Mo |
| Binaire CLI | `glm 1.2.0` |

Vérifications natives : entrée `.desktop` (`Utility;Development;Office;`),
icônes 128/256/512, lancement de `/usr/bin/glm-desktop`, `glm doctor` OK,
`glm doctor benchmark` fonctionnel.

Mesures sur le paquet installé (3 lancements, cache chaud) :

| Métrique | Budget | Mesuré |
|---|---|---|
| Démarrage interface prête | ≤ 2 s | **462–479 ms** (moy. 470 ms) |
| RAM idle PSS | ≤ 400 Mo | **343–352 Mo** (moy. 349 Mo) |
| RAM idle RSS (somme) | ≤ 400 Mo | 543–553 Mo (pages partagées comptées 3×) |
| Processus | — | 3 (app + WebKit ×2) |

Le coût mémoire a légèrement augmenté depuis le M6 (310 → 349 Mo PSS) avec
la liste virtualisée, le tool-calling et les providers ; il reste sous le
budget de 400 Mo.
