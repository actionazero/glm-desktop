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

- `glm doctor benchmark` et les mesures Ollama ci-dessous concernent le
  backend local Ollama ; les quatre protocoles (Ollama, OpenAI-compatible,
  Anthropic, Google) et leurs tests réels sont détaillés dans
  `docs/PROVIDERS.md`.
- Mesures sur l'application **installée** (release, `strip`, LTO thin), GTX 1660 Ti
  6 Go, 16 Go RAM, Omarchy/Hyprland, Ollama 0.40.19.
- **RAM** : la somme des RSS compte les bibliothèques partagées (GTK/WebKit)
  plusieurs fois ; le PSS (proportionnel) est la mesure pertinente du coût réel.
  Répartition typique : WebKitWebProcess ~130 Mo PSS, processus GLM ~150 Mo,
  WebKitNetworkProcess ~25 Mo. Sans le renderer DMA-BUF
  (`WEBKIT_DISABLE_DMABUF_RENDERER=1`), le RSS descend à ~443 Mo et le PSS à
  ~274 Mo.
- **Ollama tourne sur GPU** depuis M8 : `ollama-cuda` + `cuda` installés,
  service redémarré, `ollama ps` indique `100% GPU` pour les modèles ≤ 3 Go.
  Voir la section GPU ci-dessous pour les mesures avant/après.
- Le premier token à froid inclut le chargement du modèle (1,6 s) ; à chaud il
  est de ~64 ms sur ce CPU.
- Les vues secondaires et les gros composants (Markdown/shiki, mermaid,
  Chart.js, artifacts) sont chargés à la demande : le bundle initial est passé
  de 234 ko à 99 ko gzip.

## Optimisations frontend (v2.12.0)

- **Réglages découpés et chargés à la demande** : `SettingsView.tsx` ne
  contient plus que la coque (navigation, recherche, confirmations) ; les 15
  sections inline sont extraites dans `components/settings/` et rendues via
  `React.lazy` + `Suspense`, comme `SettingsServer`, `SettingsImport`,
  `SettingsData` et `ProviderEditor`. La vue Réglages elle-même est lazy dans
  `App.tsx` ; seul le contexte partagé (`useSettingsState`) reste monté.
- **Virtualisation des listes à risque (> 100 items)** :
  - `DocumentsView` : lignes `.document-row` virtualisées au-delà de 100
    documents (hauteur estimée, défilement du panneau `.documents-view`) ;
  - `GalleryView` : grille virtuelle par rangées (colonnes recalculées via
    `ResizeObserver`) au-delà de 100 images ;
  - `ConnectionsView` : flux d'événements jusqu'à 500 entrées chargées,
    virtualisé au-delà de 100 événements actifs.
  - Le helper `lib/virtualList.ts` calcule `scrollMargin` et le seuil commun ;
    les tests Vitest vérifient que moins de 150 éléments sont montés pour
    150 entrées.
- **CSS découpé par vue** : `chat.css` passe de 9 382 à 3 347 lignes pour le
  boot (sidebar, chat, markdown, composer, mémoire, toasts, sous-agents…) ;
  les feuilles `bots`, `mcp`, `skills`, `fleet`, `artifacts`, `settings`,
  `connections`, `mission`, `browser-preview`, `documents`, `gallery`,
  `conversation` et `automations` sont importées par les composants lazy
  correspondants (et `studio.css` par `StudioView`). Le build Vite émet des
  chunks CSS séparés : `index-*.css` 135,35 Ko (36,60 Ko gzip) et chunks de vue
  de 0,5 à 19 Ko, chargés uniquement à l'ouverture de la vue.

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

`ollama-cuda` + `cuda` installés avec l'accord de l'utilisateur, service Ollama
redémarré. La GTX 1660 Ti est détectée (`compute=7.5`, 5,6 Gio disponibles) et
les modèles tournent sur GPU (`ollama ps` → `100% GPU` pour 1,5b et 3b).

Mesures réelles `glm doctor benchmark` (même machine, même prompt) :

| Modèle | Avant (CPU) | Après (GPU) | Gain | Chargement | VRAM |
|---|---|---|---|---|---|
| `qwen2.5:1.5b` (1,0 Go) | 16,8 tok/s | **139,3 tok/s** | ×8,3 | 3,4 s → 3,3 s | +1,2 Go, 100 % GPU |
| `qwen2.5vl:3b` (3,2 Go) | 8,7 tok/s | **85,5 tok/s** | ×9,8 | 7,9 s → 5,4 s | +5,2 Go, 100 % GPU |
| `qwen3:8b` Q4_K_M (5,2 Go) | non mesuré | **15,7 tok/s** | — | 6,8 s | 21 % CPU / 79 % GPU (6 Git) |

`qwen3:8b` ne tient pas entièrement dans 6 Go avec le contexte de 4096 du
benchmark : Ollama répartit 79 % sur GPU et 21 % sur CPU. Avec le contexte 8192
de l'application, la répartition observée est 73 % GPU / 27 % CPU. Le gain reste
réel par rapport au CPU seul, mais le modèle n'est pas 100 % GPU.

Tool-calling vérifié en local avec `qwen3:8b` : `list_directory` exécuté en
pleine génération (2 itérations, réponse « 10 »), et avec `qwen2.5:1.5b`.


## Paquet final installé (v2.11.3)

Paquet Arch local construit avec `makepkg -f --nodeps` puis installé avec
`pkexec pacman -U` :

| Métrique | Valeur |
|---|---|
| Version | `glm-desktop 2.11.3-1` / `glm 2.11.3` |
| Archive | 19 064 794 octets (`.pkg.tar.zst`) |
| AppImage | 118 135 288 octets (`GLM-Desktop_2.11.3_amd64.AppImage`) |
| Démarrage interface prête (base neuve isolée) | **631 ms** (`GLM_STARTUP_MS=631`) |
| Démarrage AppImage (base neuve) | **1 776 ms** (`GLM_STARTUP_MS=1776`) |
| RAM au repos (RSS app / WebKitWebProcess) | **235 Mo** / **284 Mo** |
| CPU au repos (app / WebKitWebProcess) | **0,0 %** / **0,7 %** |
| Palette Ctrl+K | test Rust `took_ms < 100` et E2E `data-took-ms < 100` |
| Migration SQLite | aucune en 2.11.3 (schéma v24 conservé) |

Vérifications natives : lancement de `/usr/bin/glm-desktop` sur une base neuve
isolée, bundle frontend `dist` avec `dots-talk` présent et `dots-inhale` absent,
`pacman -Qkk glm-desktop` sans fichier modifié, aucun coredump ; AppImage
lancée avec `GLM_STARTUP_MS=1776`. Les mesures historiques de migration v23 → v24
et le round-trip export/restauration restent documentés dans `docs/CHANGELOG.md`.

Les mesures historiques M8/M12 (GPU Ollama, virtualisation, paquet 1.2.0) sont
conservées ci-dessus pour référence ; elles ne décrivent pas la version
courante.
