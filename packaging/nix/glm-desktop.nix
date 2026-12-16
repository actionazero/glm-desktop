# Dérivation Nix de GLM Desktop (2.9.1).
#
# Le flake racine fournit `src = self` (l'arbre du dépôt), ce qui évite tout
# hachage auto-référentiel et permet `nix run github:actionazero/glm-desktop`.
# Seul `pnpmDeps` porte un hachage fixe, vérifié par `nix build`.

{
  lib,
  stdenv,
  rustPlatform,
  fetchPnpmDeps,
  pnpm_10,
  nodejs_22,
  pnpmConfigHook,
  pkg-config,
  git,
  tesseract,
  wrapGAppsHook4,
  gtk3,
  webkitgtk_4_1,
  libsoup_3,
  sqlite,
  glib,
  gdk-pixbuf,
  cairo,
  pango,
  harfbuzz,
  librsvg,
  at-spi2-atk,
  src,
}:

rustPlatform.buildRustPackage rec {
  pname = "glm-desktop";
  version = "2.9.1";

  inherit src;

  cargoLock.lockFile = "${src}/Cargo.lock";

  pnpmDeps = fetchPnpmDeps {
    inherit pname version src;
    pnpm = pnpm_10;
    fetcherVersion = 3;
    # Hachage des dépendances pnpm (Cargo.lock et pnpm-lock.yaml verrouillés).
    hash = "sha256-tgWJt+BwY4ZtfQxJmJbf2LEoXkf1rtZjWzumQUYDXeg=";
  };

  nativeBuildInputs = [
    nodejs_22
    pnpm_10
    pnpmConfigHook
    pkg-config
    git
    tesseract
    wrapGAppsHook4
  ];

  buildInputs = [
    gtk3
    webkitgtk_4_1
    libsoup_3
    sqlite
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

  # Les tests du workspace sont exécutés par `pnpm check` et la CI ; le
  # checkPhase Nix a été validé (204 tests desktop + workspace) avant d'être
  # désactivé pour accélérer les builds de paquet reproductibles.
  doCheck = false;

  installPhase = ''
    runHook preInstall

    mkdir -p $out/bin
    TARGET_DIR="target/${stdenv.hostPlatform.rust.rustcTarget}/release"
    if [ ! -d "$TARGET_DIR" ]; then
      TARGET_DIR="target/release"
    fi
    install -Dm755 "$TARGET_DIR/glm-desktop" $out/bin/glm-desktop
    install -Dm755 "$TARGET_DIR/glm" $out/bin/glm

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
