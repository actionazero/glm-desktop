# Flathub — notes de soumission

**Le build Flathub n'a pas été exécuté.** `flatpak` et `flatpak-builder` ne sont
pas installés dans l'environnement de cette version ; seuls le YAML et le XML
ont été relus statiquement.

## Contenu

- `com.glm.desktop.yml` — manifeste (runtime GNOME 49, extensions
  Rust et Node 22, permissions minimales, `cleanup`).
- `com.glm.desktop.metainfo.xml` — AppStream (description, captures,
  versions 2.3.10, 2.3.9, 2.3.8, 2.3.7, 2.3.0, 2.2.2, 2.1.0 et 1.23.0, `content_rating` OARS).
- `com.glm.desktop.desktop` — lanceur Flathub.
- `icons/com.glm.desktop.png` (128 px) et `@2x` (256 px).

## Avant de soumettre

1. Générer les sources hors ligne (obligatoire : le build Flathub est sans
   réseau) :
   ```bash
   python3 flatpak-cargo-generator.py Cargo.lock -o cargo-sources.json
   flatpak-pnpm-generator pnpm-lock.yaml -o pnpm-sources.json
   ```
   Ajouter ensuite les deux entrées `type: file` dans `sources` du manifeste et
   remplacer `pnpm install --offline` par l'installation issue de ces sources
   (le manifeste actuel utilise Corepack, ce qui suppose un accès réseau).
2. Construire localement :
   ```bash
   flatpak-builder --user --install --force-clean build-dir \
     com.glm.desktop.yml
   flatpak run com.glm.desktop
   flatpak run --command=glm com.glm.desktop --version
   ```
3. Valider l'AppStream :
   ```bash
   appstreamcli validate com.glm.desktop.metainfo.xml
   ```
4. Ouvrir une PR sur `flathub/flathub` (branche `new-pr`) avec le manifeste,
   le metainfo, le desktop et les icônes.

## Identifiant et permissions

- L'identifiant Flathub est `com.glm.desktop`, aligné sur `tauri.conf.json`.
  Flathub vérifie la propriété du domaine inverse (`glm.com`) : si elle ne peut
  pas être prouvée, adopter `io.github.actionazero.GlmDesktop` (autorisé pour
  les projets GitHub) et changer en même temps l'identifiant Tauri, au prix
  d'un nouveau répertoire de données WebKit.
- `--share=network` est nécessaire pour joindre Ollama sur
  `127.0.0.1:11434` et les providers cloud opt-in.
- `--talk-name=org.freedesktop.secrets` donne accès au trousseau (clés API,
  jeton du serveur local) ; sans lui, la saisie des clés échoue explicitement.
- Les dossiers `xdg-documents`, `xdg-download` et
  `~/.local/share/glm-desktop` sont accessibles ; le reste du `$HOME` ne l'est
  pas. Le choix d'un dossier de travail hors de ces chemins nécessite un
  portail ou une permission supplémentaire, non accordée ici.
- Le terminal intégré et les outils shell s'exécutent **dans le bac à sable**
  Flatpak, pas sur l'hôte.

## Relation avec les autres paquets

- `packaging/aur/` : paquet Arch/AUR (système, sans bac à sable).
- `packaging/nix/` : flake Nix.
- `PKGBUILD` racine : build local depuis un checkout, source de l'AppImage.
