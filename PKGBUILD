# Maintainer: GLM Desktop contributors
pkgname=glm-desktop
pkgver=0.1.0
pkgrel=1
pkgdesc="Assistant IA local : chat, bots compagnons (Dots) et flotte d'agents supervisée"
arch=('x86_64' 'aarch64')
url="https://github.com/glm-desktop/glm-desktop"
license=('MIT')
depends=('webkit2gtk-4.1' 'gtk3' 'libsoup3')
optdepends=(
  'bubblewrap: sandbox des outils'
  'wl-clipboard: presse-papiers Wayland'
  'grim: captures d''écran'
  'slurp: sélection de zone'
  'tesseract: OCR de secours'
  'ollama: modèles locaux'
  'xdg-desktop-portal-hyprland: portail de capture'
)
makedepends=('rust' 'nodejs' 'pnpm' 'base-devel')
source=()
sha256sums=()

# Ce PKGBUILD se lance depuis l'archive du dépôt (voir README, jalon M6) :
#   git clone … && cd glm-desktop && makepkg -si

build() {
  cd "$startdir"

  export COREPACK_ENABLE_DOWNLOAD_PROMPT=0
  pnpm install --frozen-lockfile
  pnpm tauri build --no-bundle
}

package() {
  install -Dm755 "$startdir/target/release/glm-desktop" \
    "$pkgdir/usr/bin/glm-desktop"
  install -Dm644 "$startdir/packaging/glm-desktop.desktop" \
    "$pkgdir/usr/share/applications/glm-desktop.desktop"
  install -Dm644 "$startdir/apps/desktop/src-tauri/icons/128x128.png" \
    "$pkgdir/usr/share/icons/hicolor/128x128/apps/glm-desktop.png"
  install -Dm644 "$startdir/LICENSE" \
    "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
