# Mode headless et démon systemd

Le cœur Rust de GLM Desktop (`glm serve`, backend `glm-server` + `glm-cli`)
fonctionne sans interface graphique ni WebView : il lit la même base SQLite et
le même trousseau Secret Service que l'application, et expose l'API locale
compatible OpenAI sur `127.0.0.1`.

## Démarrage manuel

```bash
glm serve --port 8765
```

- Écoute uniquement `127.0.0.1` (aucune exposition réseau directe).
- Sans jeton, seules les connexions locales sont acceptées.
- Jeton Bearer optionnel : `--token <jeton>` ou `GLM_SERVER_TOKEN`.
- Endpoints : `GET /health`, `GET /v1/models`, `POST /v1/chat/completions`
  (JSON ou SSE), `POST /v1/completions`, `POST /v1/embeddings`.
- `tools`/`tool_choice` ne sont jamais exécutés par le serveur ; l'allowlist
  d'outils est lue au démarrage (`server.toolsAllowlist`).

## Démon systemd utilisateur

Le paquet Arch installe `glm-desktop-server.service` dans
`/usr/lib/systemd/user/`. Pour un jeton persistant, créez
`~/.config/glm-desktop/server.env` (permissions `0600`) :

```bash
mkdir -p ~/.config/glm-desktop
printf 'GLM_SERVER_TOKEN=%s\n' "$(openssl rand -hex 24)" > ~/.config/glm-desktop/server.env
chmod 600 ~/.config/glm-desktop/server.env
systemctl --user daemon-reload
systemctl --user enable --now glm-desktop-server.service
systemctl --user status glm-desktop-server.service
journalctl --user -u glm-desktop-server.service -f
```

Sans paquet (AppImage, build local), copiez
`packaging/glm-desktop-server.service` dans `~/.config/systemd/user/` et
adaptez `ExecStart` vers le chemin de votre binaire `glm`.

## Pilotage à distance via SSH

Le serveur restant sur loopback, tunnelisez le port depuis le poste client :

```bash
ssh -N -L 8765:127.0.0.1:8765 utilisateur@machine-distante
# puis, en local :
curl -H "Authorization: Bearer $GLM_SERVER_TOKEN" \
  http://127.0.0.1:8765/v1/models
```

Le serveur utilise les providers configurés dans la base GLM Desktop (Ollama
local, providers cloud avec clés du trousseau) et les options d'échantillonnage
validées par protocole. Pour Ollama, `keep_alive` et `draft_num_predict` sont
transmis ; les alias dérivés `glm-spec-*` préparés par l'application sont relus
depuis le réglage `ollama.speculativeAliases` (le modèle de base reste utilisé
si aucun alias n'est présent).
