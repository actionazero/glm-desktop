# Providers & endpoints

GLM Desktop parle quatre protocoles derrière une interface unique
(`glm_llm::provider::Provider`) :

| Protocole | Endpoint | Streaming | Listing |
|---|---|---|---|
| `ollama` | `/api/chat` (NDJSON) | ✅ | `/api/tags` |
| `openai` | `/chat/completions` | ✅ SSE | `/models` |
| `anthropic` | `/v1/messages` | ✅ SSE | `/v1/models` |
| `google` | `/v1beta/models/{model}:streamGenerateContent` | ✅ SSE | `/v1beta/models` |

Les événements sont normalisés (`Token`, `Thinking`, `ToolCall`, `Done`,
`Error`) et alimentent l'UI existante sans changement.

## Catalogue

Préconfigurés dans Réglages → Modèles & Providers : OpenAI, Anthropic, Google
Gemini, Mistral, xAI, Groq, DeepSeek, OpenRouter, Together, LM Studio, vLLM /
llama.cpp, Ollama (compat OpenAI), et **Personnalisé** (n'importe quelle URL,
proxy LiteLLM, gateway maison). La base URL et le protocole sont toujours
éditables.

Les entrées ajoutées depuis le catalogue utilisent un identifiant stable
(`openrouter`, `deepseek`, …) : une clé déjà enregistrée dans le Secret Service
est donc réutilisée automatiquement.

## Clés

- Stockage **Secret Service** via `secret-tool` (service `glm-desktop`).
- Jamais en SQLite, jamais dans les logs, jamais dans un fichier de config.
- Affichage masqué (`sk-…4ccc`), test de connexion, rotation et suppression.
- Si le daemon est absent, l'enregistrement échoue explicitement (aucun
  fallback en clair).
- Cloud **opt-in** : ajouter un provider + une clé. Un interrupteur maître
  « Autoriser le cloud » coupe instantanément tous les providers distants.

## Coûts et budget

- Les prix (indicatifs, éditables via le catalogue local et les métadonnées
  OpenRouter) sont affichés par million de tokens.
- Chaque message assistant persiste `provider_id`, tokens et `cost_usd`.
- Budget quotidien en USD (défaut 5, 0 = désactivé) : au-delà du plafond,
  l'envoi est bloqué avec un message explicite.
- Les modèles Ollama locaux ont un coût nul.

## Vérifications réelles

| Provider | Modèle | Résultat |
|---|---|---|
| DeepSeek | `deepseek-flash` | ✅ streaming réel, 340 → 3 tokens, coût calculé |
| OpenRouter | `qwen/qwen4-35b-a3b` | ✅ streaming réel, 330 → 19 tokens, coût calculé |
| Endpoint personnalisé | mock OpenAI local (`mock-chat`) | ✅ streaming SSE, 8 → 6 tokens |
| Ollama local (régression) | `qwen2.5:1.5b` | ✅ streaming, provider `ollama-local` |

Anthropic et Google sont implémentés selon leur documentation actuelle mais
n'ont pas pu être testés avec de vraies clés sur cette machine.

## Limites connues (M7)

- Le tool-calling multi-tours automatique arrive en M8 ; les deltas d'appels
  d'outils sont déjà normalisés mais pas encore exécutés en boucle.
- Les prix sont des estimations du catalogue, sauf OpenRouter qui expose ses
  prix réels.
- Le transport MCP HTTP et l'audit des outils restent en M8.
