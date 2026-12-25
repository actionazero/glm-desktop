#!/usr/bin/env bash
# Installation complète de GLM Desktop : application, dépendances, Ollama,
# modèles locaux 4B/gemma4/LFM3, embeddings, voix et configuration par défaut.
#
# Usage :
#   curl -fsSL https://raw.githubusercontent.com/actionazero/glm-desktop/main/scripts/install.sh | bash
#   bash scripts/install.sh --dry-run
set -euo pipefail

REPO="actionazero/glm-desktop"
API="https://api.github.com/repos/$REPO"
RELEASE_BASE="https://github.com/$REPO/releases/download"

VERSION="${GLM_VERSION:-}"
DRY_RUN=0
SKIP_SYSTEM=0
SKIP_APP=0
SKIP_MODELS=0
SKIP_VOICE=0
SKIP_CONFIG=0
CONFIGURE_ONLY=0
FORCE_CONFIG=0
FORCE_APPIMAGE=0
SKIP_AGENT=0
OS=""

MODELS=(
  "gemma4:e2b"
  "lfm3:1.7b"
  "nomic-embed-text:latest"
)
DEFAULT_MODEL="gemma4:e2b"
WHISPER_URL="https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin"
PIPER_BASE="https://huggingface.co/rhasspy/piper-voices/resolve/main/fr/fr_FR/siwis/medium/fr_FR-siwis-medium"

info() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
ok() { printf '\033[1;32m✓\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mAVERTISSEMENT:\033[0m %s\n' "$*" >&2; }
die() { printf '\033[1;31mERREUR:\033[0m %s\n' "$*" >&2; exit 1; }

usage() {
  cat <<'EOF'
Installation GLM Desktop

  --dry-run            montre les actions sans rien installer
  --skip-system        ne pas installer les dépendances système
  --skip-app           ne pas installer GLM Desktop
  --skip-models        ne pas installer les modèles Ollama
  --skip-voice         ne pas installer Whisper/Piper
  --skip-agent         ne pas installer l'agent OpenCode (Flotte)
  --skip-config        ne pas configurer la base de l'application
  --configure-only     configurer seulement une installation existante
  --force-config       réécrire les réglages par défaut (planner 4B, voix)
  --appimage           forcer l'AppImage même sur Arch
  --version <x.y.z>    version de GLM Desktop (défaut : dernière release)
  --help               cette aide

Variables : GLM_VERSION, GLM_USE_SUDO=1 pour préférer sudo à pkexec.
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --dry-run) DRY_RUN=1 ;;
    --skip-system) SKIP_SYSTEM=1 ;;
    --skip-app) SKIP_APP=1 ;;
    --skip-models) SKIP_MODELS=1 ;;
    --skip-voice) SKIP_VOICE=1 ;;
    --skip-agent) SKIP_AGENT=1 ;;
    --skip-config) SKIP_CONFIG=1 ;;
    --configure-only)
      CONFIGURE_ONLY=1
      SKIP_SYSTEM=1
      SKIP_APP=1
      SKIP_MODELS=1
      SKIP_VOICE=1
      ;;
    --force-config) FORCE_CONFIG=1 ;;
    --appimage) FORCE_APPIMAGE=1 ;;
    --version)
      shift
      [ "$#" -gt 0 ] || die "--version attend une version"
      VERSION="$1"
      ;;
    --help|-h) usage; exit 0 ;;
    *) die "option inconnue : $1 (voir --help)" ;;
  esac
  shift
done

if [ "$(id -u)" -eq 0 ]; then
  die "Lance ce script en tant qu'utilisateur normal ; il utilisera pkexec/sudo pour les opérations système."
fi

root() {
  if [ "$DRY_RUN" = 1 ]; then
    printf '    [dry-run root] %s\n' "$*"
    return 0
  fi
  if [ "$(id -u)" -eq 0 ]; then
    "$@"
    return
  fi
  if [ "${GLM_USE_SUDO:-0}" = "1" ] && command -v sudo >/dev/null 2>&1; then
    sudo "$@"
    return
  fi
  if command -v pkexec >/dev/null 2>&1; then
    pkexec "$@"
    return
  fi
  if command -v sudo >/dev/null 2>&1; then
    sudo "$@"
    return
  fi
  die "pkexec et sudo sont absents ; impossible d'installer les paquets système."
}

