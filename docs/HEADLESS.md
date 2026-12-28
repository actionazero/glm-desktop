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
- Jeton(s) Bearer optionnel(s) :
  - `--token <jeton>` est répétable (`--token ancien --token nouveau`) ;
  - `GLM_SERVER_TOKENS` accepte plusieurs jetons séparés par des virgules ;
  - `GLM_SERVER_TOKEN` reste accepté pour un jeton unique.
  - Plusieurs jetons permettent une rotation sans couper les clients existants.
- TLS optionnel : `--tls-cert <cert.pem> --tls-key <key.pem>` expose HTTPS sur
  le même port loopback. Les deux options sont obligatoires ensemble ; un
  certificat ou une clé invalide refuse le démarrage.
- Portées minimales : `--scoped-token <portées>:<jeton>` (répétable,
  remplace `--token`) ou `GLM_SERVER_SCOPED_TOKENS` (`portées:jeton` séparés
  par des virgules). Portées disponibles : `read` (modèles, recherche,
  listes, usage), `write` (génération/embeddings) et `missions` (création de
  mission, exécution d'automatisation). Un jeton agrégeable peut cumuler
  plusieurs portées (`read,missions:secret`).
- Endpoints : `GET /health`, `GET /v1/models`, `POST /v1/chat/completions`
  (JSON ou SSE), `POST /v1/completions`, `POST /v1/embeddings`,
  `GET /v1/code/search?q=…` (relations `symbols`, `semantic`, `file`,
  `references`, `snippet`, `ask`, `impact`, `context` ; `max_lines` pour
  `snippet`), `GET /v1/rag/search?q=…`, `GET|POST /v1/missions`,
  `GET /v1/mission-requests` (filtre `status`, `limit`),
  `GET /v1/mission-requests/{id}`, `POST /v1/mission-requests/{id}/cancel`,
  `POST /v1/mission-requests/{id}/retry`, `GET /v1/missions/{id}`,
  `POST /v1/missions/{id}/cancel`,
  `POST /v1/missions/{id}/resume`, `GET /v1/automations`,
  `GET /v1/automations/{id}`, `POST /v1/automations/{id}/run`,
  `GET /v1/usage` (consommation par jeton, sans exposer les jetons ; compteurs
  persistés dans SQLite sous `server.usage` et conservés entre les
  redémarrages), `GET /v1/audit?limit=` (derniers événements du journal
  d'audit scellé, appels API compris) et `GET /v1/audit/verify` (vérification
  d'intégrité de la chaîne d'audit). `GET /health` inclut `schemaVersion` et
  les nombres de missions et d'automatisations.
- `GET /v1/usage` détaille par jeton les requêtes, erreurs, endpoints appelés
  et dernière utilisation (jamais les jetons complets).
- `tools`/`tool_choice` ne sont jamais exécutés par le serveur ; l'allowlist
  d'outils est lue au démarrage (`server.toolsAllowlist`).
- Spécification complète : [`docs/openapi.yaml`](openapi.yaml).

### Exemples `curl`

```bash
# Sans jeton (loopback uniquement) ou avec un jeton plein / à portées
curl -s http://127.0.0.1:8765/health
curl -s -H "Authorization: Bearer $TOKEN" http://127.0.0.1:8765/v1/models

# Chat (portée write)
curl -s -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"model":"ollama-local/gemma4:e2b","messages":[{"role":"user","content":"Bonjour"}]}' \
  http://127.0.0.1:8765/v1/chat/completions

# Recherche code / RAG et listes (portée read)
curl -s -H "Authorization: Bearer $READ_TOKEN" \
  "http://127.0.0.1:8765/v1/code/search?q=index_repository&relation=references"
curl -s -H "Authorization: Bearer $READ_TOKEN" \
  "http://127.0.0.1:8765/v1/rag/search?q=migrations"
curl -s -H "Authorization: Bearer $READ_TOKEN" http://127.0.0.1:8765/v1/missions
curl -s -H "Authorization: Bearer $READ_TOKEN" http://127.0.0.1:8765/v1/automations
curl -s -H "Authorization: Bearer $READ_TOKEN" \
  "http://127.0.0.1:8765/v1/code/search?q=alpha&relation=snippet&max_lines=40"
curl -s -H "Authorization: Bearer $READ_TOKEN" http://127.0.0.1:8765/v1/missions/<id>
curl -s -H "Authorization: Bearer $READ_TOKEN" http://127.0.0.1:8765/v1/automations/<id>
curl -s -H "Authorization: Bearer $READ_TOKEN" http://127.0.0.1:8765/v1/usage
curl -s -H "Authorization: Bearer $READ_TOKEN" "http://127.0.0.1:8765/v1/audit?limit=20"
curl -s -H "Authorization: Bearer $READ_TOKEN" http://127.0.0.1:8765/v1/audit/verify
# Mettre une mission en file depuis glm serve (202 + requestId)
curl -s -X POST -H "Authorization: Bearer $MISSION_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"goal":"Corriger le bug","repo":"/chemin/depot","acceptance":"tests verts","verifyCommand":"cargo test"}' \
  http://127.0.0.1:8765/v1/missions
curl -s -H "Authorization: Bearer $READ_TOKEN" \
  "http://127.0.0.1:8765/v1/mission-requests?status=queued&limit=20"
curl -s -H "Authorization: Bearer $READ_TOKEN" \
  http://127.0.0.1:8765/v1/mission-requests/<requestId>
curl -s -X POST -H "Authorization: Bearer $MISSION_TOKEN" \
  http://127.0.0.1:8765/v1/mission-requests/<requestId>/cancel
curl -s -X POST -H "Authorization: Bearer $MISSION_TOKEN" \
  http://127.0.0.1:8765/v1/mission-requests/<requestId>/retry
curl -s -X POST -H "Authorization: Bearer $MISSION_TOKEN" \
  http://127.0.0.1:8765/v1/missions/<id>/cancel
curl -s -X POST -H "Authorization: Bearer $MISSION_TOKEN" \
  http://127.0.0.1:8765/v1/missions/<id>/resume

# Déclencher une automatisation (portée missions)
curl -s -X POST -H "Authorization: Bearer $MISSION_TOKEN" \
  http://127.0.0.1:8765/v1/automations/<id>/run
```

### Portées et backend `glm serve`

- `read` : `GET /health`, `/v1/models`, `/v1/code/search`, `/v1/rag/search`,
  `/v1/missions`, `/v1/mission-requests`, `/v1/mission-requests/{id}`,
  `/v1/missions/{id}`, `/v1/automations`,
  `/v1/automations/{id}`, `/v1/usage`, `/v1/audit`, `/v1/audit/verify`.
- `write` : `POST /v1/chat/completions`, `/v1/completions`, `/v1/embeddings`.
- `missions` : `POST /v1/missions`, `POST /v1/mission-requests/{id}/cancel`,
  `POST /v1/mission-requests/{id}/retry`, `POST /v1/missions/{id}/cancel`,
  `POST /v1/missions/{id}/resume`,
  `POST /v1/automations/{id}/run`.
- `glm serve` exécute réellement les automatisations d'action `prompt` via
  `POST /v1/automations/{id}/run`, expose le détail des missions persistées,
  met à jour l'état SQLite en `canceled` sur `POST /v1/missions/{id}/cancel`
  et vérifie la chaîne d'audit (`GET /v1/audit/verify`). Depuis 2.36,
  `POST /v1/missions` n'est plus un 501 : la demande est validée et mise en
  file dans la table SQLite `mission_requests` (schéma courant v50 (file `mission_requests` v44, modèles `mission_templates` v45+47, sessions épinglées/archivées et dossiers surveillés v48, missions planifiées et collections `document_tags` v49, URL source `documents.source_url` v50)), avec une réponse
  `202 Accepted` `{ "queued": true, "requestId": "…", "status": "queued" }`.
  L'application desktop ouverte consomme la file au démarrage puis à chaque
  tick du planificateur (jusqu'à 5 demandes), lance chaque mission et la marque
  `accepted` (`missionId`) ou `failed` (`error`). L'avancement se suit via
  `GET /v1/mission-requests/{requestId}` (portée `read`) ou la liste filtrée
  `GET /v1/mission-requests?status=queued&limit=20`. Une demande encore
  `queued` peut être annulée via `POST /v1/mission-requests/{id}/cancel`
  (passage en `canceled`, 400 si déjà traitée) et une demande `failed` ou
  `canceled` peut être remise en file via
  `POST /v1/mission-requests/{id}/retry` (efface erreur/mission liée, 400 pour
  un autre statut) ; les demandes traitées sont purgées automatiquement
  (200 dernières ou 30 jours). La reprise
  (`POST /v1/missions/{id}/resume`) et l'action `mission` répondent toujours
  `501 not_implemented` dans `glm serve` : elles nécessitent l'application
  desktop (planificateur, worktrees, sous-agents). Dans l'application desktop,
  ces routes sont pleinement actives.
- Persistance d'usage : `server.usage` stocke les compteurs par libellé de
  jeton dans la table des réglages SQLite (redémarrage sans perte).
- Audit des appels : chaque requête API hors `/health` et `/v1/audit` est
  enregistrée dans le journal d'audit scellé (`category = "api"`, action
  `MÉTHODE /route`, détail `HTTP statut · durée · libellé du jeton`, jamais le
  secret). Le filtre Sécurité de Réglages → Audit inclut ces entrées.

### HTTPS local avec un certificat auto-signé

```bash
mkdir -p ~/.config/glm-desktop
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
  -days 365 -subj "/CN=127.0.0.1" \
  -addext "subjectAltName=IP:127.0.0.1" \
  -keyout ~/.config/glm-desktop/tls-key.pem \
  -out ~/.config/glm-desktop/tls-cert.pem
chmod 600 ~/.config/glm-desktop/tls-key.pem

glm serve --port 8765 \
  --tls-cert ~/.config/glm-desktop/tls-cert.pem \
  --tls-key ~/.config/glm-desktop/tls-key.pem
```

Le serveur affiche alors une URL `https://127.0.0.1:8765`. Un client qui ne
fait pas confiance au certificat auto-signé peut utiliser
`curl --cacert ~/.config/glm-desktop/tls-cert.pem` (ou `-k` en test local).

## Démon systemd utilisateur

Le paquet Arch installe `glm-desktop-server.service` dans
`/usr/lib/systemd/user/`. Pour un jeton persistant, créez
`~/.config/glm-desktop/server.env` (permissions `0600`) :

```bash
mkdir -p ~/.config/glm-desktop
printf 'GLM_SERVER_TOKENS=%s,%s\n' "$(openssl rand -hex 24)" "$(openssl rand -hex 24)" \
  > ~/.config/glm-desktop/server.env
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
# Le premier jeton de GLM_SERVER_TOKENS (séparé par une virgule) :
curl -H "Authorization: Bearer ${GLM_SERVER_TOKENS%%,*}" \
  http://127.0.0.1:8765/v1/models
```

Le serveur utilise les providers configurés dans la base GLM Desktop (Ollama
local, providers cloud avec clés du trousseau) et les options d'échantillonnage
validées par protocole. Pour Ollama, `keep_alive` et `draft_num_predict` sont
transmis ; les alias dérivés `glm-spec-*` préparés par l'application sont relus
depuis le réglage `ollama.speculativeAliases` (le modèle de base reste utilisé
si aucun alias n'est présent).
