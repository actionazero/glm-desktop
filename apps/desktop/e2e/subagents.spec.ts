//! Suite E2E du témoin (rail) des sous-agents : le bandeau flottant doit
//! rester lisible au-dessus de la conversation, sans transparence qui laisse
//! apparaître le texte dessous, et sans pastille coupée par le conteneur.

import { expect, test, type Page } from "@playwright/test";

const VIEWS = [
  {
    id: "sub-1",
    parentSession: "e2e-session-0",
    task: "Mission : construire le frontend des témoins de bots",
    worktree: "/tmp/wt/temoins",
    branch: "glm/temoins",
    profileId: null,
    profileName: null,
    templateId: "dev-senior",
    templateName: "Développeur senior",
    templateIcon: "code",
    budgetUsed: 3,
    budgetTotal: 20,
    budgetExhausted: false,
    tokensIn: 120,
    tokensOut: 30,
    costUsd: 0.01,
    activeTool: null,
    status: "failed",
    reasoning: "",
    output: "",
    logs: [],
    report: "",
    diff: "",
    filesChanged: 0,
    insertions: 0,
    deletions: 0,
    error: "échec",
    createdAt: 1,
    updatedAt: 1,
  },
  {
    id: "sub-2",
    parentSession: "e2e-session-0",
    task: "Mission : vérifier les motifs d'implémentation",
    worktree: "/tmp/wt/verif",
    branch: "glm/verif",
    profileId: null,
    profileName: null,
    templateId: "relecteur-code",
    templateName: "Relecteur de code",
    templateIcon: "eye",
    budgetUsed: 12,
    budgetTotal: 12,
    budgetExhausted: true,
    tokensIn: 300,
    tokensOut: 90,
    costUsd: 0.02,
    activeTool: null,
    status: "done",
    reasoning: "",
    output: "",
    logs: [],
    report: "",
    diff: "",
    filesChanged: 0,
    insertions: 0,
    deletions: 0,
    error: null,
    createdAt: 2,
    updatedAt: 2,
  },
];

async function openSeededApp(page: Page) {
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate((views) => {
    const e2e = (
      window as unknown as {
        __glmE2E?: {
          seed: () => void;
          subagents: { setState: (state: unknown) => void };
        };
      }
    ).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.seed();
    e2e.subagents.setState({ views, error: null });
  }, VIEWS);
  await expect(page.locator(".subagent-rail")).toBeVisible();
}

for (const width of [1024, 720]) {
  test(`le rail des sous-agents reste lisible et sans pastille coupée à ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 680 });
    await openSeededApp(page);

    const report = await page.evaluate(() => {
      const rail = document.querySelector<HTMLElement>(".subagent-rail")!;
      const bar = document.querySelector<HTMLElement>(".subagent-rail-bar")!;
      const chips = document.querySelector<HTMLElement>(".subagent-rail-chips")!;
      const chipEls = Array.from(
        document.querySelectorAll<HTMLElement>(".subagent-chip"),
      );
      const dots = chipEls.map(
        (chip) => chip.querySelector<HTMLElement>(".subagent-dot")!,
      );
      const barStyle = getComputedStyle(bar);
      const rect = (el: Element) => {
        const box = el.getBoundingClientRect();
        return { left: box.left, right: box.right, width: box.width };
      };
      return {
        barBackground: barStyle.backgroundColor,
        barOpacity: barStyle.opacity,
        bar: rect(bar),
        rail: rect(rail),
        chips: rect(chips),
        chipRects: chipEls.map(rect),
        chipOverflow: chips.scrollWidth - chips.clientWidth,
        docOverflow:
          document.documentElement.scrollWidth -
          document.documentElement.clientWidth,
        dotColors: dots.map((dot) => getComputedStyle(dot).backgroundColor),
      };
    });

    // Fond opaque : le texte de la conversation derrière ne doit plus
    // transparaître à travers la capsule (l'ancien opacity 0.86 + glass 0.72
    // laissait « installé » / « non lancé » visibles sous les pastilles).
    expect(report.barOpacity).toBe("1");
    const alphaMatch = report.barBackground.match(
      /^rgba?\(([^)]+)\)$/,
    );
    expect(alphaMatch, `fond inattendu: ${report.barBackground}`).not.toBeNull();
    const parts = alphaMatch![1].split(",").map((part) => part.trim());
    const alpha = parts.length === 4 ? Number(parts[3]) : 1;
    expect(alpha).toBeGreaterThanOrEqual(0.99);

    // Les deux pastilles restent entièrement dans le rail ; aucune n'est
    // coupée au milieu par un overflow caché.
    expect(report.chipRects).toHaveLength(2);
    expect(report.chipOverflow).toBeLessThanOrEqual(1);
    for (const chip of report.chipRects) {
      expect(chip.width).toBeGreaterThan(40);
      expect(chip.left).toBeGreaterThanOrEqual(report.bar.left + 0.5);
      expect(chip.right).toBeLessThanOrEqual(report.bar.right - 0.5);
    }
    expect(report.rail.right).toBeLessThanOrEqual(width + 0.5);
    expect(report.docOverflow).toBeLessThanOrEqual(0);

    // Les témoins de statut ont une couleur distincte : terminé = vert,
    // échec = rouge (avant, « done » gardait le point gris par défaut).
    const rgb = (value: string) =>
      value.match(/\d+/g)!.slice(0, 3).map(Number);
    const failed = rgb(report.dotColors[0]);
    const done = rgb(report.dotColors[1]);
    expect(failed[0]).toBeGreaterThan(failed[1]);
    expect(done[1]).toBeGreaterThan(done[0]);

    // Badge rôle, budget n/N, outils live et coût dans le détail, sans débordement.
    await page.locator(".subagent-chip").first().click();
    await expect(page.locator(".subagent-popover")).toBeVisible();
    await expect(page.locator(".subagent-role-badge")).toContainText(
      "Développeur senior",
    );
    await expect(page.locator(".subagent-metrics")).toContainText("3/20");
    await expect(page.locator(".subagent-metrics")).toContainText("$0.0100");
    await expect(page.locator(".subagent-tools-live")).toContainText(
      "0 outil(s)",
    );
    const popoverOverflow = await page.evaluate(
      () =>
        document.documentElement.scrollWidth -
        document.documentElement.clientWidth,
    );
    expect(popoverOverflow).toBeLessThanOrEqual(0);

    await page.locator(".subagent-chip").nth(1).click();
    await expect(page.locator(".subagent-popover")).toContainText(
      "Budget atteint",
    );
    await expect(page.locator(".subagent-popover")).toContainText("12/12");
  });
}
