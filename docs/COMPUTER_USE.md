# Computer Use (Wayland)

Computer Use permet à l'agent de capturer l'écran et piloter clavier/souris
sous **Wayland** uniquement. Désactivé par défaut dans
**Réglages → Computer Use**.

## Outils

| Outil | Implémentation | Paramètres |
|---|---|---|
| `screenshot` | `grim` (capture PNG) | `path` optionnel |
| `cursor_move` | `wlrctl pointer move` | `x`, `y` |
| `click` | `wlrctl pointer click` | `button` (`left`/`right`/`middle`) |
| `type_text` | `wtype -- <texte>` | `text` |

Tous les outils sont soumis à la portée d'approbation standard et marqués
`computer` dans la liste noire par défaut (confirmation explicite à chaque
appel, sauf portée « Toujours autoriser (Computer Use) »). Si Computer Use est
désactivé, l'exécution est refusée avec un message explicite.

## Prérequis

- Session Wayland native (`WAYLAND_DISPLAY`) ; X11/XWayland n'est pas pris en
  charge.
- `grim` (capture, déjà requis pour les captures), `wtype` (saisie clavier) et
  `wlrctl` (pointeur). Sur Arch/Omarchy :
  ```bash
  pacman -S --needed grim wtype      # dépôts officiels
  yay -S --needed wlrctl             # AUR (wlrctl n'est pas dans les dépôts officiels)
  ```
  Ces paquets figurent dans les `optdepends` du `PKGBUILD`.

Un binaire absent ou une session X11/XWayland renvoie une erreur claire
indiquant quoi installer, sans tenter d'exécution.

## Sécurité

- Aucune exécution réelle n'est faite dans les tests : seules les commandes
  construites (`build_command`) et les validations d'environnement
  (`environment_error`) sont testées.
- `type_text` passe le texte après `--` pour éviter toute interprétation
  d'options par `wtype`.
- Les captures sont écrites dans `~/.local/share/glm-desktop/screenshots/` par
  défaut via le bac à sable fichiers.
