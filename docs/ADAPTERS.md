# Adaptateurs d'agents de la Flotte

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
| Claude Code | `claude` | `claude -p "{{mission}}" --output-format stream-json --verbose` | Documentation Anthropic / code existant | Non |
| OpenCode | `opencode` | `opencode run --format json --auto --archived "{{mission}}"` | Documentation OpenCode / code existant | **Oui** (mission git, worktree, diff) |
| Codex CLI | `codex` | `codex exec --json --full-auto "{{mission}}"` | Documentation OpenAI Codex / code existant | Non |
| Gemini CLI | `gemini` | `gemini -p "{{mission}}" --output-format json --yolo` | Documentation Gemini CLI / code existant | Non |
| Aider | `aider` | `aider --message "{{mission}}" --yes --no-auto-commits` | [Scripting Aider](https://aider.chat/docs/scripting.html) | **Oui** (version 0.86.2, fichier + diff vérifiés) |
| Goose | `goose` | `goose run -t "{{mission}}" --no-session --output-format json` | [Goose CLI commands](https://block.github.io/goose/docs/guides/goose-cli-commands/) | Non |
| Crush | `crush` | `crush run "{{mission}}"` | [Crush CLI](https://crush.charm.land/reference/cli) — `run` documenté, flags d'auto-approbation non confirmés | Non |
| Amp | `amp` | `amp -x "{{mission}}"` | [Amp execute mode](https://ampcode.com/docs/cli/execute-mode) | Non (les outils nécessitant une approbation peuvent faire échouer `-x`) |
| Qwen Code | `qwen` | `qwen -p "{{mission}}" --output-format json --yolo` | [Qwen Code](https://qwenlm.github.io/qwen-code-docs/) — headless `-p` confirmé, `--yolo` non confirmé sur cette version | Non |
| GitHub Copilot CLI | `copilot` | `copilot -p "{{mission}}" --allow-all-tools` | [Copilot CLI programmatique](https://docs.github.com/copilot/concepts/agents/about-copilot-cli) | Non |
| Amazon Q Developer CLI | `q` | `q chat --no-interactive "{{mission}}"` | Amazon Q CLI a migré vers [Kiro CLI](https://kiro.dev/docs/cli/) — flags historiques non confirmés | Non |
| Droid | `droid` | `droid exec --auto medium -o stream-json "{{mission}}"` | [Droid Exec](https://docs.factory.ai/docs/droid-exec/overview) | Non |
| iFlow CLI | `iflow` | `iflow -p "{{mission}}" --yolo` | [iFlow CLI](https://github.com/iflow-ai/iflow-cli) — mode headless non documenté, arrêt annoncé en avril 2026 | Non |
| Plandex | `plandex` | `plandex tell "{{mission}}" --auto` | [Plandex](https://docs.plandex.ai/) — commande `tell`/`--auto` non confirmée dans la doc publique | Non |
| Hermes Agent | `hermes` | `hermes -z "{{mission}}" --yolo` | [Hermes CLI commands](https://hermes-agent.nousresearch.com/docs/reference/cli-commands) — `-z` (one-shot scripté) et `--yolo` (« Bypass dangerous-command approval prompts ») confirmés | Non |
| Pi Coding Agent | `pi` | `pi -p "{{mission}}"` | [Pi docs](https://pi.dev/docs) — mode headless `-p` | Non |
| OpenClaw | `openclaw` | `openclaw agent --agent main --message "{{mission}}"` | [OpenClaw CLI](https://clawdocs.org/reference/cli) — sous-commande `agent` + `--message` | Non |
| Antigravity CLI | `agy` | `agy -p "{{mission}}"` | [Antigravity CLI](https://antigravity.google/docs/cli/) — mode headless `-p` | Non |
| Kimi Code | `kimi` | `kimi -p "{{mission}}" --yolo` | [Kimi Code cheat sheet](https://www.kimi.ai/academy/kimi-code-cheat-sheet) — `-p` headless, `--yolo` recopiés de la cheat sheet officielle | Non |
| Cursor CLI | `cursor-agent` | `cursor-agent -p "{{mission}}" --force` | [Cursor CLI headless](https://cursor.com/docs/cli/headless) — `-p` et `--force` documentés | Non |
| Kiro CLI | `kiro-cli` | `kiro-cli chat --no-interactive "{{mission}}"` | [Kiro CLI](https://kiro.dev/docs/cli/) — `chat --no-interactive` | Non |
| Mistral Vibe | `vibe` | `vibe -p "{{mission}}"` | [mistral-vibe](https://github.com/mistralai/mistral-vibe) — mode programme `-p` | Non |
| Cline CLI | `cline` | `cline "{{mission}}"` | [Cline CLI](https://docs.cline.bot/usage/cli-overview) — exécution headless sans session interactive | Non |
| DSH (DeepSeek Harness) | `dsh` | `dsh --profile headless --json "{{mission}}"` | Docs locales du paquet `@deepseek-ai/dsh` 0.3.0-rc.2 (`dsh --help`, `dsh --profile headless --help`) + vérification réelle | **Oui** (0.3.0-rc.2 : fichier créé, sortie NDJSON texte/outils/tokens, réponse OK) |

## Liaison fournisseur et détection des modèles

Chaque agent peut être associé à un fournisseur arbitraire. La liaison est
décrite par `crates/glm-agents/src/endpoint.rs` (`builtin_binding`) :

| Agent | Protocole | Variables injectées | Flag modèle |
| --- | --- | --- | --- |
| Les 7 CLI déjà liés (2.3.3) | OpenAI ou Anthropic selon l'agent | URL de base + clé API + modèle | selon l'agent |
| `opencode` | OpenAI | `OPENCODE_CONFIG_CONTENT` fusionné | — |
| `hermes` | OpenAI | `OPENAI_BASE_URL`, `OPENAI_API_KEY`, `HERMES_MODEL` | aucun (tout par variables) |
| `pi`, `openclaw`, `antigravity`, `kimi`, `cursor`, `kiro`, `vibe`, `cline`, `amp`, `copilot`, `droid`, `iflow`, `crush`, `plandex`, `dsh` | — | aucune | — |

### DSH (DeepSeek Harness)

`dsh` gère sa propre authentification : la variable `DEEPSEEK_API_KEY` dans
l'environnement de lancement (ou le service de credentials de `dsh`, alimenté
par la page Models de son interface web). GLM Desktop ne stocke ni ne code
aucune clé pour cet agent et ne lui associe pas d'endpoint fournisseur.

- Détection : binaire `dsh` dans le `PATH` + `dsh --version`.
- Installation : `npm install -g @deepseek-ai/dsh` (paquet npm officiel).
- Headless : `dsh --profile headless --json "{{mission}}"` (la mission reste un
  seul argument, échappement standard du template, cwd = workspace/worktree).
- Sortie : événements NDJSON (`session`, `status`, `thinking`, `tool_call`,
  `tool_result`, `text`, `final`) mappés vers la sortie lisible (texte, outils,
  tokens). Sans clé, `dsh` écrit sur stderr
  `dsh: MISSING_CREDENTIAL: … DEEPSEEK_API_KEY …` : la ligne réelle est
  conservée dans la sortie du run et le run échoue proprement (code 1).

- **Hermes** est le seul nouvel adaptateur lié à un fournisseur arbitraire :
  sa [référence officielle](https://hermes-agent.nousresearch.com/docs/reference/cli-commands)
  documente `OPENAI_BASE_URL`, `OPENAI_API_KEY` et `HERMES_MODEL`.
- **Pi** accepte des fournisseurs personnalisés uniquement via `models.json`,
  sans variable d'environnement d'URL de base : il reste lié à son propre compte.
- **Détection des modèles** : dès qu'un fournisseur est choisi dans la galerie
  d'agents, l'application appelle la commande Tauri `list_provider_models` et
  remplit un sélecteur avec les modèles détectés (défaut du fournisseur inclus).
  Si la détection échoue ou renvoie une liste vide, le champ repasse en saisie
  libre. Une valeur enregistrée hors liste reste sélectionnable.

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
d'environnement sont un objet JSON. Le bouton **Tester** exécute une
micro-mission dans un dossier temporaire et affiche la sortie, le code de
sortie et la présence de `test.txt`.
