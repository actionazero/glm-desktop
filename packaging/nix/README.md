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
nix run github:actionazero/glm-desktop/v2.8.0
```

Comme overlay dans un `flake.nix` personnel :

```nix
{
  inputs.glm-desktop.url = "github:actionazero/glm-desktop/v2.8.0";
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
- `nix build` a été exécuté pour construire le paquet ; le détail de la
  vérification et les limites éventuelles sont consignés dans
  `docs/CHANGELOG.md`.

La dérivation construit l'UI avec `pnpm --filter @glm/desktop build` avant
Cargo, puis installe `glm-desktop`, `glm`, le fichier `.desktop` et les icônes.
Les fonctions shell/voix/portail restent dépendantes des paquets optionnels du
système (bubblewrap, piper, etc.), comme pour Arch.