download() {
  local url="$1" dest="$2"
  if [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] téléchargerait $url"
    return 0
  fi
  curl -fsSL --retry 3 --connect-timeout 20 -o "$dest" "$url"
}

download_optional() {
  local url="$1" dest="$2"
  if [ -s "$dest" ]; then
    info "déjà présent : $dest"
    return 0
  fi
  if [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] téléchargerait $url vers $dest"
    return 0
  fi
  mkdir -p "$(dirname "$dest")"
  curl -fsSL --retry 3 --connect-timeout 20 -o "$dest" "$url"
}

detect_os() {
  [ "$(uname -s)" = "Linux" ] || die "Ce script cible Linux."
  [ "$(uname -m)" = "x86_64" ] || die "L'application publiée est x86_64."
  if command -v pacman >/dev/null 2>&1; then
    OS="arch"
  elif command -v apt-get >/dev/null 2>&1; then
    OS="debian"
  elif command -v dnf >/dev/null 2>&1; then
    OS="fedora"
  else
    OS="other"
  fi
  info "Système détecté : $OS"
  case "$OS" in
    arch|debian|fedora) ;;
    *) warn "Distribution non reconnue : les dépendances système ne seront pas installées automatiquement." ;;
  esac
}

check_glibc() {
  local raw required="2.39" version
  raw="$(ldd --version 2>/dev/null | head -1 || true)"
  version="$(printf '%s\n' "$raw" | grep -oE '[0-9]+\.[0-9]+$' | tail -1 || true)"
  if [ -n "$version" ]; then
    if [ "$(printf '%s\n%s\n' "$version" "$required" | sort -V | head -1)" != "$required" ]; then
      die "GLM Desktop 2.22.24 exige glibc >= $required (détecté : $version). Utilise Arch/BigLinux/Omarchy, ou une distribution récente."
    fi
  fi
}

