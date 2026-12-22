# Adaptateurs d'agents de la Flotte

> Document généré depuis le registre `glm_agents::builtins()` et
> `endpoint::builtin_binding` — source de vérité unique. Ne pas éditer à la main.

Synthèse : **23 adaptateurs intégrés**, **23 routables** vers un fournisseur arbitraire, **7 validés** par une mission réelle dans le registre.
La sonde réelle `glm doctor agents --deep` met à jour un statut persistant par agent (`fleet.agentProbe.<id>`).

## Adaptateurs intégrés

| Agent | id | Binaire | Format | Commande headless | Validation registre | Routage |
| --- | --- | --- | --- | --- | --- | --- |
| Claude Code | `claude-code` | `claude` | `ndjson` | `claude -p "{{mission}}" --output-format stream-json --verbose --permission-mode acceptEdits` | Oui (mission réelle) | `claude-home` — CLAUDE_CONFIG_DIR + settings.json 0600 + env |
| OpenCode | `opencode` | `opencode` | `ndjson` | `opencode run --format json --auto --archived "{{mission}}"` | Oui (mission réelle) | `opencode-config` — OPENCODE_CONFIG_CONTENT + --standalone |
| Codex CLI | `codex` | `codex` | `ndjson` | `codex exec --json --ignore-user-config --skip-git-repo-check --sandbox workspace-write "{{mission}}"` | Oui (mission réelle) | `codex-flags` — -c provider glm-fleet + env GLM_FLEET_API_KEY |
| Gemini CLI | `gemini` | `gemini` | `json` | `gemini --skip-trust -p "{{mission}}" --output-format json --yolo` | Oui (mission réelle) | `env` — env GOOGLE_GEMINI_BASE_URL / GEMINI_API_KEY / -m <modele> |
| Aider | `aider` | `aider` | `plain` | `aider --message "{{mission}}" --yes --no-auto-commits` | Oui (mission réelle) | `env` — env OPENAI_API_BASE / OPENAI_API_KEY / --model <modele> |
| Goose | `goose` | `goose` | `json` | `goose run -t "{{mission}}" --no-session --output-format json` | Non (`glm doctor agents --deep` pour sonder `goose`) | `env` — env OPENAI_HOST / OPENAI_API_KEY / GOOSE_MODEL / GOOSE_PROVIDER |
| Crush | `crush` | `crush` | `plain` | `crush run "{{mission}}"` | Non (`glm doctor agents --deep` pour sonder `crush`) | `crush-config` — CRUSH_CONFIG + crush.json 0600 + env |
| Amp | `amp` | `amp` | `plain` | `amp -x "{{mission}}"` | Non (`glm doctor agents --deep` pour sonder `amp`) | `env` — env AMP_URL / AMP_API_KEY / AMP_MODEL |
| Qwen Code | `qwen` | `qwen` | `json` | `qwen -p "{{mission}}" --output-format json --yolo` | Non (`glm doctor agents --deep` pour sonder `qwen`) | `env` — env OPENAI_BASE_URL / OPENAI_API_KEY / OPENAI_MODEL |
| GitHub Copilot CLI | `copilot` | `copilot` | `plain` | `copilot -p "{{mission}}" --allow-all-tools` | Non (`glm doctor agents --deep` pour sonder `copilot`) | `env` — env COPILOT_PROVIDER_BASE_URL / COPILOT_PROVIDER_API_KEY / COPILOT_MODEL / COPILOT_PROVIDER_TYPE |
| Droid | `droid` | `droid` | `ndjson` | `droid exec --auto medium -o stream-json "{{mission}}"` | Non (`glm doctor agents --deep` pour sonder `droid`) | `droid-settings` — --settings settings.json 0600 + env |
| iFlow CLI | `iflow` | `iflow` | `plain` | `iflow -p "{{mission}}" --yolo` | Non (`glm doctor agents --deep` pour sonder `iflow`) | `env` — env IFLOW_BASE_URL / IFLOW_API_KEY / IFLOW_MODEL_NAME |
| Plandex | `plandex` | `plandex` | `plain` | `plandex tell "{{mission}}" --auto` | Non (`glm doctor agents --deep` pour sonder `plandex`) | `plandex-home` — PLANDEX_HOME + models.json 0600 + env |
| Hermes Agent | `hermes` | `hermes` | `plain` | `hermes chat --yolo -q "{{mission}}"` | Oui (mission réelle) | `hermes-home` — HERMES_HOME + config.yaml 0600 + env |
| Pi Coding Agent | `pi` | `pi` | `plain` | `pi -p "{{mission}}"` | Non (`glm doctor agents --deep` pour sonder `pi`) | `pi-models` — PI_CODING_AGENT_DIR + models.json 0600 + env |
| OpenClaw | `openclaw` | `openclaw` | `plain` | `openclaw agent --agent main --message "{{mission}}"` | Non (`glm doctor agents --deep` pour sonder `openclaw`) | `openclaw-config` — OPENCLAW_CONFIG_PATH + openclaw.json 0600 + env |
| Antigravity CLI | `antigravity` | `agy` | `plain` | `agy -p "{{mission}}"` | Non (`glm doctor agents --deep` pour sonder `agy`) | `antigravity-env` — GEMINI_API_KEY + GOOGLE_GEMINI_BASE_URL + --settings |
| Kimi Code | `kimi` | `kimi` | `plain` | `kimi -p "{{mission}}" --yolo` | Non (`glm doctor agents --deep` pour sonder `kimi`) | `env` — env KIMI_MODEL_BASE_URL / KIMI_MODEL_API_KEY / KIMI_MODEL_NAME / KIMI_MODEL_PROVIDER_TYPE |
| Cursor CLI | `cursor` | `cursor-agent` | `plain` | `cursor-agent -p "{{mission}}" --force` | Non (`glm doctor agents --deep` pour sonder `cursor-agent`) | `env` — env CURSOR_BASE_URL / CURSOR_API_KEY / CURSOR_MODEL |
| Kiro CLI | `kiro` | `kiro-cli` | `plain` | `kiro-cli chat --no-interactive "{{mission}}"` | Non (`glm doctor agents --deep` pour sonder `kiro-cli`) | `env` — env KIRO_MODEL_BASE_URL / KIRO_MODEL_API_KEY / KIRO_MODEL_NAME |
| Mistral Vibe | `vibe` | `vibe` | `plain` | `vibe -p "{{mission}}"` | Non (`glm doctor agents --deep` pour sonder `vibe`) | `vibe-config` — VIBE_HOME + config.toml 0600 + env |
| Cline CLI | `cline` | `cline` | `plain` | `cline "{{mission}}"` | Non (`glm doctor agents --deep` pour sonder `cline`) | `cline-config` — CLINE_CONFIG_PATH + cline.json 0600 + env |
| DSH (DeepSeek Harness) | `dsh` | `dsh` | `ndjson` | `dsh --profile headless --json "{{mission}}"` | Oui (mission réelle) | `dsh-patch` — DSH_HOME + patch.yml 0600 + env |

