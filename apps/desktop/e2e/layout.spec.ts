//! Suite E2E de mise en page : Chrome réel, jamais jsdom.
//!
//! Quatre résolutions de référence vérifient la sidebar (sessions + 15 vues),
//! l'absence de débordement horizontal, les onglets du panneau et la pill
//! modèle. Les captures d'échec sont archivées dans `e2e-artifacts/`.

import { expect, test, type Page } from "@playwright/test";

const RESOLUTIONS = [
  { width: 1024, height: 680 },
  { width: 1024, height: 768 },
  { width: 1366, height: 768 },
  { width: 1920, height: 1080 },
] as const;

const MODEL = "deepseek-ai/deepseek-v4.1-flash-1017";

const NAV_VIEWS = [
  "Botothèque",
  "Conversation",
  "MCP",
  "Compétences",
  "Connexions",
  "Studio",
  "Missions",
  "Flotte",
  "Automatisations",
  "Documents",
  "Galerie",
  "Coûts",
  "Réglages",
] as const;

const NAV_MODALS = ["Mémoire", "Doctor"] as const;

async function openSeededApp(page: Page) {
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(() => {
    const e2e = (
      window as unknown as {
        __glmE2E?: { seed: () => void };
      }
    ).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.seed();
  });
  await expect(page.locator(".session-button")).toHaveCount(18);
}

async function expectNoHorizontalOverflow(page: Page) {
  const overflow = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    clientWidth: document.documentElement.clientWidth,
    bodyScrollWidth: document.body.scrollWidth,
    bodyClientWidth: document.body.clientWidth,
  }));
  expect(overflow.scrollWidth).toBeLessThanOrEqual(overflow.clientWidth);
  expect(overflow.bodyScrollWidth).toBeLessThanOrEqual(overflow.bodyClientWidth);
}

for (const resolution of RESOLUTIONS) {
  test(`layout ${resolution.width}×${resolution.height}`, async ({ page }) => {
    await page.setViewportSize(resolution);
    await openSeededApp(page);

    // 1. La zone des sessions reste visible et ne peut pas être écrasée.
    const sessions = page.locator(".sidebar-sessions");
    await expect(sessions).toBeVisible();
    const sessionsBox = await sessions.boundingBox();
    expect(sessionsBox, "zone sessions absente").not.toBeNull();
    expect(sessionsBox!.height).toBeGreaterThanOrEqual(96);
    await expect(page.locator(".session-button").first()).toBeVisible();
    await expect(page.locator(".sidebar-empty")).toHaveCount(0);

    // 2. Les 15 vues sont présentes, atteignables et non rognées.
    const nav = page.locator(".sidebar-nav");
    await expect(nav).toBeVisible();
    const navItems = nav.locator(".sidebar-nav-item");
    await expect(navItems).toHaveCount(15);
    expect(await navItems.allInnerTexts()).toEqual([
      "Botothèque",
      "Mémoire",
      "Conversation",
      "MCP",
      "Compétences",
      "Connexions",
      "Studio",
      "Missions",
      "Flotte",
      "Automatisations",
      "Documents",
      "Galerie",
      "Coûts",
      "Doctor",
      "Réglages",
    ]);

    for (const label of NAV_VIEWS) {
      const item = nav.getByRole("button", { name: label });
      await expect(item).toHaveCount(1);
      await item.scrollIntoViewIfNeeded();
      const box = await item.boundingBox();
      expect(box, `entrée ${label} absente`).not.toBeNull();
      expect(box!.y).toBeGreaterThanOrEqual(0);
      expect(box!.y + box!.height).toBeLessThanOrEqual(resolution.height + 0.5);
      expect(box!.height).toBeGreaterThan(0);
      await item.click();
      await expect(item).toHaveAttribute("aria-current", "page");
      await expect(page.locator(".view-loading")).toHaveCount(0);
      await expectNoHorizontalOverflow(page);
    }

    for (const label of NAV_MODALS) {
      const item = nav.getByRole("button", { name: label });
      await item.scrollIntoViewIfNeeded();
      const box = await item.boundingBox();
      expect(box).not.toBeNull();
      expect(box!.y).toBeGreaterThanOrEqual(0);
      expect(box!.y + box!.height).toBeLessThanOrEqual(resolution.height + 0.5);
      await item.click();
      await expect(page.locator('[role="dialog"]')).toBeVisible();
      await expect(item).toHaveClass(/is-active/);
      await page.keyboard.press("Escape");
      await expect(page.locator('[role="dialog"]')).toHaveCount(0);
    }

    // 3. La pill modèle affiche le nom complet aux largeurs usuelles.
    const pill = page.locator(".model-pill");
    await expect(pill).toBeVisible();
    await expect(pill).toHaveAttribute("title", new RegExp(MODEL));
    await expect(pill.locator(".pill-name")).toHaveText(MODEL);
    await expectNoHorizontalOverflow(page);

    // 4. Le panneau s'ouvre, ses quatre onglets gardent une largeur visible.
    await page.locator(".topbar").getByRole("button", { name: "Panneau" }).click();
    const panel = page.locator(".side-panel");
    await expect(panel).toBeVisible();
    const tabs = panel.getByRole("tab");
    await expect(tabs).toHaveCount(4);
    for (const tab of await tabs.all()) {
      const tabBox = await tab.boundingBox();
      expect(tabBox).not.toBeNull();
      expect(tabBox!.width).toBeGreaterThan(0);
      expect(tabBox!.height).toBeGreaterThan(0);
    }
    const labels = panel.locator(".panel-tab-label");
    await expect(labels).toHaveCount(4);
    for (const label of await labels.all()) {
      const labelBox = await label.boundingBox();
      expect(labelBox).not.toBeNull();
      expect(labelBox!.width).toBeGreaterThan(0);
    }
    await expectNoHorizontalOverflow(page);

    // Capture de référence pour l'archive, uniquement si demandée.
    if (process.env.E2E_CAPTURE === "1") {
      await page.screenshot({
        path: `e2e-artifacts/layout-${resolution.width}x${resolution.height}.png`,
        fullPage: false,
      });
    }
  });
}