resolve_version() {
  if [ -n "$VERSION" ]; then
    return
  fi
  VERSION="$(curl -fsSL "$API/releases/latest" 2>/dev/null | sed -n 's/.*"tag_name": *"v\([^"]*\)".*/\1/p' | head -1 || true)"
  if [ -z "$VERSION" ]; then
    VERSION="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest" 2>/dev/null | sed -n 's#.*/v##p' | head -1 || true)"
  fi
  [ -n "$VERSION" ] || die "Impossible de déterminer la dernière release (réseau/GitHub)."
  info "Release GLM Desktop : $VERSION"
}

release_url() {
  printf '%s/v%s/%s' "$RELEASE_BASE" "$VERSION" "$1"
}

verify_sha() {
  local name="$1" file="$2" sums expected
  if [ "$DRY_RUN" = 1 ] || [ ! -f "$file" ]; then
    return 0
  fi
  sums="$(mktemp)"
  if ! curl -fsSL --retry 2 -o "$sums" "$(release_url SHA256SUMS)" 2>/dev/null; then
    warn "SHA256SUMS indisponible ; téléchargement non vérifié."
    rm -f "$sums"
    return 0
  fi
  expected="$(awk -v n="$name" '$2 == n {print $1}' "$sums" | head -1)"
  rm -f "$sums"
  [ -n "$expected" ] || { warn "Aucune empreinte pour $name ; téléchargement non vérifié."; return 0; }
  printf '%s  %s\n' "$expected" "$file" | sha256sum -c - >/dev/null || die "SHA256 invalide pour $name"
  ok "SHA256 vérifié : $name"
}

arch_install_pkg() {
  local pkg="$1"
  if pacman -Q "$pkg" >/dev/null 2>&1; then
    return 0
  fi
  if ! pacman -Si "$pkg" >/dev/null 2>&1; then
    warn "$pkg absent des dépôts officiels (AUR ou dépôt BigLinux ?), ignoré."
    return 0
  fi
  if [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] pacman -S --needed --noconfirm $pkg"
    return 0
  fi
  info "installation du paquet Arch : $pkg"
  root pacman -S --needed --noconfirm "$pkg"
}

install_arch_dependencies() {
  local pkgs=(
    webkit2gtk-4.1 gtk3 libsoup3
    bubblewrap wl-clipboard grim spectacle ydotool wtype slurp
    tesseract poppler xdg-desktop-portal-hyprland xdg-desktop-portal-kde
    whisper-cpp pipewire gnome-keyring uv
    git python curl ca-certificates xdg-utils libnotify fuse2 zstd tar
    ollama ollama-vulkan
  )
  local pkg
  for pkg in "${pkgs[@]}"; do
    arch_install_pkg "$pkg"
  done
  if command -v nvidia-smi >/dev/null 2>&1; then
    arch_install_pkg ollama-cuda
  fi
  if command -v rocminfo >/dev/null 2>&1; then
    arch_install_pkg ollama-rocm
  fi
  if ! command -v wlrctl >/dev/null 2>&1; then
    warn "wlrctl (AUR) absent : le contrôle du pointeur Wayland wlroots/Hyprland restera indisponible."
  fi
  if ! command -v pw-record >/dev/null 2>&1; then
    warn "pw-record absent : installe le paquet pipewire (ou pipewire-tools sur BigLinux) pour la dictée."
  fi
}

apt_install_pkg() {
  local pkg="$1"
  if dpkg -s "$pkg" >/dev/null 2>&1; then
    return 0
  fi
  if ! apt-cache show "$pkg" >/dev/null 2>&1; then
    return 0
  fi
  if [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] apt-get install -y --no-install-recommends $pkg"
    return 0
  fi
  root apt-get install -y --no-install-recommends "$pkg"
}

install_debian_dependencies() {
  local pkgs=(
    libwebkit2gtk-4.1-0 libgtk-3-0 libsoup-3.0-0 libnss3 libgbm1
    libasound2 libasound2t64 libxss1 libxdamage1 libxrandr2 libxcomposite1
    libxfixes3 libxext6 libxi6 libxcursor1 libxinerama1 libatk1.0-0
    libatk-bridge2.0-0 libcups2 libdrm2 libpango-1.0-0 libcairo2
    libgdk-pixbuf-2.0-0 libglib2.0-0 fuse libfuse2 libfuse2t64 zstd tar
    bubblewrap wl-clipboard grim spectacle ydotool wtype slurp
    tesseract-ocr poppler-utils xdg-desktop-portal xdg-desktop-portal-kde
    gnome-keyring libsecret-tools pipewire pipewire-bin pipewire-alsa
    git python3 curl ca-certificates xdg-utils libnotify4
  )
  local pkg
  if [ "$DRY_RUN" = 1 ]; then
    for pkg in "${pkgs[@]}"; do apt_install_pkg "$pkg"; done
    return 0
  fi
  info "apt-get update"
  root apt-get update
  for pkg in "${pkgs[@]}"; do
    apt_install_pkg "$pkg" || warn "paquet Debian/Ubuntu ignoré : $pkg"
  done
}

dnf_install_pkg() {
  local pkg="$1"
  if rpm -q "$pkg" >/dev/null 2>&1; then
    return 0
  fi
  if [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] dnf install -y $pkg"
    return 0
  fi
  if dnf list "$pkg" >/dev/null 2>&1; then
    root dnf install -y "$pkg"
  fi
}

install_fedora_dependencies() {
  local pkgs=(
    webkit2gtk4.1 gtk3 libsoup3 libnss3 libgbm libXss
    alsa-lib xdg-utils libnotify fuse fuse-libs zstd tar
    bubblewrap wl-clipboard grim spectacle ydotool wtype slurp
    tesseract poppler-utils xdg-desktop-portal xdg-desktop-portal-kde
    gnome-keyring pipewire git python3 curl ca-certificates
  )
  local pkg
  for pkg in "${pkgs[@]}"; do
    dnf_install_pkg "$pkg"
  done
}

install_dependencies() {
  [ "$SKIP_SYSTEM" = 1 ] && { info "dépendances système ignorées (--skip-system)"; return; }
  case "$OS" in
    arch) install_arch_dependencies ;;
    debian) install_debian_dependencies ;;
    fedora) install_fedora_dependencies ;;
    *) warn "Aucun gestionnaire de paquets reconnu : installe manuellement gtk3, webkit2gtk-4.1, libsoup3, bubblewrap, ollama, git et python3." ;;
  esac
}

