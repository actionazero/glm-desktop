# Design system — Graphite Aurora

Le design est imposé par le cahier des charges (§14) et les tokens font foi.
Ils vivent dans **`packages/ui/src/tokens.css`** ; aucun composant ne code une
couleur, un rayon ou une durée en dur.

## Palette

| Rôle | Dark (défaut) | Light | OLED |
|---|---|---|---|
| Fond 0 | `#07090C` | `#FFFFFF` | `#000000` |
| Fond 1 | `#0B0F14` | `#F6F8FA` | `#050505` |
| Fond 2 | `#10161D` | `#EEF2F6` | `#0A0A0A` |
| Fond 3 | `#161D26` | `#E6ECF2` | `#101010` |
| Texte 1 | `#E8EEF4` | `#0F172A` | inchangé |
| Texte 2 | `#9AA7B4` | `#475569` | inchangé |
| Texte 3 | `#5D6B7A` | `#94A3B8` | inchangé |

Accent `#7C6BFF`, secondaire `#34D3C8`, gradient 135°.
Statuts : succès `#3DDC97`, avertissement `#FFC857`, danger `#FF6B6B`.

## Typographie

- **Inter Variable** (UI, 400–700), **JetBrains Mono** (code), embarquées via
  `@fontsource` : zéro dépendance système.
- Échelle : 12 / 13 / 14 / 16 / 20 / 24 / 32 px, interligne 1,6, `-0.01em` sur
  les titres. Corps de chat : 15–16 px.

## Rayons, ombres, verre

- Rayons : 6 (inputs), 10 (boutons), 14 (cartes/bulles), 20 (panneaux/modals),
  999 (pills).
- Ombres douces à deux niveaux (`--shadow-1`, `--shadow-2`).
- Verre : `backdrop-filter: blur(20px) saturate(140%)` + `rgba(11,15,20,.72)`
  sur topbar, palette de commandes, modals.

## Layout

| Zone | Taille |
|---|---|
| Barre latérale | 272 px, repliable à 64 px |
| Topbar | 48 px |
| Colonne de chat | max 760 px, centrée |
| Panneau droit | 420 px (artifacts / flotte) |
| Composer | 56 → 240 px, auto-size |

## Mouvement

120 / 160 / 240 ms, courbe `cubic-bezier(.2,0,0,1)`. Caret de stream 1 px pulsé,
skeleton shimmer, slide-in panneau 240 ms. **`prefers-reduced-motion` est respecté
globalement** (media query dans `global.css`).

## Accessibilité

- Contraste AA minimum, focus visible 2 px accent.
- Navigation clavier complète ; `aria-live` sur le flux de streaming (M1).
- États vides : le Dot animé + une phrase + un CTA, jamais de zone blanche morte.

## Avatars Dots

Générés procéduralement depuis un seed (FNV-1a → PRNG xorshift32) :
contour organique (10 points), palette 2 couleurs, yeux, accessoire, taches.
Même seed = même Dot. États : `idle` (clignement 5 s, sans zoom),
`thinking` (léger déplacement), `speaking` (bouche animée pendant le travail de
l'agent, sans zoom), `happy`, `error`.
Implémentation : `apps/desktop/src/lib/dot.ts` + `components/DotAvatar.tsx`.
