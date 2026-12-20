import { describe, expect, it } from "vitest";
// @ts-expect-error les types Node ne sont pas inclus dans le tsconfig de l'UI
import { readFileSync } from "node:fs";
// @ts-expect-error types Node absents du tsconfig UI
import { fileURLToPath } from "node:url";

function read(path: string): string {
  return readFileSync(fileURLToPath(new URL(path, import.meta.url)), "utf8");
}

const app = read("../styles/app.css");
const chat = read("../styles/chat.css");
const settings = read("../styles/settings.css");
const conversation = read("../styles/conversation.css");
const bots = read("../styles/bots.css");
const skills = read("../styles/skills.css");
const mcp = read("../styles/mcp.css");
const tokens = read("../../../../packages/ui/src/tokens.css");

describe("Grille d'espacement et layouts", () => {
  it("définit les tokens d'espacement sémantiques", () => {
    expect(tokens).toContain("--space-control: var(--space-2)");
    expect(tokens).toContain("--space-group: var(--space-4)");
    expect(tokens).toContain("--window-gutter: var(--space-3)");
    expect(tokens).toContain("--topbar-padding: var(--space-2)");
    expect(tokens).toContain("--control-size: 32px");
    expect(tokens).toContain("--panel-w: clamp(340px, 34vw, 560px)");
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

  it("les champs de formulaire (.field) sont stylés dès le boot", () => {
    expect(app).toContain(".field {");
    expect(app).toContain(".field textarea {");
    expect(app).toContain("width: 100%");
    expect(bots).not.toContain(".field {");
  });

  it("le bouton Conversation de la topbar est stylé dès le boot", () => {
    expect(app).toContain(".voice-badge {");
    expect(app).toContain("gap: 6px");
    expect(app).toContain("@keyframes voice-pulse");
    expect(conversation).not.toContain(".voice-badge {");
  });

  it("la vue Compétences possède son propre layout défilant dès son chunk", () => {
    const skillsView = skills.match(/\.skills-view\s*\{[^}]*\}/)?.[0] ?? "";
    expect(skillsView).toContain("flex: 1");
    expect(skillsView).toContain("min-height: 0");
    expect(skillsView).toContain("overflow-y: auto");
    expect(skills).toContain(".skills-column");
    expect(skills).toContain(".skills-header");
    expect(mcp).not.toContain(".skills-view");
  });

  it("la navigation latérale affiche toutes les sections dans la fenêtre par défaut", () => {
    const nav = app.match(/\.sidebar-nav\s*\{[^}]*\}/)?.[0] ?? "";
    expect(nav).not.toContain("max-height: 40%");
    expect(nav).toContain("flex: 0 1 auto");
    expect(nav).toContain("min-height: 0");
    expect(app).not.toContain("@media (min-height: 900px)");
    expect(app).toMatch(/\.sidebar-sessions\s*\{[^}]*min-height: 120px;/s);
  });

  it("le composer est un rectangle aux angles légèrement arrondis avec bouton centré", () => {
    const composer = app.match(/\.composer\s*\{[^}]*\}/)?.[0] ?? "";
    expect(composer).toContain("border-radius: var(--radius-m)");
    expect(composer).toContain("border: 1px solid rgba(255, 255, 255, 0.16)");
    const send = app.match(/\.composer-send\s*\{[^}]*\}/)?.[0] ?? "";
    expect(send).toContain("margin: 0 2px 2px 0");
  });

  it("le fond de modale reste cliquable dans un conteneur pointer-events none", () => {
    const backdrop = app.match(/\.modal-backdrop\s*\{[^}]*\}/)?.[0] ?? "";
    expect(backdrop).toContain("pointer-events: auto");
    expect(backdrop).toContain("z-index: 80");
  });

  it("panneau droit réductible et adapté aux petits écrans", () => {
    expect(settings).toContain(".settings-view");
    expect(settings).toContain("@container (max-width: 760px)");
    expect(app).toContain("@container (max-width: 360px)");
  });

  it("aucune animation CSS infinie dans le chat (gel WebKitGTK au streaming)", () => {
    // Les animations infinies (pulsation sous-agent, caret, shimmer) forçaient
    // un repaint continu de WebKitGTK pendant le streaming et figeaient l'app.
    expect(chat).not.toContain("subagent-pulse");
    expect(chat).not.toContain("caret-pulse");
    expect(chat).not.toContain("shimmer");
    expect(chat).not.toMatch(/\.stream-caret\s*\{[^}]*animation:/s);
    expect(chat).not.toMatch(/\.stream-skeleton span\s*\{[^}]*animation:/s);
    expect(chat).not.toMatch(/\.skeleton-line\s*\{[^}]*animation:/s);
    expect(chat).not.toMatch(/\.subagent-dot\.is-running\s*\{[^}]*animation:/s);
  });

  it("les avatars parlent sans zoom actif, par transitions, jamais par animation SVG interne", () => {
    // Les animations infinies sur SVG/filter faisaient tourner le WebProcess à
    // ~45 % CPU au repos sur WebKitGTK (gel/crash). Le clignement, la parole
    // et les états passent par des transitions déclenchées par l'ordonnanceur
    // JS (classes body.dots-*), jamais par les groupes SVG. Aucun zoom
    // avant/arrière : ni au repos, ni sur les états actifs.
    expect(app).not.toContain("dots-inhale");
    expect(app).not.toMatch(/\.dot--idle[^{]*\{[^}]*transform:/s);
    expect(app).toMatch(/body\.dots-blink \.dot-eyes\s*\{[^}]*opacity:/s);
    expect(app).toMatch(/body\.dots-talk \.dot--speaking \.dot-mouth\s*\{[^}]*transform:/s);
    expect(app).toMatch(/body\.dots-tick \.dot--thinking\s*\{[^}]*transform:/s);
    expect(app).toMatch(/body\.dots-tick \.dot--speaking\s*\{[^}]*transform:/s);
    expect(app).not.toMatch(/body\.dots-tick \.dot--(?:thinking|speaking)\s*\{[^}]*scale\(/s);
    expect(app).not.toMatch(/\.dot[^{]*\{[^}]*animation:[^;}]*infinite/s);
    expect(app).not.toMatch(
      /\.dot-(?:body-group|eyes|mouth|eye|stage-halo)[^{]*\{[^}]*animation:/s,
    );
    expect(app).not.toContain("halo-pulse");
  });
});
