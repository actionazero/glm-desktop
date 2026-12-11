# Décisions techniques

Chaque décision non imposée par le cahier des charges est consignée ici (§17.3).

## D001 — Vite 6 épinglé

Le cahier des charges impose **Vite 6**. Le registre propose des versions plus
récentes ; nous restons sur `vite@^6` + `@vitejs/plugin-react@^4`, combinaison
testée et compatible Node 22+. À réévaluer si Vite 6 n'est plus maintenu.

## D002 — Gestionnaire de paquets : pnpm + workspaces

Monorepo pnpm (`apps/*`, `packages/*`). Avantages : installation rapide, liens
workspace natifs, lockfile unique. `onlyBuiltDependencies: [esbuild]` est déclaré
explicitement (pnpm 10+ bloque les scripts postinstall par défaut).

## D003 — Tokens CSS dans `@glm/ui`, pas de composants partagés pour l'instant

M0 ne partage que les tokens (`@glm/ui/tokens.css`). Les composants du shell
vivent dans `apps/desktop/src/components` pour éviter une couche d'abstraction
prématurée. Ils migreront vers `packages/ui` quand un second consommateur
apparaîtra (M5 : panneau d'administration, docs).

## D004 — i18n maison, sans dépendance

Un dictionnaire typé (`MessageKey`) suffit pour fr/en : ~80 clés, interpolation
simple, aucune dépendance runtime. `react-i18next` sera introduit seulement si
les besoins (pluriels complexes, formats) le justifient.

## D005 — TypeScript 7 (compilateur natif)

Installé par défaut par le registre au moment du build. Le typecheck strict passe
sans configuration particulière. Si un outil de l'écosystème s'avère incompatible,
retour à TypeScript 5.x documenté ici.

## D006 — Identifiant et répertoires

- Identifiant Tauri : `com.glm.desktop`.
- Binaire : `glm-desktop`.
- Données : `~/.local/share/glm-desktop/` (respect de `XDG_DATA_HOME`).
- Préférences UI : `localStorage` (thème, langue, barre latérale) — migrera vers
  la base SQLite quand les réglages seront persistés côté backend (M1).

## D007 — Icônes générées localement

Aucune marque ni asset tiers. L'icône est dessinée par un script (blob dégradé,
yeux, sourire) puis déclinée par `tauri icon`. Les variantes Android/iOS/Windows
sont supprimées : la cible est Linux.

## D008 — `GDK_BACKEND` non imposé

Le backend Wayland est sélectionné seulement si `WAYLAND_DISPLAY` existe et que
l'utilisateur n'a pas fixé `GDK_BACKEND`. On ne casse donc pas une session X11 ou
un choix explicite.

## D009 — M0 sans données factices

Le shell n'affiche ni sessions ni messages inventés : uniquement des états vides
soignés (Dot animé + phrase + CTA). Les vraies données arrivent avec SQLite (M1).
Le composer est honnête : envoyer affiche que le streaming arrive au jalon M1.

## D010 — Rust stable 1.100+

`rust-toolchain.toml` fixe `stable` + `clippy` + `rustfmt`. Le projet compile avec
Rust 1.100 (novembre 2026). `rust-version = 1.77` est le plancher déclaré par le
workspace (minimum Tauri 2).

## D011 — CLI Tauri via pnpm, pas `cargo install tauri-cli`

Le cahier des charges mentionne `cargo tauri dev/build`. Nous utilisons le paquet
`@tauri-apps/cli` (binaire précompilé, installé par pnpm) : mêmes commandes, sans
45 minutes de compilation de `cargo-tauri`. Équivalences :

| Cahier des charges | Ici |
|---|---|
| `cargo tauri dev` | `pnpm tauri dev` |
| `cargo tauri build` | `pnpm tauri build` |

`cargo tauri` reste possible si `cargo install tauri-cli --version "^2"` est fait.