install_ollama() {
  if [ "$SKIP_SYSTEM" = 1 ]; then
    return
  fi
  if ! command -v ollama >/dev/null 2>&1; then
    case "$OS" in
      arch)
        arch_install_pkg ollama
        arch_install_pkg ollama-vulkan
        if command -v nvidia-smi >/dev/null 2>&1; then arch_install_pkg ollama-cuda; fi
        if command -v rocminfo >/dev/null 2>&1; then arch_install_pkg ollama-rocm; fi
        ;;
      debian|fedora|other)
        info "installation d'Ollama avec le script officiel"
        if [ "$DRY_RUN" = 1 ]; then
          info "[dry-run] curl -fsSL https://ollama.com/install.sh | sh (root)"
        else
          root sh -c 'curl -fsSL https://ollama.com/install.sh | sh'
        fi
        ;;
    esac
  fi
  if [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] activation de ollama.service et attente de l'API 11434"
    return 0
  fi
  if command -v systemctl >/dev/null 2>&1; then
    root systemctl enable --now ollama >/dev/null 2>&1 || true
  fi
  if ! curl -fsS http://127.0.0.1:11434/api/tags >/dev/null 2>&1; then
    info "démarrage de ollama serve en arrière-plan"
    nohup ollama serve >/tmp/glm-ollama-install.log 2>&1 &
  fi
  local i
  for i in $(seq 1 30); do
    if curl -fsS http://127.0.0.1:11434/api/tags >/dev/null 2>&1; then
      return 0
    fi
    sleep 1
  done
  warn "Ollama n'a pas répondu sur 127.0.0.1:11434 ; les modèles ne pourront pas être tirés maintenant."
}

install_models() {
  [ "$SKIP_MODELS" = 1 ] && { info "modèles Ollama ignorés (--skip-models)"; return; }
  if [ "$DRY_RUN" = 1 ]; then
    local m
    for m in "${MODELS[@]}"; do info "[dry-run] ollama pull $m"; done
    return 0
  fi
  command -v ollama >/dev/null 2>&1 || { warn "ollama absent : modèles ignorés."; return; }
  local m
  for m in "${MODELS[@]}"; do
    if ollama list 2>/dev/null | awk 'NR > 1 {print $1}' | grep -Fxq "$m"; then
      info "modèle déjà installé : $m"
    else
      info "téléchargement du modèle : $m"
      ollama pull "$m"
    fi
  done
  if ollama list 2>/dev/null | awk 'NR > 1 {print $1}' | grep -Fxq "mmproj-bf16:latest"; then
    warn "mmproj-bf16:latest est un projecteur orphelin non installable depuis le registre ; il est laissé tel quel mais n'est pas requis par l'application."
  fi
}

install_voice() {
  [ "$SKIP_VOICE" = 1 ] && { info "voix ignorée (--skip-voice)"; return; }
  local data="${XDG_DATA_HOME:-$HOME/.local/share}/glm-desktop"
  # Les voix Piper récentes (piper_version 1.5) exigent piper-tts >= 1.3 :
  # le paquet BigLinux piper-tts-bin 1.2.0 plante (« Phonemes must be one
  # codepoint »). On installe la version courante via uv comme la doc.
  local piper_bin=""
  if command -v piper >/dev/null 2>&1; then
    piper_bin="$(command -v piper)"
  elif [ -x "$HOME/.local/bin/piper" ]; then
    piper_bin="$HOME/.local/bin/piper"
  fi
  local piper_version=""
  if [ -n "$piper_bin" ]; then
    piper_version="$("$piper_bin" --version 2>&1 | awk '{print $2; exit}')"
  fi
  if [ -n "$piper_version" ] && [ "$(printf '%s\n' '1.3.0' "$piper_version" | sort -V | head -n1)" = "1.3.0" ]; then
    info "Piper déjà installé : $piper_bin ($piper_version)"
  elif [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] uv tool install piper-tts"
  elif command -v uv >/dev/null 2>&1; then
    if [ -L "$HOME/.local/bin/piper" ] && ! readlink "$HOME/.local/bin/piper" | grep -q 'uv/tools/piper-tts'; then
      rm -f "$HOME/.local/bin/piper"
    fi
    info "installation de Piper courant via uv (voix 1.5 compatible)"
    if ! uv tool install piper-tts; then
      warn "échec de l'installation de piper-tts via uv ; la synthèse vocale restera indisponible."
    fi
  else
    warn "uv introuvable : impossible d'installer piper-tts courant (pacman -S uv)."
  fi
  download_optional "$WHISPER_URL" "$data/models/ggml-base.bin"
  download_optional "${PIPER_BASE}.onnx" "$data/tts/voices/fr_FR-siwis-medium.onnx"
  download_optional "${PIPER_BASE}.onnx.json" "$data/tts/voices/fr_FR-siwis-medium.onnx.json"
}

