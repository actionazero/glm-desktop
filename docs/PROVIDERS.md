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
- Plafond quotidien en USD (défaut 5, actif ; 0 $ bloque tous les envois) :
  alerte à 80 %, blocage à 100 % avec message explicite. L'interrupteur
  « Plafond quotidien actif » désactive le plafond pour des dépenses
  illimitées (les coûts restent suivis). La dépense du jour inclut chat,
  flotte et sous-agents (bots Dots).
- Les modèles Ollama locaux ont un coût nul.

## Vérifications réelles

| Provider | Modèle | Résultat |
|---|---|---|
| DeepSeek | `deepseek-flash` | ✅ streaming réel, 340 → 3 tokens, coût calculé |
| OpenRouter | `qwen/qwen4-35b-a3b` | ✅ streaming réel, 330 → 19 tokens, coût calculé |
| Endpoint personnalisé | mock OpenAI local (`mock-chat`) | ✅ streaming SSE, 8 → 6 tokens |
| Ollama local (régression) | `qwen2.5:1.5b` | ✅ streaming, provider `ollama-local` |
| DeepSeek (outils) | `deepseek-flash` | ✅ tool-call `write_file` → `read_file`, approbations, coût cumulé |
| Ollama (outils) | `qwen2.5:1.5b` | ✅ tool-call `list_directory` en pleine génération |

Anthropic et Google sont implémentés selon leur documentation actuelle mais
n'ont pas pu être testés avec de vraies clés sur cette machine.

## Recherche et lecture web (DeepSeek Search/Fetch)

Le provider DeepSeek reste OpenAI-compatible pour le chat (`/v1/chat/completions`),
mais les outils natifs `web_search` et `web_fetch` utilisent les API dédiées
`POST https://api.deepseek.com/v1/tools/search` et `/v1/tools/fetch` avec la
même clé `deepseek` du Secret Service (Bearer). Ils fonctionnent avec n'importe
quel modèle de chat tant que la clé DeepSeek est enregistrée. En cas d'absence
de clé ou d'échec, la recherche se replie sur SearXNG, Tavily puis Brave ; la
lecture se replie sur une récupération HTTP(S) directe avec extraction HTML →
Markdown. Aucune clé n'est journalisée ni renvoyée dans les erreurs.

## Tool-calling (M8)

Les quatre protocoles reçoivent le schéma des outils et renvoient des appels
normalisés (`ChatEvent::ToolCall`). Les noms et arguments sont validés par le
registre backend ; la boucle est bornée à 8 itérations et chaque appel
destructif exige une approbation UI. Le coût et les tokens de tous les tours
sont cumulés sur le message assistant.

## Connecteurs (16 services)

Les connecteurs sont documentés par le crate `glm-connect` et exposés dans
Réglages → Connexions. Seize services sont disponibles : Telegram, WhatsApp,
Discord, Matrix, Gmail, Google Calendar, IMAP/SMTP, Outlook/M365, Notion,
GitHub, Slack, Forgejo, GitLab, Linear, Nextcloud et RSS/Atom (Obsidian retiré en 2.7.2).

| Service | Catégorie | Authentification | Capacités |
|---|---|---|---|
| Telegram | Messagerie | Jeton bot | lire, envoyer, lister les canaux |
| WhatsApp | Messagerie | Passerelle locale (Baileys) | lire, envoyer, lister |
| Discord | Messagerie | Jeton bot | lire, envoyer, lister |
| Matrix | Messagerie | Jeton | lire, envoyer, lister |
| Gmail | E-mail / agenda | OAuth2 (PKCE loopback) | lire, envoyer |
| Google Calendar | E-mail / agenda | OAuth2 (PKCE loopback) | lire/créer des événements |
| IMAP/SMTP | E-mail / agenda | Mot de passe (trousseau) | lire, envoyer, lister |
| Outlook/M365 | E-mail / agenda | OAuth2 (PKCE loopback) | lire, envoyer, événements |
| Notion | Productivité | OAuth2 (PKCE loopback) | chercher, lire, créer une page |
| GitHub | Productivité | Jeton personnel | lister les dépôts, lire/créer une issue |
| Slack | Productivité | Jeton | lire, envoyer, lister |
| Forgejo | Productivité | Jeton personnel | lister les dépôts, lire/créer une issue |
| GitLab | Productivité | Jeton personnel | lister les projets, lire/créer une issue |
| Linear | Productivité | Clé API personnelle | lire/créer une issue (GraphQL) |
| Nextcloud | Productivité | Identifiant + mot de passe d'application | lister/lire/créer des notes |
| RSS / Atom | Productivité & veille | Accès public (URL de flux, sans secret) | lire le flux (titre, lien, résumé, date), déduplication, événements pour automatisations |

- **Secrets** : jeton/mot de passe et client secret OAuth uniquement dans le
  Secret Service (`service=glm-desktop`, `account=connection/<service>`), jamais
  en SQLite ni dans les logs. Le Client ID et les URL OAuth non secrètes sont
  enregistrés en base ; le Client secret reste en mémoire pour le flux.
- **États vérifiés** : la saisie d'un jeton ou mot de passe effectue un ping
  live (`getMe`, `/user`, `/me`, IMAP…) avant de passer la carte à « Connecté ».
  Une erreur est stockée avec un code stable (`auth`, `network`, `rate_limit`,
  `dependency`, `pairing`, `denied`, `api`) traduit en fr/en avec une action
  corrective ; l'identité vérifiée est affichée.
- **Sync et reprise** : boucle de fond asynchrone (première passe ~2 s puis
  intervalle réglable 30 s–15 min), rate-limit 2 s/service, journal des
  synchronisations avec nombre d'éléments, backoff automatique 30 s → 2 min →
  5 min. Telegram persiste son `offset` et accumule les conversations.
- **Sécurité des outils** : lecture seule par défaut ; les outils
  `connection_<id>_<capacité>` d'envoi ne sont exposés qu'après activation de
  « permettre l'envoi » et chaque envoi exige une approbation explicite (jamais
  auto-approuvé, même en mode confiance).
- **Doctor** : `glm doctor` affiche pour chaque connecteur la disponibilité,
  l'état de connexion, dernier ping, dernière sync et erreur éventuelle avec
  l'action à effectuer.
- **Limites** : WhatsApp nécessite la passerelle Baileys locale ; Gmail,
  Calendar, Outlook, Notion et Slack exigent votre propre application
  développeur OAuth ; Telegram (réel) et GitHub (PAT réel) ont été validés
  contre les services en ligne. Les nouveaux connecteurs Forgejo, GitLab,
  Linear et Nextcloud sont couverts par les tests de registre/exécution mais
  n'ont pas encore été testés contre de vrais comptes ; RSS / Atom est validé
  par des tests de parsing RSS 2.0/Atom et un serveur HTTP local (test, sync,
  déduplication, événements).

## Limites connues

- Anthropic et Google sont testés sur leur schéma, mais pas avec de vraies clés.
- Les prix restent des estimations du catalogue, sauf OpenRouter.
- Les appels d'outils dépendent du support natif du modèle ; un modèle sans
  tool-calling se comporte comme avant (aucun appel).
