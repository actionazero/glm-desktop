# Providers & endpoints

GLM Desktop parle quatre protocoles derrière une interface unique
(`glm_llm::provider::Provider`) :

| Protocole | Endpoint | Streaming | Listing | Embeddings |
|---|---|---|---|---|
| `unsloth` | `/v1/chat/completions` | ✅ SSE/JSON | `/v1/models` (`loaded`) | `/v1/embeddings` |
| `openai` | `/chat/completions` | ✅ SSE | `/models` | `/embeddings` |
| `anthropic` | `/v1/messages` | ✅ SSE | `/v1/models` | — |
| `google` | `/v1beta/models/{model}:streamGenerateContent` | ✅ SSE | `/v1beta/models` | — |

Les événements sont normalisés (`Token`, `Thinking`, `ToolCall`, `Done`,
`Error`) et alimentent l'UI existante sans changement.

## Catalogue

Préconfigurés dans Réglages → Modèles & Providers : OpenAI, Anthropic, Google
Gemini, Mistral, xAI, Groq, DeepSeek, OpenRouter, Together, LM Studio, vLLM /
llama.cpp, **Unsloth Studio (local)** et
**Personnalisé** (n'importe quelle URL, proxy LiteLLM, gateway maison). La
base URL et le protocole sont toujours éditables. Unsloth se configure aussi
directement dans **Réglages → Connexions** (identifiant stable
`unsloth-local`).

Les entrées ajoutées depuis le catalogue utilisent un identifiant stable
(`openrouter`, `deepseek`, …) : une clé déjà enregistrée dans le Secret Service
est donc réutilisée automatiquement.

## Unsloth Studio (local)

- Protocole `unsloth`, URL par défaut `http://127.0.0.1:8888/v1`, clé Bearer
  lue dans le trousseau (compte `unsloth-local` ou identifiant du provider).
- `/v1/models` expose `loaded` et `context_length` ; le sélecteur affiche
  **chargé**/**disponible**, la pill topbar un point vert/orange/rouge.
- **`enable_tools: false` est ajouté à chaque corps de chat** : le studio
  n'exécute jamais les outils. Les définitions `tools` restent transmises et le
  function-calling standard est géré côté client (approbations GLM Desktop).
- Erreurs typées : 401/403 → clé à reconfigurer ; connexion refusée/timeout →
  studio injoignable ; 404 ou « not loaded » → modèle à charger (`POST
  /v1/load` ou `unsloth studio run --model …`).
- `POST /v1/embeddings` : modèle par défaut
  `sentence-transformers:unsloth/bge-small-en-v1.5` (384 dimensions).
- Doctor CLI/UI : binaire `unsloth`, studio joignable, clé valide, modèle
  chargé, embeddings réellement testés, bouton **Ouvrir Unsloth Studio**
  (lancement détaché `unsloth studio` puis ouverture de l'URL locale).
  Depuis la 2.4.0, c'est le **seul backend local contrôlé** : un studio
  injoignable ou sans modèle chargé fait échouer `glm doctor`.

## Migration v19

Le backend local historique a été retiré en 2.4.0. La migration SQLite v19
convertit toute connexion locale existante vers `unsloth` / `unsloth-local`,
conserve les données et affiche une bannière de reconfiguration. Aucune clé
n'est déplacée : elle reste dans le trousseau sous `unsloth-local`.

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
- Les modèles locaux (Unsloth Studio) ont un coût nul.

## Vérifications réelles

| Provider | Modèle | Résultat |
|---|---|---|
| DeepSeek | `deepseek-flash` | ✅ streaming réel, 340 → 3 tokens, coût calculé |
| OpenRouter | `qwen/qwen4-35b-a3b` | ✅ streaming réel, 330 → 19 tokens, coût calculé |
| Endpoint personnalisé | mock OpenAI local (`mock-chat`) | ✅ streaming SSE, 8 → 6 tokens |
| DeepSeek (outils) | `deepseek-flash` | ✅ tool-call `write_file` → `read_file`, approbations, coût cumulé |
| Unsloth Studio | `unsloth/LFM2.5-VL-3B-GGUF` | ✅ `/v1/models` (loaded), chat JSON/SSE, `enable_tools:false`, tool-call `read_file`, embeddings 384 dims, RAG import + recherche |
| Unsloth (embeddings) | `sentence-transformers:unsloth/bge-small-en-v1.5` | ✅ 384 dimensions, ingéré un document, recherche sémantique retrouvée |

Anthropic et Google sont implémentés selon leur documentation actuelle mais
n'ont pas pu être testés avec de vraies clés sur cette machine.

## Tool-calling (M8)

Les protocoles reçoivent le schéma des outils et renvoient des appels
normalisés (`ChatEvent::ToolCall`). Les noms et arguments sont validés par le
registre backend ; la boucle est bornée à 8 itérations et chaque appel
destructif exige une approbation UI. Le coût et les tokens de tous les tours
sont cumulés sur le message assistant.

## Limites connues

- Anthropic et Google sont testés sur leur schéma, mais pas avec de vraies clés.
- Les prix restent des estimations du catalogue, sauf OpenRouter.
- Les appels d'outils dépendent du support natif du modèle ; un modèle sans
  tool-calling se comporte comme avant (aucun appel).
