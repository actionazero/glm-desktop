# Flathub — build et notes de soumission

L'application Flathub utilise l'identifiant `io.github.actionazero.GlmDesktop`,
aligné sur `apps/desktop/src-tauri/tauri.conf.json`.

## Contenu

- `io.github.actionazero.GlmDesktop.yml` — manifeste (runtime GNOME 51,
  extensions Rust et Node 22, permissions minimales, `cleanup`).
- `io.github.actionazero.GlmDesktop.metainfo.xml` — AppStream (description,
  captures, versions, `content_rating` OARS).
- `io.github.actionazero.GlmDesktop.desktop` — lanceur Flathub.
- `icons/io.github.actionazero.GlmDesktop.png` (128 px) et `@2x` (256 px).
- `cargo-sources.json` — 1 093 sources Cargo générées depuis `Cargo.lock`
  avec `flatpak-cargo-generator.py`.
- `pnpm-sources.json` — 521 sources pnpm générées depuis `pnpm-lock.yaml`
  avec `flatpak-node-generator pnpm ... --pnpm-store-version v11` (store v11
  compatible pnpm 12).
- L’archive pnpm 12.26.0 et les binaires natifs `@pnpm/exe.linux-{x64,arm64}`
  sont inclus comme sources pour un build strictement hors ligne, avec
  `--trust-lockfile` pour éviter la vérification de métadonnées en ligne.

## Régénérer les sources hors ligne

```bash
flatpak-cargo-generator.py Cargo.lock -o cargo-sources.json
flatpak-node-generator pnpm pnpm-lock.yaml -o pnpm-sources.json \
  --pnpm-store-version v11
```

## Construire localement

```bash
flatpak-builder --user --force-clean --build-only \
  --state-dir ~/.cache/glm-flatpak-state \
  --repo ~/.cache/glm-flatpak-repo \
  ~/.cache/glm-flatpak-build \
  io.github.actionazero.GlmDesktop.yml
```

Le manifeste pointe sur le tag Git `v2.9.1` du dépôt GitHub (`type: git`,
`dest: source`). Une fois le dépôt Flatpak exporté, le lancement et la CLI se
vérifient par :

```bash
flatpak run io.github.actionazero.GlmDesktop
flatpak run --command=glm io.github.actionazero.GlmDesktop --version
appstreamcli validate io.github.actionazero.GlmDesktop.metainfo.xml
desktop-file-validate io.github.actionazero.GlmDesktop.desktop
```

## Soumettre à Flathub (après accord explicite)

1. Créer un fork de `flathub/flathub` et la branche `new-pr` (ou utiliser
   `flathub/new-pr`).
2. Copier le manifeste, le metainfo, le desktop, les icônes et les deux
   fichiers de sources hors ligne à la racine du dépôt.
3. Ouvrir la pull request ; le compte Flathub et l’accord sur le contenu exact
   sont requis avant toute publication.

## Identifiant et permissions

- L’identifiant `io.github.actionazero.GlmDesktop` est aligné entre Tauri,
  AppStream, lanceur et icônes.
- `--share=network` est nécessaire pour joindre Ollama sur
  `127.0.0.1:11434` et les providers cloud opt-in.
- `--talk-name=org.freedesktop.secrets` donne accès au trousseau (clés API,
  jeton du serveur local) ; sans lui, la saisie des clés échoue explicitement.
- Les dossiers `xdg-documents`, `xdg-download` et
  `~/.local/share/glm-desktop` sont accessibles ; le reste du `$HOME` ne l'est
  pas. Le terminal intégré et les outils shell s'exécutent dans le bac à sable
  Flatpak, pas sur l'hôte.

## Relation avec les autres paquets

- `packaging/aur/` : paquet Arch/AUR (système, sans bac à sable).
- `packaging/nix/` + `flake.nix` : flake Nix.
- `PKGBUILD` racine : build local depuis un checkout, source de l'AppImage.
