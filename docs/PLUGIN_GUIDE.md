# Guide des plugins de capacité

Les plugins de capacité étendent GLM Desktop **sans code exécuté au
chargement** : un dossier contient un manifeste déclaratif `plugin.json`, des
compétences `SKILL.md`, éventuellement des binaires pour des serveurs MCP et un
bundle UI optionnel chargé dynamiquement par l'hôte (vue et/ou section de
réglages). L'utilisateur et l'agent pilotent le tout via la conversation, la
CLI `glm plugins` et `glm doctor`.

## Répertoires scannés

- `~/.local/share/glm-desktop/plugins/<nom>/` : plugins installés par
  l'utilisateur (prioritaires).
- `examples/` du dépôt : plugins d'exemple (un plugin utilisateur de même nom
  masque l'exemple correspondant).
- `plugins-optionnels/gallery/` : plugin optionnel non chargé automatiquement,
  à installer avec `glm plugins install plugins-optionnels/gallery` pour
  activer la Galerie réseaux sociaux (permission `gallery`).

L'application charge les plugins au démarrage (skills dans le registre et
serveurs MCP dans la configuration, activés par défaut). La CLI permet de
valider, installer et désinstaller.

## Format du manifeste

```json
{
  "name": "plugin-hello",
  "version": "1.0.0",
  "description": "Plugin d'exemple : une compétence et un serveur MCP hello_world.",
  "permissions": ["skills", "mcp"],
  "skills": ["skills/hello-skill"],
  "mcp_servers": [
    {
      "id": "plugin-hello",
      "name": "Plugin Hello",
      "command": "hello-mcp",
      "args": [],
      "env": {},
      "transport": "stdio",
      "enabled": true
    }
  ],
  "bin": ["bin"]
}
```

- `name` : `a-z`, `0-9`, tirets, 1–48 caractères, unique.
- `version` : `x.y.z`.
- `description` : non vide, 500 caractères maximum.
- `permissions` : sous-ensemble strict de la liste ci-dessous.
- `skills` : chemins relatifs vers des dossiers contenant `SKILL.md` (ou
  directement un `SKILL.md`). L'identifiant de compétence est le nom du
  dossier ; il ne peut pas collisionner avec une compétence intégrée, une
  compétence utilisateur non marquée par ce plugin, ou une autre compétence
  du plugin.
- `mcp_servers` : serveurs MCP (`stdio`, `http` ou `sse`). Les identifiants
  ne peuvent pas écraser un serveur existant qui n'appartient pas au plugin.
  Pour `stdio`, la commande doit exister dans `bin/` ou dans le `PATH`.
- `bin` : chemins relatifs (fichiers ou dossiers) existants. Les dossiers sont
  ajoutés en tête du `PATH` des serveurs MCP du plugin, et les scripts doivent
  être exécutables. Les liens symboliques sont refusés à l'installation.
- `ui` (optionnel) : `{ "entry": "ui/build/plugin.js", "css": "ui/build/plugin.css",
  "signature": "ui/build/plugin.js.sig", "views": [{ "id": "images",
  "title": "Galerie", "title_en": "Gallery", "icon": "images", "settings": true }] }`.
  `entry`, `css` et `signature` sont des chemins relatifs existants (8 Mo max
  pour le bundle) ; `signature` est une signature Minisign détachée du bundle
  JS, obligatoire et vérifiée avec la clé publique du projet avant tout
  chargement (`scripts/sign-plugin-ui.sh <bundle.js>`). `views` déclare les
  emplacements UI fournis par le plugin. Le bundle est un module ES autonome exportant
  `mount(container, host)` et retournant `{ update(host), unmount() }` ; il est
  chargé à la demande quand l'emplacement est affiché, avec sa feuille de style
  injectée dans le document et le contexte hôte (locale, traductions, provider,
  modèle actif, contexte de réglages) transmis par `update`.

