import { describe, expect, it } from "vitest";
// @ts-expect-error les types Node ne sont pas inclus dans le tsconfig de l'UI
import { readFileSync } from "node:fs";
// @ts-expect-error idem
import { fileURLToPath } from "node:url";

function read(path: string): string {
  return readFileSync(fileURLToPath(new URL(path, import.meta.url)), "utf8");
}

const app = read("../styles/app.css");
const chat = read("../styles/chat.css");
const tokens = read("../../../../packages/ui/src/tokens.css");

describe("Grille d'espacement et layouts", () => {
  it("définit les tokens d'espacement sémantiques", () => {
    expect(tokens).toContain("--space-control: var(--space-2)");
    expect(tokens).toContain("--space-group: var(--space-4)");
    expect(tokens).toContain("--window-gutter: var(--space-3)");
    expect(tokens).toContain("--topbar-padding: var(--space-2)");
    expect(tokens).toContain("--control-size: 32px");
    expect(tokens).toContain("--panel-w: clamp(300px, 30vw, 420px)");
  });

  it("topbar groupée avec séparateurs et marges de fenêtre", () => {
    expect(app).toContain(".topbar-group + .topbar-group");
    expect(app).toContain("border-left: 1px solid var(--separator)");
    expect(app).toContain("padding: var(--topbar-padding) var(--window-gutter)");
    expect(app).toContain(".side-panel-body > .panel-empty");
  });

  it("hero uniforme : trois en ligne ou colonne, jamais 2+1", () => {
    expect(app).toContain("flex-wrap: nowrap");
    expect(app).toContain("@container (max-width: 660px)");
    expect(app).toContain("flex-direction: column");
  });

  it("footer composer respirant et sur une ligne", () => {
    expect(app).toContain("margin: var(--space-2) auto 0");
    expect(app).toContain("padding: var(--space-2) var(--space-3) var(--space-3)");
    expect(app).toContain("text-overflow: ellipsis");
    expect(app).toContain("white-space: nowrap");
  });

  it("panneau droit réductible et adapté aux petits écrans", () => {
    expect(chat).toContain(".settings-view");
    expect(chat).toContain("@container (max-width: 760px)");
    expect(app).toContain("@container (max-width: 360px)");
  });

  it("aucune animation SVG infinie sur les avatars Dot ni le halo (CPU WebKit)", () => {
    // Les animations infinies sur SVG/filter faisaient tourner le WebProcess à
    // ~45 % CPU au repos sur WebKitGTK (gel/crash). Garde-fou de non-régression.
    expect(app).not.toContain("dot-breathe");
    expect(app).not.toContain("dot-blink");
    expect(app).not.toContain("halo-pulse");
    expect(app).not.toContain("dot-talk");
    expect(app).not.toMatch(/\.dot[^}]*\{[^}]*animation:[^;}]*infinite/s);
  });
});
