# Nix — flake et dérivation

Le flake est à la racine du dépôt (`flake.nix`, `flake.lock`) ; la dérivation
est dans `packaging/nix/glm-desktop.nix` et reçoit `src = self`, ce qui évite
tout hachage auto-référentiel et rend `nix run github:actionazero/glm-desktop`
fonctionnel. Seul le hachage `pnpmDeps` est fixe.

## Utilisation

Depuis un checkout du dépôt :

```bash
nix build .#glm-desktop
./result/bin/glm-desktop
./result/bin/glm --version
```

En flake distant (tag publié) :

```bash
nix run github:actionazero/glm-desktop/v2.9.1
```

Comme overlay dans un `flake.nix` personnel :

```nix
{
  inputs.glm-desktop.url = "github:actionazero/glm-desktop/v2.9.1";
  # ...
  nixpkgs.overlays = [ inputs.glm-desktop.overlays.default ];
  environment.systemPackages = [ pkgs.glm-desktop ];
}
```

Développement :

```bash
nix develop
# ou dans un checkout classique :
pnpm install && pnpm tauri dev
```

## État réel de validation

- `flake.lock` est généré et versionné (nixpkgs `nixos-unstable`).
- `pnpmDeps` porte le hachage réel
  `sha256-tgWJt+BwY4ZtfQxJmJbf2LEoXkf1rtZjWzumQUYDXeg=`.
- `sqlite`, `gtk3`, `webkitgtk_4_1`, `libsoup_3` et les autres dépendances
  système Tauri 2 sont déclarées dans `buildInputs`.
- `nix build` a été exécuté avec succès pour 2.9.1 : `NIX_EXIT=0`, sortie
  `/nix/store/fzv73zzbrlfsf4jhicch6pjs7ahk5s4x-glm-desktop-2.9.1`,
  `…/bin/glm --version` → `glm 2.9.1`. Le `checkPhase` Nix (204 tests desktop
  + tests des crates, OCR réel avec `tesseract`) a été validé sur la
  dérivation précédente puis désactivé (`doCheck = false`) pour accélérer les
  builds reproductibles ; les tests restent exécutés par `pnpm check` et la CI.
- Le tag `v2.8.0` conserve l’ancien chemin d’installation
  (`target/release/...`) ; la correction `target/<triple>/release` est sur
  `main` depuis 2.9.1 (le flake distant doit cibler `main` ou `v2.9.1`).

La dérivation construit l'UI avec `pnpm --filter @glm/desktop build` avant
Cargo, puis installe `glm-desktop`, `glm`, le fichier `.desktop` et les icônes.
Les fonctions shell/voix/portail restent dépendantes des paquets optionnels du
système (bubblewrap, piper, etc.), comme pour Arch.
