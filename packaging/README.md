# Packaging de GLM Desktop 2.22.23

Canaux : **paquet Arch local**, **AppImage** et **préparation Flathub**
(manifeste prêt, non encore soumis à la revue Flathub).

| Canal | Emplacement | État |
|---|---|---|
| Arch local | `PKGBUILD` racine | construit depuis le checkout courant (`source=()`) ; `makepkg` vérifié |
| AppImage | `scripts/build-appimage.sh` | `release/GLM-Desktop_2.22.23_amd64.AppImage` signée et publiée avec chaque release |
| Flathub | `packaging/flathub/` + `scripts/flathub-prepare.sh` | manifeste, AppStream, desktop et sources hors ligne validés ; build Flatpak local vérifié ; soumission à faire avec le compte GitHub |

## Flathub

Voir [`packaging/flathub/README.md`](flathub/README.md). Le manifeste est
régénéré après chaque release par `scripts/flathub-prepare.sh X.Y.Z` (tag Git
et commit épinglés). `cargo-sources.json` et `node-sources.json` fournissent
toutes les dépendances hors ligne ; `pnpm` v12 est apporté par l'archive
native `@pnpm/exe.linux-x64` (ou `linux-arm64`).

Build local de vérification (2.22.23) avec `org.gnome.Platform//51`,
`org.gnome.Sdk//51`, `org.freedesktop.Sdk.Extension.rust-stable//26.08` et
`org.freedesktop.Sdk.Extension.node22//26.08` : sources téléchargées,
compilation Rust/front réussie, bundle installé et application lancée dans le
bac à sable (processus actif après 10 s). `flatpak-builder-lint manifest` et
`builddir` : OK (hors message attendu sur les captures externes non encore
miroitées par Flathub).

Le bac à sable GNOME ne fournit pas les outils hôtes externes (Ollama, git,
whisper, piper, ydotool, etc.) : le chat et les providers réseau fonctionnent,
mais les fonctions qui dépendent de binaires hôtes restent plus complètes avec
le paquet Arch ou l'AppImage.

## PKGBUILD racine et AppImage

Le `PKGBUILD` à la racine du dépôt :

- utilise `source=()` et construit depuis le checkout courant ;
- produit le paquet Arch local `glm-desktop-2.22.23-1-x86_64.pkg.tar.zst` ;
- sert de base à l'AppImage (`scripts/build-appimage.sh`).

`tauri.conf.json` déclare les bundles `deb` et `appimage` ; le paquet Arch est
produit par `makepkg`, pas par Tauri.

## Vérifications réellement effectuées

- `PKGEXT=.pkg.tar.zst makepkg -f --nodeps` construit le paquet Arch local ;
  installation via `pkexec pacman -U` vérifiée pour 2.22.23 : `2.22.23-1`,
  23 fichiers / 0 fichier modifié, base migrée en schéma v36 (`audit_events`).
- `scripts/build-appimage.sh` construit l'AppImage 2.22.23 en une commande
  reproductible : `umask 022`, permissions des icônes normalisées, nettoyage
  des dossiers `appimage`/`appimage_deb` résiduels et
  `APPIMAGE_EXTRACT_AND_RUN=1`, puis bundling Tauri/linuxdeploy. Le script
  installe l'artefact dans `release/GLM-Desktop_2.22.23_amd64.AppImage` ;
  il est signé GPG.
- Build Flatpak hors ligne complet et lancement smoke dans le bac à sable
  (voir ci-dessus).
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (350 tests / 78 fichiers),
  `cargo fmt`, `cargo clippy`, `cargo test --workspace` (692 passés / 24
  ignorés), `cargo test -p glm-desktop --features benchmark benchmark::tests`
  (9 passés), `pnpm build`, `pnpm e2e` (40 tests), `pnpm audit --prod
  --audit-level=high`, `cargo audit` et `cargo deny check` sans vulnérabilité
  bloquante.

## Serveur headless

`packaging/glm-desktop-server.service` est une unité systemd utilisateur pour
`glm serve` (sans interface) ; elle est installée dans
`/usr/lib/systemd/user/` par le paquet Arch. Voir `docs/HEADLESS.md` pour le
jeton, le tunnel SSH et les journaux. `packaging/flathub/cargo-sources.json` a
été régénéré pour les dépendances `age` et `tree-sitter` ajoutées ; relancer
`scripts/flathub-prepare.sh` après création du prochain tag de release.

## Identifiants

- Tauri : `io.github.actionazero.GlmDesktop` (`tauri.conf.json`, lanceur
  `glm-desktop.desktop` du paquet Arch, icônes `glm-desktop`).
- Flatpak : `io.github.actionazero.glm-desktop`, imposé par le linter Flathub
  pour correspondre au dépôt GitHub `actionazero/glm-desktop` (les identifiants
  ci-dessus ne sont pas utilisés dans le manifeste Flatpak).
