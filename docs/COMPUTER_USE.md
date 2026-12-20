# Computer Use (Wayland)

Computer Use permet à l'agent de capturer l'écran et piloter clavier/souris
sous **Wayland** uniquement. Désactivé par défaut dans
**Réglages → Computer Use**.

## Outils

| Outil | Omarchy / Hyprland (wlroots) | BigLinux / KDE Plasma (KWin) | Paramètres |
|---|---|---|---|
| `screenshot` | `grim` (capture PNG) | `spectacle -b -n -f -o` (capture PNG) | `path` optionnel |
| `cursor_move` | `wlrctl pointer move` | non pris en charge (erreur explicite) | `x`, `y` |
| `click` | `wlrctl pointer click` | non pris en charge (erreur explicite) | `button` (`left`/`right`/`middle`) |
| `type_text` | `wtype -- <texte>` | non pris en charge (erreur explicite) | `text` |

L'outil de capture est choisi automatiquement selon le bureau
(`glm_core::platform::screenshot_tool`) : `spectacle` sous KDE Plasma,
`grim` sinon. KWin n'implémente pas les protocoles wlroots de `wtype` et
`wlrctl` ; ces actions renvoient un message clair sous BigLinux/KDE Plasma.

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
- **BigLinux / KDE Plasma (KWin)** : `spectacle` pour les captures
  (`pacman -S --needed spectacle`, déjà présent sur BigLinux) et
  `xdg-desktop-portal-kde` pour le portail ; `wtype` et `wlrctl` ne sont pas
  utilisés.
- Ces paquets figurent dans les `optdepends` du `PKGBUILD` (voir aussi
  [BIGLINUX.md](BIGLINUX.md)).

Un binaire absent, une session X11/XWayland ou une action clavier/pointeur
sous KDE Plasma renvoie une erreur claire indiquant quoi installer, sans
tenter d'exécution.

## Sécurité

- Aucune exécution réelle n'est faite dans les tests : seules les commandes
  construites (`build_command`) et les validations d'environnement
  (`environment_error`) sont testées.
- `type_text` passe le texte après `--` pour éviter toute interprétation
  d'options par `wtype`.
- Les captures sont écrites dans `~/.local/share/glm-desktop/screenshots/` par
  défaut via le bac à sable fichiers.