arch_installed_version() {
  pacman -Q glm-desktop 2>/dev/null | awk '{print $2}' || true
}

install_arch_app() {
  local installed package="$TMP_DIR/glm-desktop-$VERSION-1-x86_64.pkg.tar.zst"
  installed="$(arch_installed_version)"
  if [ -n "$installed" ] && [ "$installed" = "$VERSION-1" ] && [ "$FORCE_APPIMAGE" != 1 ]; then
    info "GLM Desktop $installed est déjà installé."
    return 0
  fi
  info "téléchargement du paquet Arch $VERSION"
  download_optional "$(release_url "glm-desktop-$VERSION-1-x86_64.pkg.tar.zst")" "$package"
  verify_sha "glm-desktop-$VERSION-1-x86_64.pkg.tar.zst" "$package"
  if [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] pkexec pacman -U --noconfirm $package"
    return 0
  fi
  root pacman -U --noconfirm "$package"
}

extract_cli() {
  local package="$TMP_DIR/glm-desktop-$VERSION-1-x86_64.pkg.tar.zst" work="$TMP_DIR/cli"
  download_optional "$(release_url "glm-desktop-$VERSION-1-x86_64.pkg.tar.zst")" "$package"
  verify_sha "glm-desktop-$VERSION-1-x86_64.pkg.tar.zst" "$package"
  if [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] extraction de usr/bin/glm depuis le paquet comme CLI utilisateur"
    return 0
  fi
  mkdir -p "$work" "$HOME/.local/bin"
  tar --zstd -xf "$package" -C "$work" usr/bin/glm 2>/dev/null || {
    warn "Impossible d'extraire le CLI $VERSION ; la configuration de la base sera ignorée."
    return 0
  }
  install -m 755 "$work/usr/bin/glm" "$HOME/.local/bin/glm"
  ok "CLI installé : $HOME/.local/bin/glm"
}

install_appimage_app() {
  local target="$HOME/.local/bin/glm-desktop"
  local image="$TMP_DIR/GLM-Desktop_${VERSION}_amd64.AppImage"
  local asset="GLM-Desktop_${VERSION}_amd64.AppImage"
  info "téléchargement de l'AppImage $VERSION"
  download_optional "$(release_url "$asset")" "$image"
  verify_sha "$asset" "$image"
  if [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] installation de l'AppImage dans $target + entrée de menu"
  else
    mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" \
      "$HOME/.local/share/icons/hicolor/128x128/apps"
    install -m 755 "$image" "$target"
    download_optional "https://raw.githubusercontent.com/$REPO/main/apps/desktop/src-tauri/icons/128x128.png" \
      "$HOME/.local/share/icons/hicolor/128x128/apps/glm-desktop.png"
    cat >"$HOME/.local/share/applications/glm-desktop.desktop" <<EOF
[Desktop Entry]
Name=GLM Desktop
Comment=Assistant IA local, serveur compatible OpenAI et flotte d'agents
Exec=$target %U
Icon=glm-desktop
Terminal=false
Type=Application
Categories=Development;Utility;
StartupWMClass=glm-desktop
EOF
    if command -v update-desktop-database >/dev/null 2>&1; then
      update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
    fi
  fi
  extract_cli
}

install_app() {
  [ "$SKIP_APP" = 1 ] && { info "application ignorée (--skip-app)"; return; }
  if [ "$OS" = "arch" ] && [ "$FORCE_APPIMAGE" != 1 ]; then
    install_arch_app
  else
    install_appimage_app
  fi
}

install_agent() {
  [ "$SKIP_AGENT" = 1 ] && { info "agent OpenCode ignoré (--skip-agent)"; return; }
  if command -v opencode >/dev/null 2>&1 || [ -x "$HOME/.opencode/bin/opencode" ]; then
    info "agent OpenCode déjà installé"
    return 0
  fi
  info "installation de l'agent OpenCode (agent par défaut de la Flotte)"
  if [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] curl -fsSL https://opencode.ai/install | bash"
    return 0
  fi
  if curl -fsSL https://opencode.ai/install | bash; then
    mkdir -p "$HOME/.local/bin"
    if [ -x "$HOME/.opencode/bin/opencode" ]; then
      ln -sf "$HOME/.opencode/bin/opencode" "$HOME/.local/bin/opencode"
      ok "OpenCode installé : $HOME/.local/bin/opencode"
    fi
  else
    warn "Installation d'OpenCode impossible ; la Flotte restera disponible via les autres adaptateurs."
  fi
}

