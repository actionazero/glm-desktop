# Intégration BigLinux / KDE Plasma

GLM Desktop fonctionne sur BigLinux (base Arch/Manjaro, KDE Plasma 6 Wayland)
avec les mêmes paquets Arch. Cette page décrit les différences avec
l'intégration Omarchy / Hyprland (voir aussi [OMARCHY.md](OMARCHY.md)).

## Affichage et fenêtre

- **Wayland natif** : Tauri 2 utilise WebKitGTK nativement sous Wayland. Au
  démarrage, `GDK_BACKEND=wayland` est posé uniquement si `WAYLAND_DISPLAY` est
  présent et que l'utilisateur n'a pas déjà fixé `GDK_BACKEND`. En session
  X11, rien n'est forcé.
- **Décorations et icône** : la fenêtre utilise les décorations KWin (Breeze)
  et l'identifiant Wayland `glm-desktop` correspond au `.desktop`
  (`StartupWMClass=glm-desktop`), donc l'icône et le nom « GLM Desktop »
  s'affichent correctement dans la barre des tâches et Alt+Tab.
- **Écran noir ou blanc avec NVIDIA** : si WebKitGTK pose problème sur une
  session KDE Wayland avec pilote NVIDIA, lancer avec le rendu DMA-BUF
  désactivé (à placer dans `~/.config/environment.d/glm-desktop.conf` pour le
  rendre permanent) :

  ```ini
  WEBKIT_DISABLE_DMABUF_RENDERER=1
  ```

## Règle de fenêtre KWin

Hyprland utilise `windowrulev2` (voir [OMARCHY.md](OMARCHY.md)) ; sous KDE
Plasma, utiliser une **règle de fenêtre KWin** :

1. Ouvrir **Paramètres système → Gestion des fenêtres → Règles de fenêtre**.
2. **Nouvelle règle** : Description `GLM Desktop`, classe de fenêtre
   (`wmclass` / `app_id`) `glm-desktop`.
3. Ajouter les propriétés souhaitées : **Taille** `1280 × 840`, **Position**
   centrée à l'écran, éventuellement **Opacité** `96 %` ou « garder au-dessus »
   selon l'usage.
4. Appliquer, puis quitter et relancer GLM Desktop.

GLM Desktop ne modifie jamais la configuration KWin tout seul.

## Raccourci global

Dans **Paramètres système → Clavier → Raccourcis**, section **Personnalisés**,
ajouter une commande :

| Nom | Commande | Raccourci suggéré |
|---|---|---|
| GLM Desktop | `glm-desktop` | `Meta+G` |

Équivalent de `bind = SUPER, G, exec, glm-desktop` sous Hyprland.

## Notifications, presse-papiers et audio

- **Notifications** : `notify-send` passe par le service de notifications de
  Plasma ; les notifications proactives des Dots restent **opt-in**.
- **Presse-papiers** : `wl-clipboard` (`wl-paste`, `wl-copy`) fonctionne sous
  KWin Wayland (collage d'images, etc.).
- **Audio** : PipeWire. L'enregistrement micro (`pw-record`, paquet
  `pipewire-audio` sur Arch/BigLinux) et la lecture Piper fonctionnent comme
  sous Omarchy.

## Captures d'écran et Computer Use

KWin n'implémente pas les protocoles wlroots utilisés par Omarchy
(`wlr-screencopy` de `grim`, `virtual-keyboard` de `wtype`, extensions
`wlrctl`). GLM Desktop adapte donc automatiquement son comportement :

| Fonction | Omarchy / Hyprland | BigLinux / KDE Plasma |
|---|---|---|
| Capture d'écran (`screenshot`) | `grim` | `spectacle -b -n -f -o <fichier>` |
| Portail de capture | `xdg-desktop-portal-hyprland` | `xdg-desktop-portal-kde` (déjà présent sur BigLinux) |
| `type_text` | `wtype` | `ydotool type -f -` (stdin) |
| `press_key` | `wtype -M/-k/-m` | `ydotool key <code>:1/:0` |
| `cursor_move`, `click` | `wlrctl` | `ydotool mousemove` / `ydotool click` |

