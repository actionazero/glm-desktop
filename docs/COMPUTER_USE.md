# Computer Use (Wayland)

Computer Use permet à l'agent de capturer l'écran et piloter clavier/souris
sous **Wayland** uniquement. Désactivé par défaut dans
**Réglages → Computer Use**.

## Outils

| Outil | Omarchy / Hyprland (wlroots) | BigLinux / KDE Plasma (KWin) | Paramètres |
|---|---|---|---|
| `screenshot` | `grim` (capture PNG) | `spectacle -b -n -f -o` (capture PNG) | `path` optionnel |
| `cursor_move` | `wlrctl pointer move` | `ydotool mousemove --absolute` | `x`, `y` |
| `click` | `wlrctl pointer click` | `ydotool click 0xC0/0xC1/0xC2` | `button` (`left`/`right`/`middle`) |
| `type_text` | `wtype -- <texte>` | `ydotool type -f -` (stdin) | `text` |
| `press_key` | `wtype -M/-k/-m` | `ydotool key <code>:1/:0` | `key` (`enter`, `tab`, `ctrl+l`, `ctrl+shift+t`, `f5`…) |

L'outil de capture est choisi automatiquement selon le bureau
(`glm_core::platform::screenshot_tool`) : `spectacle` sous KDE Plasma,
`grim` sinon. KWin n'implémente pas les protocoles wlroots de `wtype` et
`wlrctl` ; GLM Desktop bascule donc sur `ydotool` pour le clavier et le
pointeur sous KDE Plasma.

Tous les outils sont soumis à la portée d'approbation standard et marqués
`computer` dans la liste noire par défaut (confirmation explicite à chaque
appel, sauf portée « Toujours autoriser (Computer Use) »). Si Computer Use est
désactivé, l'exécution est refusée avec un message explicite.

## Prérequis

- Session Wayland native (`WAYLAND_DISPLAY`) ; X11/XWayland n'est pas pris en
  charge.
- **Omarchy / Hyprland (wlroots)** : `grim` (capture), `wtype` (saisie clavier)
  et `wlrctl` (pointeur) :
  ```bash
  pacman -S --needed grim wtype      # dépôts officiels
  yay -S --needed wlrctl             # AUR (wlrctl n'est pas dans les dépôts officiels)
  ```
- **BigLinux / KDE Plasma (KWin)** : `spectacle` pour les captures,
  `xdg-desktop-portal-kde` pour le portail, et `ydotool` pour le clavier/le
  pointeur :
  ```bash
  pacman -S --needed spectacle xdg-desktop-portal-kde ydotool
  # Le paquet ydotool fournit ydotoold et 80-uinput.rules (groupe input).
  sudo usermod -aG input "$USER"
  systemctl --user enable --now ydotool.service
  # Se déconnecter puis se reconnecter pour que le groupe input soit actif.
  ```
  Vérifier ensuite que `/dev/uinput` est accessible (`ls -l /dev/uinput` doit
  montrer le groupe `input`) et que `ydotoold` tourne
  (`systemctl --user status ydotool.service`). `glm doctor` signale les
  binaires `ydotool`/`ydotoold` manquants.
- Ces paquets figurent dans les `optdepends` du `PKGBUILD` (voir aussi
  [BIGLINUX.md](BIGLINUX.md)).

Un binaire absent, un daemon `ydotoold` arrêté, un `/dev/uinput` inaccessible
ou une session X11/XWayland renvoie une erreur claire indiquant quoi
installer ou vérifier, sans tenter d'exécution.

## Sécurité

- Aucune exécution réelle n'est faite dans les tests : seules les commandes
  construites (wlroots et ydotool) et les validations d'environnement sont
  testées.
- `type_text` passe le texte après `--` pour éviter toute interprétation
  d'options par `wtype` ; sous KDE, le texte est transmis sur stdin.
- Les captures sont écrites dans `~/.local/share/glm-desktop/screenshots/` par
  défaut via le bac à sable fichiers.