## Injection d'endpoint

Chaque liaison utilise la même discipline : clé API transmise par variable d'environnement (`GLM_FLEET_API_KEY` ou variable officielle du CLI), jamais écrite dans un fichier ni dans la base ; fichiers de configuration générés en mode **0600** dans un dossier **0700** ; dossier temporaire supprimé après le run.

| Agent | Mode | Protocoles | Fichiers / variables |
| --- | --- | --- | --- |
| Claude Code (`claude-code`) | `claude-home` | anthropic | CLAUDE_CONFIG_DIR + settings.json 0600 + env |
| OpenCode (`opencode`) | `opencode-config` | openai, anthropic, gemini | OPENCODE_CONFIG_CONTENT + --standalone |
| Codex CLI (`codex`) | `codex-flags` | openai | -c provider glm-fleet + env GLM_FLEET_API_KEY |
| Gemini CLI (`gemini`) | `env` | gemini | env GOOGLE_GEMINI_BASE_URL / GEMINI_API_KEY / -m <modele> |
| Aider (`aider`) | `env` | openai | env OPENAI_API_BASE / OPENAI_API_KEY / --model <modele> |
| Goose (`goose`) | `env` | openai | env OPENAI_HOST / OPENAI_API_KEY / GOOSE_MODEL / GOOSE_PROVIDER |
| Crush (`crush`) | `crush-config` | openai, anthropic, gemini | CRUSH_CONFIG + crush.json 0600 + env |
| Amp (`amp`) | `env` | openai, anthropic, gemini | env AMP_URL / AMP_API_KEY / AMP_MODEL |
| Qwen Code (`qwen`) | `env` | openai | env OPENAI_BASE_URL / OPENAI_API_KEY / OPENAI_MODEL |
| GitHub Copilot CLI (`copilot`) | `env` | openai | env COPILOT_PROVIDER_BASE_URL / COPILOT_PROVIDER_API_KEY / COPILOT_MODEL / COPILOT_PROVIDER_TYPE |
| Droid (`droid`) | `droid-settings` | openai, anthropic, gemini | --settings settings.json 0600 + env |
| iFlow CLI (`iflow`) | `env` | openai | env IFLOW_BASE_URL / IFLOW_API_KEY / IFLOW_MODEL_NAME |
| Plandex (`plandex`) | `plandex-home` | openai, anthropic, gemini | PLANDEX_HOME + models.json 0600 + env |
| Hermes Agent (`hermes`) | `hermes-home` | openai, anthropic | HERMES_HOME + config.yaml 0600 + env |
| Pi Coding Agent (`pi`) | `pi-models` | openai, anthropic, gemini | PI_CODING_AGENT_DIR + models.json 0600 + env |
| OpenClaw (`openclaw`) | `openclaw-config` | openai, anthropic, gemini | OPENCLAW_CONFIG_PATH + openclaw.json 0600 + env |
| Antigravity CLI (`antigravity`) | `antigravity-env` | gemini | GEMINI_API_KEY + GOOGLE_GEMINI_BASE_URL + --settings |
| Kimi Code (`kimi`) | `env` | openai | env KIMI_MODEL_BASE_URL / KIMI_MODEL_API_KEY / KIMI_MODEL_NAME / KIMI_MODEL_PROVIDER_TYPE |
| Cursor CLI (`cursor`) | `env` | openai | env CURSOR_BASE_URL / CURSOR_API_KEY / CURSOR_MODEL |
| Kiro CLI (`kiro`) | `env` | openai | env KIRO_MODEL_BASE_URL / KIRO_MODEL_API_KEY / KIRO_MODEL_NAME |
| Mistral Vibe (`vibe`) | `vibe-config` | openai, anthropic, gemini | VIBE_HOME + config.toml 0600 + env |
| Cline CLI (`cline`) | `cline-config` | openai, anthropic, gemini | CLINE_CONFIG_PATH + cline.json 0600 + env |
| DSH (DeepSeek Harness) (`dsh`) | `dsh-patch` | openai, anthropic, gemini | DSH_HOME + patch.yml 0600 + env |