Le manifeste est validé strictement (`deny_unknown_fields`) : toute clé
inconnue, tout champ manquant ou toute valeur invalide produit une erreur
explicite listant chaque problème.

## Compétences et origine

Quand un plugin est enregistré, chaque `SKILL.md` est copié dans le registre
des compétences (`~/.local/share/glm-desktop/skills/<id>/SKILL.md`) avec une
ligne de frontmatter `plugin: <nom>`. La compétence apparaît dans
`SkillsView` sans aucune nouvelle ligne d'interface, avec son origine plugin.
La désinstallation supprime uniquement les compétences marquées par ce plugin.

## Permissions et approbations

Les permissions déclaratives sont validées puis mappées vers les scopes
d'approbation existants (variables d'environnement `GLM_PLUGIN_NAME`,
`GLM_PLUGIN_PERMISSIONS`, `GLM_PLUGIN_APPROVAL_SCOPES` transmises aux serveurs
MCP du plugin) :

| Permission | Scope d'approbation |
|---|---|
| `read` | `read` |
| `write` | `write` |
| `shell` | `shell` |
| `network`, `outbound` | `outbound` |
| `image-generation` | `image-generation` |
| `computer` | `computer` |
| `gallery` | `gallery` (active la vue Galerie réseaux sociaux) |
| `skills` | `skill` |
| `mcp` | `mcp` |

Tout appel d'outil MCP reste soumis à l'approbation standard de GLM Desktop
et aux listes noires existantes (`glm-server` n'expose jamais `mcp__*`, les
arguments référençant des secrets restent bloqués). Un plugin ne peut pas
contourner ces garde-fous.

## Sécurité

- **Aucun code arbitraire au chargement** : seuls `plugin.json`, les `SKILL.md`,
  les bundles UI (lus à la demande, sans exécution pendant le chargement du
  plugin) et l'existence des binaires sont lus. Les serveurs MCP ne sont lancés
  que par la boucle d'outils normale, sur approbation. Un bundle UI s'exécute
  dans la WebView de l'application avec les droits de celle-ci : n'installez
  que des plugins de confiance, comme pour tout code local.
- Pas de liens symboliques dans un plugin installé.
- Collisions refusées : nom de plugin, identifiant de compétence, identifiant
  de serveur MCP, compétence intégrée ou existante non possédée.
- Aucun secret ne doit figurer dans un manifeste ou une compétence.

## CLI

```bash
glm plugins list
glm plugins check examples/plugin-hello
glm plugins install examples/plugin-hello
glm plugins remove plugin-hello
```

- `check` valide le dossier sans rien installer.
- Réglages → Plugins (UI) liste, installe et désinstalle aussi les plugins ;
  un redémarrage recharge les vues UI et compétences.
- `install` copie le plugin dans `~/.local/share/glm-desktop/plugins/<nom>`,
  enregistre ses compétences et ses serveurs MCP dans la base.
- `remove` supprime le dossier installé et nettoie skills/serveurs MCP du
  plugin.

## Exemple fourni : `examples/plugin-hello`

- `skills/hello-skill/SKILL.md` : compétence d'exemple.
- `bin/hello-mcp` : serveur MCP stdio Python trivial exposant `hello_world`
  (handshake `initialize`, `tools/list`, `tools/call`).
- `plugin.json` : manifeste déclaratif avec `permissions: ["skills", "mcp"]`.

Après `glm plugins install examples/plugin-hello` et redémarrage de
l'application, l'outil `mcp__plugin-hello__hello_world` est disponible dans la
boucle d'outils (avec approbation standard) et la compétence `hello-skill`
apparaît dans la bibliothèque avec l'origine `plugin-hello`.


## API UI v1 (sandbox iframe)

