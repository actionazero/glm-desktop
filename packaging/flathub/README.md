# Packaging Flathub

Préparation de la soumission Flathub de GLM Desktop (`io.github.actionazero.glm-desktop`).
L'identifiant Flatpak utilise un tiret pour correspondre au dépôt GitHub
`actionazero/glm-desktop` (règle du linter Flathub pour `io.github.*`) ; il est
distinct de l'identifiant Tauri interne (`io.github.actionazero.GlmDesktop`).

## Fichiers

| Fichier | Rôle |
|---|---|
| `io.github.actionazero.glm-desktop.metainfo.xml` | Métadonnées AppStream (installé dans `/app/share/metainfo`) |
| `io.github.actionazero.glm-desktop.desktop` | Entrée bureau (installée dans `/app/share/applications`) |
| `io.github.actionazero.glm-desktop.yml.in` | Modèle de manifeste Flatpak (tag + commit de release) |
| `io.github.actionazero.glm-desktop.yml` | Manifeste généré par `scripts/flathub-prepare.sh` |
| `cargo-sources.json` | Sources Cargo hors ligne (générées depuis `Cargo.lock`) |
| `node-sources.json` | Sources pnpm hors ligne (générées depuis `pnpm-lock.yaml`) |

Les sources générées ne sont pas formatées par Prettier et ne doivent pas être
modifiées à la main.

## Régénérer les sources hors ligne

```bash
# Outils (dans un venv temporaire)
git clone --depth 1 https://github.com/flatpak/flatpak-builder-tools.git /tmp/flatpak-builder-tools
python3 -m venv /tmp/flatpak-venv
/tmp/flatpak-venv/bin/pip install aiohttp tomlkit PyYAML
/tmp/flatpak-venv/bin/pip install /tmp/flatpak-builder-tools/node

# Rust
/tmp/flatpak-venv/bin/python /tmp/flatpak-builder-tools/cargo/flatpak-cargo-generator.py \
  -o packaging/flathub/cargo-sources.json Cargo.lock

# Node/pnpm
/tmp/flatpak-venv/bin/flatpak-node-generator --no-requests-cache --no-playwright-browsers \
  --pnpm-store-version v11 \
  --node-sdk-extension org.freedesktop.Sdk.Extension.node22//26.08 \
  -o packaging/flathub/node-sources.json pnpm pnpm-lock.yaml
```

`pnpm` v12 est fourni hors ligne par l'archive native `@pnpm/exe.linux-x64`
(ou `linux-arm64`) déclarée dans le manifeste. Si `packageManager` change dans
`package.json`, mettre à jour l'URL, la version et le SHA256 dans le modèle.

## Préparer et valider une release

```bash
scripts/flathub-prepare.sh 2.22.23
```

Le script lit le tag Git, remplit le manifeste, vérifie les JSON, valide
AppStream et le fichier `.desktop`, puis lance `flatpak-builder-lint` s'il est
disponible. Le manifeste référence le tag et son commit : le régénérer après
chaque release et commiter le manifeste mis à jour.

## Construire localement

Runtime : `org.gnome.Platform//51` et `org.gnome.Sdk//51`, extensions
`org.freedesktop.Sdk.Extension.rust-stable//26.08` et
`org.freedesktop.Sdk.Extension.node22//26.08`.

```bash
flatpak install --user flathub \
  org.gnome.Platform//51 org.gnome.Sdk//51 \
  org.freedesktop.Sdk.Extension.rust-stable//26.08 \
  org.freedesktop.Sdk.Extension.node22//26.08
flatpak-builder --user --force-clean --repo=/tmp/flatpak-repo \
  /tmp/flatpak-build packaging/flathub/io.github.actionazero.glm-desktop.yml
```

Vérification effectuée en 2.22.23 : build hors ligne complet (Cargo 556
crates + pnpm 715 paquets), `flatpak-builder-lint manifest` et `builddir` OK
(seul reste le message habituel sur les captures externes non encore miroitées
par Flathub), installation du bundle et lancement de l'application dans le bac
à sable (processus actif après 10 s, aucune erreur GTK/WebKit).

Manifeste **2.24.0** régénéré et prêt pour une future resoumission (voir ci-dessous).

## Soumettre à Flathub

Dernière soumission : [flathub/flathub#11783](https://github.com/flathub/flathub/pull/11783) (branche `new-pr`, manifeste 2.23.0), **fermée automatiquement** par le vérificateur Flathub : historique public du dépôt trop récent (premier commit < 14 jours, aucune activité 14–90 jours avant) et checklist/vidéo de démonstration manquantes. Pour resoumettre : compléter la checklist officielle avec une vidéo Linux/Flatpak, puis attendre que l'ancienneté du dépôt satisfasse la règle (ou répondre au bot avec des liens d'utilisation réelle et d'engagement de maintenance).

1. Créer un fork de `flathub/flathub` (branche `new-pr`).
2. Copier à la racine du fork `io.github.actionazero.glm-desktop.yml`,
   `cargo-sources.json` et `node-sources.json`.
3. Ouvrir une pull request vers `new-pr`.
4. Justifier les permissions dans la PR :
   - `--filesystem=home` : les missions et la flotte travaillent sur des dépôts
     Git et worktrees dans le dossier personnel de l'utilisateur ;
   - `--share=network` : providers LLM, Ollama local et connecteurs ;
   - `--talk-name=org.freedesktop.secrets` : clés et jetons dans le trousseau ;
   - `--socket=pulseaudio` : dictée et synthèse vocales.
5. Limites connues du bac à sable : les outils hôtes externes (Ollama, git,
   whisper, piper, ydotool) ne sont pas embarqués dans le runtime GNOME ;
   l'application reste utilisable pour le chat et les providers réseau, et les
   fonctions qui dépendent de binaires hôtes nécessitent une version native
   (paquet Arch/AppImage). Computer Use n'est pas disponible sous Flatpak.