Tous les adaptateurs intégrés restants exposent une liaison endpoint (aucun agent « compte uniquement »).

## Sonde profonde (`glm doctor agents --deep`)

Pour chaque binaire détecté, la sonde lance l'adaptateur dans un dossier temporaire avec la mission minimale « crée `.glm-probe` contenant `OK` puis affiche `OK` » (timeout 60 s). Elle vérifie le fichier, la présence de `OK` dans la sortie et capture la forme observée (`plain`, `json`, `ndjson` et nombre de lignes). Le statut persistant est enregistré dans le réglage `fleet.agentProbe.<id>` ; aucune sortie brute ni aucun secret n'est journalisé (les valeurs ressemblant à des secrets sont masquées).

## Amazon Q → Kiro

L'entrée historique `amazon-q` (binaire `q`) a été retirée honnêtement du registre : Amazon Q Developer CLI a migré vers Kiro CLI. Utilisez l'adaptateur **Kiro** (`kiro`, binaire `kiro-cli`).

## Agents personnalisés

Un agent personnalisé reste un template de commande avec `{{mission}}`, `{{cwd}}` et `{{timeout}}`, un format de sortie (`plain`, `ndjson`, `json`), des variables d'environnement JSON et un endpoint API optionnel injecté en variables standard OpenAI/Anthropic/Gemini. Il est sondable comme les adaptateurs intégrés lorsqu'il est détecté.
