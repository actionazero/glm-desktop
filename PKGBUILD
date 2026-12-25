# Maintainer: GLM Desktop contributors
pkgname=glm-desktop
pkgver=2.22.24
pkgrel=1
pkgdesc="Assistant IA local : chat, serveur compatible OpenAI, flotte d'agents et artefacts"
arch=('x86_64' 'aarch64')
url="https://github.com/actionazero/glm-desktop"
license=('MIT')
depends=('webkit2gtk-4.1' 'gtk3' 'libsoup3')
optdepends=(
  'bubblewrap: sandbox des outils'
  'wl-clipboard: presse-papiers Wayland (captures collées)'
  'grim: captures d''écran (Omarchy/Hyprland, wlroots)'
  'spectacle: captures d''écran (BigLinux/KDE Plasma)'
  'ydotool: Computer Use — clavier/pointeur KDE Plasma/BigLinux'
  'wtype: Computer Use — saisie clavier Wayland (wlroots/Hyprland uniquement)'
  'wlrctl: Computer Use — pointeur Wayland (AUR, wlroots/Hyprland uniquement)'
  'slurp: sélection de zone (Omarchy/Hyprland)'
  'tesseract: OCR de secours des images'
  'poppler: OCR des PDF scannés (pdftoppm)'
  'ollama: modèles locaux'
  'xdg-desktop-portal-hyprland: portail de capture (Omarchy/Hyprland)'
  'xdg-desktop-portal-kde: portail de capture (BigLinux/KDE Plasma)'
  'whisper-cpp: dictée locale'
  'piper: synthèse vocale'
  'pipewire-tools: enregistrement du microphone (pw-record)'
  'gnome-keyring: secret-tool pour les clés et jetons'
)
makedepends=('rust' 'nodejs' 'pnpm' 'base-devel')
conflicts=('glm-desktop-git')
source=()
sha256sums=()

# Ce PKGBUILD s'utilise depuis l'archive du dépôt (voir README) :
#   git clone … && cd glm-desktop && makepkg -si

# Horodatage reproductible ancré sur le commit courant (surchargeable).
if [[ -z "${SOURCE_DATE_EPOCH:-}" ]] && git rev-parse --git-dir >/dev/null 2>&1; then
  export SOURCE_DATE_EPOCH="$(git log -1 --format=%ct)"
fi

build() {
  cd "$startdir"

  export PATH="$HOME/.cargo/bin:$PATH"
  export COREPACK_ENABLE_DOWNLOAD_PROMPT=0
  # Éviter les CFLAGS Arch (-fno-plt) qui cassent l'assembly de `ring` avec LTO.
  unset CFLAGS CXXFLAGS LDFLAGS RUSTFLAGS
  pnpm install --frozen-lockfile
  pnpm tauri build --no-bundle
  cargo build --release -p glm-cli
}

package() {
  install -Dm755 "$startdir/target/release/glm-desktop" \
    "$pkgdir/usr/bin/glm-desktop"
  install -Dm755 "$startdir/target/release/glm" \
    "$pkgdir/usr/bin/glm"

  install -Dm644 "$startdir/packaging/glm-desktop.desktop" \
    "$pkgdir/usr/share/applications/glm-desktop.desktop"
  install -Dm644 "$startdir/apps/desktop/src-tauri/icons/128x128.png" \
    "$pkgdir/usr/share/icons/hicolor/128x128/apps/glm-desktop.png"
  install -Dm644 "$startdir/apps/desktop/src-tauri/icons/32x32.png" \
    "$pkgdir/usr/share/icons/hicolor/32x32/apps/glm-desktop.png"

  install -Dm644 "$startdir/packaging/glm-desktop-server.service" \
    "$pkgdir/usr/lib/systemd/user/glm-desktop-server.service"

  install -Dm644 "$startdir/LICENSE" \
    "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm644 "$startdir/README.md" \
    "$pkgdir/usr/share/doc/$pkgname/README.md"
  install -Dm644 "$startdir/docs/OMARCHY.md" \
    "$pkgdir/usr/share/doc/$pkgname/OMARCHY.md"
  install -Dm644 "$startdir/docs/BIGLINUX.md" \
    "$pkgdir/usr/share/doc/$pkgname/BIGLINUX.md"
}
