# Intégration Omarchy / Hyprland

> Pour BigLinux / KDE Plasma (KWin), voir [BIGLINUX.md](BIGLINUX.md) :
> règles de fenêtre KWin, raccourci KDE, captures via Spectacle et limites
> de wtype/wlrctl sur KWin.

## Wayland natif

Tauri 2 utilise WebKitGTK, qui fonctionne nativement sous Wayland. Au démarrage,
le backend force `GDK_BACKEND=wayland` **uniquement si** `WAYLAND_DISPLAY` est
présent et que l'utilisateur n'a pas déjà fixé `GDK_BACKEND`. Pas d'Electron, pas
de XWayland imposé.

## Règles de fenêtre Hyprland

À ajouter **à la main** dans votre configuration (`~/.config/hypr/`), sans
écraser les fichiers gérés par Omarchy :

```conf
# ~/.config/hypr/conf.d/glm-desktop.conf (ou tout fichier chargé par votre config)
windowrulev2 = float,class:^(glm-desktop)$
windowrulev2 = size 1280 840,class:^(glm-desktop)$
windowrulev2 = center,class:^(glm-desktop)$
windowrulev2 = opacity 0.96 0.96,class:^(glm-desktop)$
```

> Utilisez le mécanisme d'inclusion déjà en place dans votre configuration
> Omarchy. GLM Desktop ne modifie jamais `~/.config/hypr/` tout seul.

## Raccourci global

```conf
bind = SUPER, G, exec, glm-desktop
```

Documenté, **pas écrit automatiquement** : c'est à vous de l'ajouter.

## Notifications

`notify-send` respecte le daemon d'Omarchy (dunst ou mako) ; les notifications
proactives des Dots sont **opt-in**.

```bash
notify-send -a "GLM Desktop" "Agent terminé" "Le diff est prêt à être revu."
```

## Presse-papiers, captures, audio

- Presse-papiers : `wl-clipboard` (`wl-paste`, `wl-copy`).
- Captures : `grim` + `slurp`, avec `xdg-desktop-portal-hyprland` installé pour
  le portail.
- Computer Use : `grim` (capture), `wtype` (saisie clavier, dépôt `extra`) et
  `wlrctl` (pointeur, AUR) ; Wayland natif uniquement, X11/XWayland n'est pas
  pris en charge.
- Audio : PipeWire.

## Service Ollama (utilisateur)

Configuration fournie au jalon M6, **activation seulement après accord** :

```ini
# ~/.config/systemd/user/glm-ollama.service.d/override.conf
[Service]
Environment="OLLAMA_MAX_LOADED_MODELS=1"
Environment="OLLAMA_KEEP_ALIVE=10m"
Environment="OLLAMA_NUM_CTX=8192"
```

```bash
systemctl --user daemon-reload
systemctl --user restart ollama.service
```

## Installation du paquet

```bash
makepkg -si          # construit et installe glm-desktop (pacman)
glm-desktop          # lancement
```

Dépendances runtime : `webkit2gtk-4.1`, `gtk3`, `libsoup3`, `bubblewrap`,
`wl-clipboard`, `grim`, `slurp`.

Options Computer Use (Wayland natif uniquement) : `wtype` (clavier) et
`wlrctl` (pointeur, paquet AUR).

## Diagnostic

```bash
glm doctor                          # GPU/CUDA, RAM, zram, Ollama, modèles, agents, outils
glm doctor benchmark                # premier token, tok/s, chargement, RAM/VRAM
glm doctor benchmark --model nom    # modèle précis
glm doctor benchmark --json         # sortie machine
```

Le diagnostic sort en code 0 si Ollama répond et qu'au moins un modèle est
installé ; sinon 1, avec les commandes de correction.

## MCP et recherche web (M3)

- **MCP** : la vue « MCP » liste deux serveurs seedés — *GLM (intégré)*
  (`glm-desktop --mcp`) et *Filesystem* (`npx @modelcontextprotocol/server-filesystem ~`).
  Chaque appel d'outil demande une confirmation explicite. Ajoutez vos serveurs
  (stdio) depuis l'interface.
- **SearXNG** (recommandé, local) : exposez l'API JSON sur
  `http://127.0.0.1:8888` et laissez `GLM_SEARXNG_URL` vide, ou pointez vers une
  autre instance.
- **Tavily / Brave** (opt-in) : `GLM_TAVILY_API_KEY` ou `GLM_BRAVE_API_KEY`.
- **Pièces jointes** : texte, code, PDF, DOCX, XLSX, PPTX — extraction locale,
  aucun envoi réseau.

## Voix et vision (M5)

- **Vision locale** : `ollama pull qwen2.5vl:3b` (3,2 Go). Collez une capture
  (Ctrl+V) ou utilisez le bouton image ; OCR `tesseract` en secours.
- **Dictée** : `pacman -S pipewire-tools whisper-cpp` puis
  `export GLM_WHISPER_MODEL=/chemin/ggml-base.bin`. Variante :
  `GLM_STT_COMMAND='mon-outil {input}'`.
- **Lecture** : `uv tool install piper-tts` (piper ≥ 1.3 requis pour les voix
  Piper 1.5 ; le paquet Arch `piper` est un utilitaire de souris) puis
  `export GLM_PIPER_VOICE=/chemin/voix.onnx`.