Les captures Computer Use passent par **Spectacle** ; le clavier et le pointeur
passent par **ydotool** sous KDE Plasma. KWin ne fournit pas les protocoles
wlroots de `wtype`/`wlrctl`, d'où ce basculement automatique. `glm doctor`
vérifie l'outil de capture (`spectacle` sous KDE, `grim` ailleurs) et les
binaires d'entrée (`ydotool`/`ydotoold` sous KDE, `wtype`/`wlrctl` ailleurs).

`ydotool` a besoin du démon `ydotoold` et d'un accès à `/dev/uinput` :

```bash
sudo pacman -S --needed ydotool
# Le paquet fournit /usr/lib/udev/rules.d/80-uinput.rules (groupe input).
sudo usermod -aG input "$USER"
systemctl --user enable --now ydotool.service
# Se déconnecter puis se reconnecter pour appliquer le groupe input.
```

Vérifier ensuite `ls -l /dev/uinput` (groupe `input`) et
`systemctl --user status ydotool.service`. Sans cet accès, Computer Use
renvoie une erreur explicite et ne tente aucune injection.

Paquets utiles :

```bash
sudo pacman -S --needed spectacle xdg-desktop-portal-kde wl-clipboard \
  tesseract poppler ydotool
```

## Voix et dictée

- **Dictée** : `whisper-cpp` fournit `whisper-cli` ; renseigner le modèle
  `ggml` dans **Réglages → Voix** (ou `GLM_WHISPER_MODEL=/chemin/ggml-base.bin`).
  `Superwhisper` est propre à Omarchy ; sur BigLinux, utiliser
  `whisper-cli` + `pw-record` ou une commande STT personnalisée.
- **Synthèse Piper** : `uv tool install piper-tts` installe un `piper`
  compatible dans `~/.local/bin/piper` (le paquet Arch `piper` est un
  utilitaire de souris gaming ; `piper-tts-bin` 1.2.0 de BigLinux est trop
  ancien pour les voix Piper 1.5 : « Phonemes must be one codepoint »).
  Placer une voix `.onnx` + `.onnx.json` dans
  `~/.local/share/glm-desktop/tts/voices/` ou renseigner
  `GLM_PIPER_VOICE=/chemin/voix.onnx`.

## Secret Service (clés API)

BigLinux/KDE fournit KWallet (`ksecretd`) comme Secret Service, tandis que
`gnome-keyring` fournit aussi `org.freedesktop.secrets`. Les deux ne doivent
pas se disputer le nom D-Bus : sinon les clés enregistrées dans l'un
n'apparaissent plus dans l'autre (par exemple « OpenRouter (clé absente) »).
Garder **un seul** fournisseur actif et y stocker toutes les clés
(`service=glm-desktop`, `account=<provider>` et
`account=signing/updater-key`) ; après un changement de fournisseur,
revérifier avec :

```bash
secret-tool search --all service glm-desktop
```

## Service Ollama

Le service système `ollama.service` tourne sous l'utilisateur `ollama` et ne
peut pas lire `/home/<utilisateur>` (permissions 700). Sur un poste BigLinux
mono-utilisateur, préférer un service **utilisateur** :

```ini
# ~/.config/systemd/user/ollama.service
[Unit]
Description=Ollama Service (utilisateur)
After=network-online.target

[Service]
ExecStart=/usr/bin/ollama serve
Environment="OLLAMA_HOST=127.0.0.1:11434"
Restart=always
RestartSec=3

[Install]
WantedBy=default.target
```

```bash
systemctl --user daemon-reload
systemctl --user enable --now ollama.service
```

## Mises à jour

L'updater intégré vérifie la signature Minisign puis installe le paquet via
`pkexec pacman -U`. La détection de l'agent polkit reconnaît
`polkit-kde-authentication-agent-1` (KDE Plasma) comme `hyprpolkitagent`
(Omarchy/Quickshell).

## Installation et diagnostic

```bash
makepkg -f --nodeps
pkexec pacman -U glm-desktop-2.22.17-1-x86_64.pkg.tar.zst
glm --version
glm doctor       # Système : BigLinux · Wayland (KDE Plasma), captures via Spectacle
```
