# Nix — flake et dérivation

## Utilisation

Depuis un checkout du dépôt :

```bash
nix build .#glm-desktop
./result/bin/glm-desktop
./result/bin/glm --version
```

En flake distant (après publication du tag) :

```bash
nix run github:actionazero/glm-desktop/v2.3.10
```

Comme overlay dans un `flake.nix` personnel :

```nix
{
  inputs.glm-desktop.url = "github:actionazero/glm-desktop/v2.3.10";
  # ...
  nixpkgs.overlays = [ inputs.glm-desktop.overlays.default ];
  environment.systemPackages = [ pkgs.glm-desktop ];
}
```

Développement :

```bash
nix develop github:actionazero/glm-desktop
pnpm install && pnpm tauri dev
```

## État réel de validation

**`nix` n'est pas installé dans l'environnement de cette version.** Le flake et
la dérivation ont uniquement été relus statiquement :

- syntaxe Nix et structure `flake.nix` / `callPackage` ;
- dépendances système Tauri 2 (`gtk3`, `webkitgtk_4_1`, `libsoup_3`) ;
- `cargoLock.lockFile` pointe sur le `Cargo.lock` de la source ;
- `fetchPnpmDeps` + `pnpmConfigHook` avec `pnpm_10` (lockfile 9.0).

Aucun `nix build` n'a été exécuté. Les deux hachages (`src`, `pnpmDeps`) sont
volontairement `lib.fakeHash` : au premier build, Nix affichera les valeurs à
recopier. Après publication du tag :

```bash
nix flake lock
nix build .#glm-desktop
```

Puis remplacer les deux `lib.fakeHash` par les hachages affichés et committer le
`flake.lock` généré. La dérivation construit l'UI avec `pnpm --filter
@glm/desktop build` avant Cargo, puis installe `glm-desktop`, `glm`, le fichier
`.desktop` et les icônes. Les fonctions shell/voix/portail restent dépendantes
des paquets optionnels du système (bubblewrap, piper, etc.), comme pour Arch.
