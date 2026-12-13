{
  description = "GLM Desktop — assistant IA local (Tauri 2 + React)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f (import nixpkgs { inherit system; }));
    in
    {
      packages = forAllSystems (pkgs: {
        default = pkgs.callPackage ./glm-desktop.nix { };
        glm-desktop = pkgs.callPackage ./glm-desktop.nix { };
      });

      overlays.default = final: prev: {
        glm-desktop = final.callPackage ./glm-desktop.nix { };
      };

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            cargo
            rustc
            rustfmt
            clippy
            nodejs_22
            pnpm_10
            pkg-config
            gtk3
            webkitgtk_4_1
            libsoup_3
            openssl
          ];
        };
      });
    };
}
