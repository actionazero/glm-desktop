//! Suite E2E de la palette globale Ctrl+K : 10 sources groupées, clavier,
//! récent en premier et navigation, avec le jeu local `?e2e=1`.

import { expect, test, type Page } from "@playwright/test";

async function openSeededApp(page: Page) {
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(() => {
    const e2e = (
      window as unknown as { __glmE2E?: { seed: () => void } }
    ).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.seed();
  });
  await expect(page.locator(".composer")).toBeVisible();
}

test("Ctrl+K ouvre la palette avec 10 groupes et navigue au clavier", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openSeededApp(page);

  await page.keyboard.press("Control+k");
  const palette = page.locator(".palette");
  await expect(palette).toBeVisible();
  await expect(page.locator("#palette-input")).toBeFocused();
  const groups = page.locator(".palette-group");
  await expect(groups).toHaveCount(10);
  expect(await groups.evaluateAll((nodes) => nodes.map((node) => node.getAttribute("data-group")))).toEqual([
    "sessions",
    "messages",
    "documents",
    "bots",
    "skills",
    "connections",
    "automations",
    "prompts",
    "artcraft",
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
      window as unknown as { __glmE2E?: { chat: { getState: () => { activeSessionId: string | null } } } }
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
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("Escape");
  await expect(page.locator(".palette")).toHaveCount(0);
});


test("la palette lance une app ArtCraft et ouvre un artefact récent", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openSeededApp(page);
  await page.evaluate(() => {
    const e2e = (
      window as unknown as {
        __glmE2E?: {
          artcraft?: {
            calls: string[];
            artifacts: Array<{
              id: string;
              appId: string;
              action: string;
              path: string;
              sessionId: null;
              createdAt: number;
            }>;
          };
        };
      }
    ).__glmE2E;
    e2e?.artcraft?.artifacts.push({
      id: "art-demo",
      appId: "photocraft",
      action: "doc_save",
      path: "/home/azero/Documents/ArtCraft/GLM-Desktop/photocraft/sample.png",
      sessionId: null,
      createdAt: Date.now(),
    });
  });

  await page.keyboard.press("Control+k");
  await page.locator("#palette-input").fill("sample.png");
  await expect(page.locator(".palette-item").first()).toContainText("sample.png");
  const took = Number(await page.locator(".palette").getAttribute("data-took-ms"));
  expect(took).toBeLessThan(100);
  await page.keyboard.press("Enter");
  await expect(page.locator(".palette")).toHaveCount(0);

  await page.keyboard.press("Control+k");
  await page.locator("#palette-input").fill("PhotoCraft");
  await expect(page.locator(".palette-item").first()).toContainText("PhotoCraft");
  await page.keyboard.press("Enter");
  await expect(page.locator(".palette")).toHaveCount(0);
  const calls = await page.evaluate(
    () =>
      (
        window as unknown as {
          __glmE2E?: { artcraft?: { calls: string[] } };
        }
      ).__glmE2E?.artcraft?.calls ?? [],
  );
  expect(calls).toContain("artifact:art-demo");
  expect(calls).toContain("open:photocraft");
});