find_cli() {
  if [ -x "$HOME/.local/bin/glm" ]; then
    printf '%s\n' "$HOME/.local/bin/glm"
    return
  fi
  command -v glm 2>/dev/null || true
}

seed_db() {
  local db="$1" cli="$2"
  [ -f "$db" ] || return 0
  command -v python3 >/dev/null 2>&1 || { warn "python3 absent : configuration de la base ignorée."; return 0; }
  if [ "$DRY_RUN" = 1 ]; then
    info "[dry-run] réglages par défaut : planner=$DEFAULT_MODEL, embeddings=nomic-embed-text, voix whisper/piper"
    return 0
  fi
  local data="${XDG_DATA_HOME:-$HOME/.local/share}/glm-desktop"
  GLM_DB="$db" GLM_FORCE="$FORCE_CONFIG" GLM_MODEL="$DEFAULT_MODEL" \
    GLM_WHISPER="$data/models/ggml-base.bin" \
    GLM_PIPER="$data/tts/voices/fr_FR-siwis-medium.onnx" \
    python3 - <<'PY'
import os, sqlite3, time
db = os.environ["GLM_DB"]
force = os.environ.get("GLM_FORCE") == "1"
defaults = {
    "fleet.plannerProvider": "ollama-local",
    "fleet.plannerModel": os.environ["GLM_MODEL"],
    "fleet.plannerDisableThinking": "false",
    "fleet.plannerThinkingMode": "auto",
    "documents.embedProvider": "ollama",
    "documents.embedModel": "nomic-embed-text",
    "voice.sttProvider": "whisper",
    "voice.whisperModel": os.environ["GLM_WHISPER"],
    "voice.piperVoice": os.environ["GLM_PIPER"],
}
con = sqlite3.connect(db)
now = int(time.time() * 1000)
for key, value in defaults.items():
    row = con.execute("SELECT value FROM settings WHERE key = ?", (key,)).fetchone()
    if row is None or force:
        con.execute(
            "INSERT INTO settings(key, value, updated_at) VALUES(?, ?, ?) "
            "ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            (key, value, now),
        )
con.commit()
PY
  ok "base configurée : planner $DEFAULT_MODEL, embeddings nomic, voix Whisper/Piper"
}

configure_app() {
  [ "$SKIP_CONFIG" = 1 ] && { info "configuration ignorée (--skip-config)"; return; }
  local data="${XDG_DATA_HOME:-$HOME/.local/share}/glm-desktop"
  local db="$data/glm.db" cli
  cli="$(find_cli)"
  if [ -z "$cli" ]; then
    warn "CLI glm introuvable : la base sera configurée au premier lancement par l'application."
    return 0
  fi
  if [ ! -f "$db" ]; then
    info "initialisation de la base via le CLI"
    if [ "$DRY_RUN" = 1 ]; then
      info "[dry-run] $cli conversations list"
    else
      "$cli" conversations list >/dev/null 2>&1 || true
    fi
  fi
  seed_db "$db" "$cli"
}

verify() {
  [ "$DRY_RUN" = 1 ] && return
  info "vérification"
  if command -v ollama >/dev/null 2>&1; then
    ollama list | sed -n '1,10p'
  fi
  if command -v glm >/dev/null 2>&1; then
    glm doctor >/tmp/glm-install-doctor.log 2>&1 || true
    sed -n '1,18p' /tmp/glm-install-doctor.log
  fi
  ok "Installation terminée. Lance GLM Desktop depuis le menu, ou avec la commande glm-desktop."
}

TMP_DIR="$(mktemp -d /tmp/glm-install.XXXXXX)"
cleanup() { [ -n "${TMP_DIR:-}" ] && rm -rf "$TMP_DIR"; }
trap cleanup EXIT

detect_os
check_glibc
resolve_version
if [ "$CONFIGURE_ONLY" != 1 ]; then
  install_dependencies
  install_ollama
  install_app
  install_agent
  install_models
  install_voice
fi
configure_app
verify
