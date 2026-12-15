# Dérivation Nix de GLM Desktop (2.3.10).
#
# Build reproductible « au mieux » : les dépendances Cargo et pnpm sont
# verrouillées, mais les hachages ci-dessous doivent être renseignés après la
# publication du tag v2.3.10 (`nix build` affiche les hachages attendus).
#
# Ce fichier n'a pas été exécuté : `nix` n'est pas installé dans
# l'environnement de développement de cette version. Voir README.md.

{
  lib,
  stdenv,
  rustPlatform,
  fetchFromGitHub,
  fetchPnpmDeps,
  pnpm_10,
  nodejs_22,
  pnpmConfigHook,
  pkg-config,
  wrapGAppsHook4,
  gtk3,
  webkitgtk_4_1,
  libsoup_3,
  glib,
  gdk-pixbuf,
  cairo,
  pango,
  harfbuzz,
  librsvg,
  at-spi2-atk,
}:

rustPlatform.buildRustPackage rec {
  pname = "glm-desktop";
  version = "2.3.10";

  src = fetchFromGitHub {
    owner = "actionazero";
    repo = "glm-desktop";
    rev = "v${version}";
    # À remplacer par `nix build`/`nix-prefetch-github` après le tag.
    hash = lib.fakeHash;
  };

  cargoLock.lockFile = "${src}/Cargo.lock";

  pnpmDeps = fetchPnpmDeps {
    inherit pname version src;
    pnpm = pnpm_10;
    fetcherVersion = 3;
    # À remplacer par le hachage affiché par `nix build`.
    hash = lib.fakeHash;
  };

  nativeBuildInputs = [
    nodejs_22
    pnpm_10
    pnpmConfigHook
    pkg-config
    wrapGAppsHook4
  ];

  buildInputs = [
    gtk3
    webkitgtk_4_1
    libsoup_3
    glib
    gdk-pixbuf
    cairo
    pango
    harfbuzz
    librsvg
    at-spi2-atk
  ];

  # Tauri exige que le frontend soit déjà construit : on le fait avant Cargo.
  preBuild = ''
    export COREPACK_ENABLE_DOWNLOAD_PROMPT=0
    pnpm --filter @glm/desktop build
  '';

  # On installe les deux binaires du workspace, plus l'intégration bureau.
  dontCargoInstall = true;

  installPhase = ''
    runHook preInstall

    mkdir -p $out/bin
    install -Dm755 target/release/glm-desktop $out/bin/glm-desktop
    install -Dm755 target/release/glm $out/bin/glm

    install -Dm644 packaging/glm-desktop.desktop \
      $out/share/applications/glm-desktop.desktop
    install -Dm644 apps/desktop/src-tauri/icons/128x128.png \
      $out/share/icons/hicolor/128x128/apps/glm-desktop.png
    install -Dm644 apps/desktop/src-tauri/icons/32x32.png \
      $out/share/icons/hicolor/32x32/apps/glm-desktop.png

    runHook postInstall
  '';

  meta = with lib; {
    description = "Assistant IA local : chat, serveur compatible OpenAI et flotte d'agents";
    homepage = "https://github.com/actionazero/glm-desktop";
    license = licenses.mit;
    platforms = platforms.linux;
    mainProgram = "glm-desktop";
  };
}
