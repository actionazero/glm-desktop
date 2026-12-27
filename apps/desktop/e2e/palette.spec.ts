//! Suite E2E de la palette globale Ctrl+K : 12 sources groupées, clavier,
//! récent en premier et navigation, avec le jeu local `?e2e=1`.

import { expect, test, type Page } from "@playwright/test";

async function openSeededApp(page: Page) {
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(() => {
    const e2e = (window as unknown as { __glmE2E?: { seed: () => void } }).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.seed();
  });
  await expect(page.locator(".composer")).toBeVisible();
}

test("Ctrl+K ouvre la palette avec 12 groupes et navigue au clavier", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openSeededApp(page);

  await page.keyboard.press("Control+k");
  const palette = page.locator(".palette");
  await expect(palette).toBeVisible();
  await expect(page.locator("#palette-input")).toBeFocused();
  const groups = page.locator(".palette-group");
  await expect(groups).toHaveCount(12);
  expect(
    await groups.evaluateAll((nodes) => nodes.map((node) => node.getAttribute("data-group"))),
  ).toEqual([
    "actions",
    "sessions",
    "messages",
    "documents",
    "bots",
    "skills",
    "connections",
    "automations",
    "prompts",
    "symbols",
    "git",
    "settings",
  ]);

  // Recherche filtrée : la session correspondante arrive en premier.
  await page.keyboard.type("tarte");
  await expect(page.locator(".palette-item").first()).toContainText("Recette tarte aux pommes");
  const took = Number(await palette.getAttribute("data-took-ms"));
  expect(took).toBeLessThan(100);
  await page.keyboard.press("Enter");

  await expect(page.locator(".palette")).toHaveCount(0);
  await expect(page.locator(".composer")).toBeVisible();
  const active = await page.evaluate(() => {
    const e2e = (
      window as unknown as {
        __glmE2E?: { chat: { getState: () => { activeSessionId: string | null } } };
      }
    ).__glmE2E;
    return e2e?.chat.getState().activeSessionId;
  });
  expect(active).toBe("e2e-session-1");

  // Navigation vers une section de réglages.
  await page.keyboard.press("Control+k");
  await expect(page.locator("#palette-input")).toBeFocused();
  await page.keyboard.type("données");
  await expect(page.locator(".palette-item")).toHaveCount(1);
  await expect(page.locator(".palette-item")).toContainText("Données");
  await page.keyboard.press("Enter");
  await expect(page.locator(".settings-view")).toBeVisible();
  await expect(page.getByTestId("data-doctor")).toBeVisible();

  // Échap ferme la palette sans naviguer.
  await page.keyboard.press("Control+k");
  await expect(page.locator(".palette")).toBeVisible();
  await expect(page.locator("#palette-input")).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("Escape");
  await expect(page.locator(".palette")).toHaveCount(0);
});

test("le mode Essentiel masque les vues étendues et leurs groupes de palette", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openSeededApp(page);
  await page.evaluate(() => {
    const e2e = (
      window as unknown as {
        __glmE2E?: { app: { setState: (state: unknown) => void } };
      }
    ).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.app.setState({ interfaceMode: "essential" });
  });

  await expect(page.locator(".sidebar-nav-item")).toHaveCount(10);
  await expect(page.locator(".sidebar-nav-tier")).toHaveCount(0);
  const nav = page.locator(".sidebar-nav");
  for (const label of ["Botothèque", "Conversation", "Connexions", "Automatisations", "Galerie"]) {
    await expect(nav.getByRole("button", { name: label })).toHaveCount(0);
  }

  await page.keyboard.press("Control+k");
  await expect(page.locator(".palette")).toBeVisible();
  await expect(page.locator(".palette-group")).toHaveCount(7);
  expect(
    await page
      .locator(".palette-group")
      .evaluateAll((nodes) => nodes.map((node) => node.getAttribute("data-group"))),
  ).toEqual(["actions", "sessions", "messages", "documents", "skills", "prompts", "settings"]);
});