Les bundles UI signés (Minisign) sont exécutés dans une iframe
`sandbox="allow-scripts allow-forms"` à origine opaque. Le module ES exporte
`mount(container, host)` et retourne `{ update(host), unmount() }`. L'hôte
fournit `locale`, `messages`, `setView`, `attachFile`, `selectedProviderId`,
`selectedModel` et, pour une vue de réglages, `settings` (`providers`,
`imageProviderId`, `get`, `update`, `t`, `setView`).

L'API v1 ajoute :

- `window.glmPlugin.version === "1"`.
- `window.glmPlugin.storage.get(key)`, `.set(key, value)`, `.remove(key)`,
  `.clear()` : stockage clé/valeur persistant namespacé par plugin (valeurs
  ≤ 10 000 caractères, quota total ≤ 50 000 caractères par plugin ; `.clear()`
  purge tout le namespace et renvoie le nombre de clés supprimées), disponible
  uniquement avec la permission `storage`.
- `window.glmPlugin.invoke(command, args)` : commande Tauri soumise à
  l'allowlist de l'hôte (mêmes règles que `@tauri-apps/api/core:invoke`). Le
  stockage namespacé est purgé automatiquement à la désinstallation du plugin.
- Permissions de manifeste : `storage` et `commands:<nom>` (par exemple
  `commands:images_list`). Seules les commandes `gallery`, `read` (lecture
  seule) et les commandes explicitement déclarées par `commands:<nom>` sont
  autorisées ; les commandes `plugin_*` ne sont jamais délégables via
  `commands:`. `set_setting` reste limité par permission (pour `gallery` :
  préfixes `images.` et `vision.`).
- Les appels Tauri hérités (`@tauri-apps/api/core` `invoke`/`convertFileSrc`)
  passent par un shim limité aux mêmes règles ; `plugin:*` et les callbacks
  Tauri ne sont pas disponibles.


## Exemple complet : plugin UI avec `storage` et `invoke`

Le dossier [`docs/examples/plugin-ui-v1/`](examples/plugin-ui-v1/) fournit un
manifeste et un bundle ES minimal :

```json
{
  "name": "plugin-ui-v1-example",
  "version": "1.0.0",
  "description": "Exemple UI v1 : stockage namespacé et invocation get_settings.",
  "permissions": ["read", "storage"],
  "skills": [],
  "mcp_servers": [],
  "bin": [],
  "ui": {
    "entry": "ui/build/example.js",
    "css": "ui/build/example.css",
    "signature": "ui/build/example.js.sig",
    "views": [
      { "id": "example", "title": "Exemple", "title_en": "Example", "icon": "puzzle", "settings": true }
    ]
  }
}
```

```js
// ui/build/example.js — à compiler depuis ui.js puis à signer avec
// scripts/sign-plugin-ui.sh ui/build/example.js
export function mount(container, host) {
  let count = 0;
  const render = async () => {
    const saved = Number((await window.glmPlugin.storage.get("count")) ?? 0);
    count = Number.isFinite(saved) ? saved : 0;
    const settings = await window.glmPlugin.invoke("get_settings");
    container.textContent = `Compteur : ${count} · réglages : ${Object.keys(settings).length}`;
  };
  const button = document.createElement("button");
  button.textContent = "Incrémenter";
  button.addEventListener("click", async () => {
    count += 1;
    await window.glmPlugin.storage.set("count", String(count));
    await render();
  });
  container.append(button);
  void render();
  return { update: () => void render(), unmount: () => button.remove() };
}
```

- `window.glmPlugin.invoke("get_settings")` est autorisé par la permission
  `read` ; pour une commande hors de l'allowlist standard, déclarez
  `commands:<nom>` dans le manifeste (les commandes `plugin_*` restent
  interdites).
- `storage.set("count", …)` est limité à 10 000 caractères par valeur et
  50 000 caractères au total pour ce plugin ; `.clear()` purge le namespace.
- La désinstallation du plugin supprime automatiquement toutes ses clés
  `glm-plugin-storage:<plugin>:*`.
