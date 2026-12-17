# Adaptateurs d'agents de la Flotte

Synthèse : **24 adaptateurs déclarés**, **12 routables** vers un fournisseur
arbitraire (binding endpoint), **7 validés** en conditions réelles de mission.
Registre extensible : 24 adaptateurs intégrés + agents personnalisés créés
dans l'application. Chaque carte affiche **Installé** (version détectée),
**Disponible** (commande d'installation copiable) ou **Personnalisé**.

## Statut de validation

- **Flags vérifiés** : la commande et les flags headless proviennent de la
  documentation officielle listée.
- **Validé en conditions réelles** : une mission a réellement été exécutée sur
  cette machine avec l'adaptateur, avec sortie et diff vérifiés.
- Un adaptateur dont les flags n'ont pas pu être confirmés est marqué
  **non validé en conditions réelles**. Aucun flag n'est présenté comme certain
  sans source.

| Agent | Binaire | Commande headless | Source des flags | Validé en conditions réelles |
| --- | --- | --- | --- | --- |
| Claude Code | `claude` | `claude -p "{{mission}}" --output-format stream-json --verbose` | Documentation Anthropic / code existant | **Oui** (2.1.341 : mission mock routée, `/proc/<pid>/environ` vérifié) |
| OpenCode | `opencode` | `opencode run --format json --auto --archived "{{mission}}"` (+ `--standalone` injecté) | Documentation OpenCode / code existant | **Oui** (v2.5.1 : config V2 + `--standalone`, mission git/worktree/diff vérifiés) |
| Codex CLI | `codex` | `codex exec --json --ignore-user-config --skip-git-repo-check --sandbox workspace-write "{{mission}}"` | `codex exec --help` 0.177.3 (remplace `--full-auto`, supprimé) | **Oui** (0.177.3 : provider `-c`, clé env, mission mock et worktree vérifiés) |
| Gemini CLI | `gemini` | `gemini --skip-trust -p "{{mission}}" --output-format json --yolo` | `gemini --help` 0.73.0 (`--skip-trust` obligatoire hors dossier de confiance) | **Oui** (0.73.0 : endpoint Gemini, clé env, `-m`, réponse OK) |
| Aider | `aider` | `aider --message "{{mission}}" --yes --no-auto-commits` | [Scripting Aider](https://aider.chat/docs/scripting.html) | **Oui** (0.86.2 : `OPENAI_API_BASE`/`KEY`, `--model openai/…`, fichier + diff vérifiés) |
| Goose | `goose` | `goose run -t "{{mission}}" --no-session --output-format json` | [Goose providers](https://goose-docs.ai/docs/getting-started/providers/) / [env](https://goose-docs.ai/docs/guides/environment-variables/) | Non (binaire absent ; routage documenté) |
| Crush | `crush` | `crush run "{{mission}}"` | [Crush CLI](https://crush.charm.land/reference/cli) / [custom providers](https://crush.charm.land/providers/custom) | Non (non routable par env : config provider persistante) |
| Amp | `amp` | `amp -x "{{mission}}"` | [Amp execute mode](https://ampcode.com/docs/cli/execute-mode) | Non (non routable : compte/config UI, `AMP_URL` ≠ endpoint modèle) |
| Qwen Code | `qwen` | `qwen -p "{{mission}}" --output-format json --yolo` | [Qwen auth](https://qwenlm.github.io/qwen-code-docs/en/users/configuration/auth/) / [headless](https://qwenlm.github.io/qwen-code-docs/en/users/features/headless/) | Non (binaire absent ; routage documenté) |
| GitHub Copilot CLI | `copilot` | `copilot -p "{{mission}}" --allow-all-tools` | [Copilot CLI — own model provider](https://docs.github.com/en/copilot/concepts/copilot-surfaces/copilot-cli#using-your-own-model-provider) | Non (binaire absent ; routage documenté) |
| Amazon Q Developer CLI | `q` | `q chat --no-interactive "{{mission}}"` | Migré vers [Kiro CLI](https://kiro.dev/docs/upgrade-guides/migrating-from-q/) | Non (non routable : compte/API key Kiro) |
| Droid | `droid` | `droid exec --auto medium -o stream-json "{{mission}}"` | [Droid BYOK](https://docs.factory.com/model-independence/byok) | Non (non routable par env : `settings.json`/`--settings`) |
| iFlow CLI | `iflow` | `iflow -p "{{mission}}" --yolo` | [iFlow settings](https://github.com/iflow-ai/iflow-cli/blob/main/docs_en/configuration/settings.md) | Non (binaire absent ; routage documenté) |
| Plandex | `plandex` | `plandex tell "{{mission}}" --auto` | [Plandex custom models](https://github.com/plandex-ai/plandex/blob/main/docs/docs/models/custom-models.md) | Non (non routable par env : config JSON `plandex models custom`) |
| Hermes Agent | `hermes` | `hermes chat --yolo -q "{{mission}}"` | [Hermes CLI commands](https://hermes-agent.nousresearch.com/docs/reference/cli-commands) | **Oui** (1.0.4 : home isolé, `config.yaml` 600 `key_cmd`, mission mock vérifiée) |
| Pi Coding Agent | `pi` | `pi -p "{{mission}}"` | [Pi models](https://docs.pi.dev/latest/models) | Non (non routable par env : `models.json`) |
| OpenClaw | `openclaw` | `openclaw agent --agent main --message "{{mission}}"` | [OpenClaw custom providers](https://docs.openclaw.ai/concepts/model-providers/custom-providers) | Non (non routable par env sans onboarding/config) |
| Antigravity CLI | `agy` | `agy -p "{{mission}}"` | [Antigravity install](https://antigravity.google/docs/install#point-the-cli-to-a-custom-endpoint) | Non (exige `modelProvider: gemini` dans settings.json) |
| Kimi Code | `kimi` | `kimi -p "{{mission}}" --yolo` | [Kimi env vars](https://moonshotai.github.io/kimi-code/en/configuration/env-vars) | Non (binaire absent ; routage documenté) |
| Cursor CLI | `cursor-agent` | `cursor-agent -p "{{mission}}" --force` | [Self-hosted worker reference](https://docs.grok.com/build/agents-window/cloud-agent/self-hosted/worker-reference) | Non (compte/`CURSOR_API_KEY` uniquement) |
| Kiro CLI | `kiro-cli` | `kiro-cli chat --no-interactive "{{mission}}"` | [Kiro headless](https://kiro.dev/docs/cli/headless/) | Non (compte/API key Kiro uniquement) |
| Mistral Vibe | `vibe` | `vibe -p "{{mission}}"` | [Vibe offline models](https://docs.mistral.ai/vibe/code/cli/offline-models) | Non (non routable par env : `config.toml` `[[providers]]`) |
| Cline CLI | `cline` | `cline "{{mission}}"` | [Cline CLI reference](https://docs.cline.bot/cli/cli-reference) | Non (auth/config persistante ; pas d'injection env seule) |
| DSH (DeepSeek Harness) | `dsh` | `dsh --profile headless --json "{{mission}}"` | Docs locales du paquet `@deepseek-ai/dsh` 0.3.0-rc.2 + [providers](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/user/guide/providers.md) | **Oui** (0.3.0-rc.2 : patch cordis 600, NDJSON, mission mock vérifiée) |

## Routage fournisseur et modèle (v2.4.0)

Chaque agent routable expose **deux sélecteurs** dans la galerie : fournisseur
et modèle (détecté via `list_provider_models`, saisie libre en repli). Le choix
est persisté par identifiant d'agent (`fleet.agentEndpoint.<id>`), jamais la
clé : celle-ci reste dans le Secret Service.

| Agent | Mode d'injection | Variables / fichiers | Preuve E2E (serveur mock observable) |
| --- | --- | --- | --- |
| `claude-code` | `CLAUDE_CONFIG_DIR` isolé | `settings.json` 0600 (base URL + modèle, **sans clé**) ; `ANTHROPIC_AUTH_TOKEN` en env ; `ANTHROPIC_API_KEY` et `CLAUDE_CODE_OAUTH_TOKEN` vidés | `POST /v1/messages` modèle `mock-claude`, clé fournisseur B (`#4346287256`), env `/proc` masqué |
| `opencode` | Config JSON V2 + `--standalone` | `OPENCODE_CONFIG_CONTENT` avec `providers.glm-fleet` (`package`, `settings.baseURL`, `settings.apiKey: "{env:GLM_FLEET_API_KEY}"`, `models`), clé dans `GLM_FLEET_API_KEY` | `POST /v1/chat/completions` modèle `mock-opencode`, clé fournisseur A, `--standalone` dans cmdline |
| `codex` | Surcharges `-c` + env | `-c model_provider="glm-fleet"`, `base_url`, `env_key="GLM_FLEET_API_KEY"`, `wire_api="responses"` ; clé en env uniquement | `POST /v1/responses` modèle `mock-codex`, clé fournisseur A, aucun secret dans argv |
| `gemini` | Env + `--skip-trust` | `GOOGLE_GEMINI_BASE_URL`, `GEMINI_API_KEY`, `GOOGLE_API_KEY` vidé, `-m` | `POST /v1beta/models/mock-gemini:streamGenerateContent` (clé `x-goog-api-key` fournisseur C) |
| `aider` | Env OpenAI | `OPENAI_API_BASE`, `OPENAI_API_KEY`, `--model openai/<modèle>` | `POST /v1/chat/completions` modèle `mock-aider`, clé fournisseur A |
| `hermes` | Home isolé persistant (cache app) | `HERMES_HOME` 0700, `config.yaml` 0600 avec `providers.glm-fleet` (`base_url`, `key_cmd: secret-tool lookup …`, `models`) et `model.default` ; clé aussi en env pour la preuve ; `gateway.unmanaged_idle_exit_seconds: 2` | `POST /v1/chat/completions` modèle `mock-hermes`, clé fournisseur D ; fichier `mode=600 has_secret=false` |
| `dsh` | `DSH_HOME` temporaire + patch cordis 0600 | `patch.yml` : provider `glm-fleet`, `apiKeyEnv: GLM_FLEET_API_KEY`, `api` selon protocole, `baseURL`, `models`, `agent-default-model` ; clé en env | `POST /v1/chat/completions` modèle `mock-dsh`, clé fournisseur D ; fichier `mode=600 has_secret=false`, dossier nettoyé |
| `goose`, `qwen`, `copilot`, `iflow`, `kimi` | Env (documentation officielle) | `GOOSE_*`, `OPENAI_*`, `COPILOT_PROVIDER_*`/`COPILOT_MODEL`, `IFLOW_*`, `KIMI_MODEL_*` | Binaires absents localement : plans vérifiés par tests Rust unitaires, pas de mission réelle |
| agent personnalisé | Env standard selon protocole du fournisseur | OpenAI : `OPENAI_BASE_URL`, `OPENAI_API_KEY`, `OPENAI_MODEL` ; Anthropic : `ANTHROPIC_BASE_URL`, `ANTHROPIC_API_KEY`, `ANTHROPIC_MODEL` ; Gemini : `GOOGLE_GEMINI_BASE_URL`, `GEMINI_API_KEY`, `GEMINI_MODEL` | Script custom via l'app : `POST /v1/chat/completions` modèle `mock-custom`, clé fournisseur D ; `resultat.txt` créé + diff worktree |

### Isolation des jetons et fichiers générés

- Chaque run ne reçoit que la clé du fournisseur sélectionné pour son agent
  (4 fournisseurs distincts A/B/C/D testés dans la même campagne : chaque
  requête mock porte le hachage de la clé attendue, jamais une autre).
- Les fichiers générés (`settings.json` Claude, `config.yaml` Hermes,
  `patch.yml` DSH) sont créés en **0600** dans un dossier **0700**, ne
  contiennent **aucun secret en clair** et référencent la clé par variable
  d'environnement ou `secret-tool` (trousseau). Les dossiers temporaires des
  runs sont supprimés après exécution ; le cache Hermes reste sous
  `$XDG_CACHE_HOME/glm-desktop/fleet/hermes`.
- **Preuve `/proc/<pid>/environ`** : pour chaque agent installé, un collecteur
  a relevé les préfixes masqués (`sk-alp…11`, etc.) des variables de clé/URL
  pendant la mission ; aucun secret complet n'apparaît dans les cmdlines ni
  dans les journaux de preuve.
- **Contrôle positif / négatif** : sans fournisseur sélectionné,
  `endpoint_plan` et le badge effectif restent vides (aucune injection) ; un
  agent non routable ignore un ancien réglage.

### Agents non routables (badge explicite)

Les 12 agents sans binding affichent le badge **« Routage non supporté par cet
agent »** avec l'infobulle « Cet agent ne permet pas de choisir un fournisseur
arbitraire : il utilise son propre compte ou sa configuration locale. » :
`amp`, `amazon-q`, `crush`, `droid`, `plandex`, `pi`, `openclaw`,
`antigravity`, `cursor`, `kiro`, `vibe`, `cline`. Les raisons et sources
officielles figurent dans le tableau des adaptateurs ci-dessus.

### Badge de run et persistance

- La migration SQLite **v19** ajoute `provider_id`, `provider_name` et `model`
  à `agent_runs` (colonnes nullables, runs existants préservés).
- Chaque carte du kanban affiche le badge fournisseur · modèle effectif
  (`Ma passerelle · glm-4.6`) ou « Configuration par défaut de l'agent ».
- Le choix fournisseur/modèle est relu depuis les réglages par identifiant
  d'agent au redémarrage (test Rust de réouverture de base + test E2E
  « restart » avec nouvelle instance `Db`/`AppState`).

## Pont web MCP OpenCode

Lorsqu'une mission Flotte utilise l'adaptateur `opencode`, GLM Desktop injecte
la variable `OPENCODE_CONFIG_CONTENT` (sans écrire dans le dépôt) avec un
serveur MCP local :

```json
{
  "mcp": {
    "servers": {
      "glm-desktop": {
        "type": "local",
        "command": ["<chemin glm-desktop>", "--mcp"],
        "protocol": "legacy",
        "codemode": false
      }
    }
  }
}
```

Le serveur `glm-desktop --mcp` expose `web_search` et `web_fetch` en
réutilisant `glm-tools::web` (DeepSeek Search/Fetch, repli SearXNG/Tavily/Brave,
anti-SSRF). La configuration existante (le cas échéant) est fusionnée. Le pont
est activé par défaut et se désactive avec `integrations.opencodeWebBridge=false`
(Réglages → Intégrations). Les permissions d'appel restent celles d'OpenCode.

## Agents personnalisés

Un agent personnalisé est un template de commande avec :

- `{{mission}}` : la mission saisie (transmise comme **un seul argument**, sans
  passer par un shell ; les guillemets, `$` et `;` restent des données) ;
- `{{cwd}}` : le dossier de travail (worktree ou dossier direct) ;
- `{{timeout}}` : le délai indicatif en secondes.

Format de sortie : `plain`, `ndjson` ou `json`. Les variables
d'environnement sont un objet JSON. Le dialogue d'ajout/édition propose en plus
un **endpoint API optionnel** (fournisseur + modèle) injecté en variables
standard OpenAI/Anthropic/Gemini dans le processus de l'agent ; les mêmes
sélecteurs restent disponibles dans « Gérer les agents ». Le bouton **Tester**
exécute une micro-mission dans un dossier temporaire (avec l'endpoint choisi,
s'il est fourni) et affiche la sortie, le code de sortie et la présence de
`test.txt`.
