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
- **Premier token / débit** : `glm doctor benchmark` (mesure réelle Ollama,
  chargement du modèle inclus dans le premier token).
- **VRAM** : `nvidia-smi` avant/après.

## Budgets et mesures

| Métrique | Budget | Mesuré |
|---|---|---|
| Démarrage (interface prête) | ≤ 2 s | **0,46 s** |
| RAM idle PSS (app + WebKit) | ≤ 400 Mo | **310 Mo** ✅ |
| RAM idle RSS (somme) | ≤ 400 Mo | 523 Mo (pages partagées comptées 3×) |
| Premier token à chaud (`qwen2.5:1.5b`) | ≤ 800 ms | **64 ms** ✅ |
| Premier token à froid (chargement inclus) | — | 1 903 ms |
| Débit (`qwen2.5:1.5b`, CPU) | — | **16,9 tok/s** |
| VRAM utilisée | ≤ 6 Go | 0 (Ollama CPU) |
| Bundle JS initial | ≤ 3 Mo gz | **0,099 Mo gz** |

## Optimisations en place

- Vues secondaires (Botothèque, MCP, Compétences, Flotte) chargées à la demande.
- `shiki`, `mermaid` et Chart.js chargés uniquement quand un bloc en a besoin.
- Tokens de streaming bufferisés par frame ; messages terminés mémoïsés.
- `nvidia-smi` n'est appelé qu'à l'ouverture du sélecteur de modèle.
- Fonts embarquées (pas de requête réseau), CSP stricte, aucun télémétrie.
- Build release : LTO thin, `codegen-units = 1`, `strip = true`.

## Notes

- Mesures sur l'application **installée** (release, `strip`, LTO thin), GTX 1660 Ti
  6 Go, 16 Go RAM, Omarchy/Hyprland, Ollama 0.40.19.
- **RAM** : la somme des RSS compte les bibliothèques partagées (GTK/WebKit)
  plusieurs fois ; le PSS (proportionnel) est la mesure pertinente du coût réel.
  Répartition typique : WebKitWebProcess ~130 Mo PSS, processus GLM ~150 Mo,
  WebKitNetworkProcess ~25 Mo. Sans le renderer DMA-BUF
  (`WEBKIT_DISABLE_DMABUF_RENDERER=1`), le RSS descend à ~443 Mo et le PSS à
  ~274 Mo.
- **Ollama tourne ici sur CPU** (`ollama ps` : 100 % CPU) : le paquet Arch
  `ollama` n'embarque pas CUDA. `glm doctor` le signale. Pour le GPU :
  `pkexec pacman -S ollama-cuda` (dépend de `cuda`), puis redémarrer Ollama.
  Sur GPU, le premier token et le débit devraient être nettement meilleurs.
- Le premier token à froid inclut le chargement du modèle (1,6 s) ; à chaud il
  est de ~64 ms sur ce CPU.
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

## GPU (M8)

Ollama tourne actuellement **100 % CPU** (GTX 1660 Ti non utilisée). Le passage
à `ollama-cuda` + `cuda` n'est pas appliqué : il nécessite l'accord explicite de
l'utilisateur (paquets lourds, redémarrage du service). Un benchmark avant/après
sera ajouté ici une fois l'accord donné.
