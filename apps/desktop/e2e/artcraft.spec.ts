//! Suite E2E ArtCraft : détection mock du registre, grille de cartes,
//! ouverture d'une app, pilotage d'une action et vérification de l'artefact.

import { expect, test, type Page } from "@playwright/test";

async function openArtCraftSettings(page: Page) {
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(() => {
    const e2e = (
      window as unknown as {
        __glmE2E?: {
          seed: () => void;
          artcraft?: { apps: Array<{ id: string; status: string }>; artifacts: unknown[]; calls: string[] };
        };
      }
    ).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.seed();
    if (e2e.artcraft) {
      for (const app of e2e.artcraft.apps) {
        if (app.id === "artcraft-studio") app.status = "missing";
      }
    }
  });
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await expect(page.locator(".settings-view")).toBeVisible();
  await page.locator(".settings-nav").getByRole("button", { name: "ArtCraft" }).click();
  await expect(page.getByTestId("artcraft-settings")).toBeVisible();
}

test("détecte, ouvre, pilote une app Craft et vérifie l'artefact remonté", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await openArtCraftSettings(page);

  // Détection mock : les 17 apps installées + carte dédiée Studio non détectée.
  await expect(page.locator(".artcraft-card")).toHaveCount(18);
  await expect(page.getByTestId("artcraft-card-photocraft")).toContainText("PhotoCraft");
  await expect(page.getByTestId("artcraft-card-photocraft")).toContainText("v0.24.6");
  await expect(page.getByTestId("artcraft-card-artcraft-studio")).toContainText("Non détectée");
  await expect(page.getByTestId("artcraft-guide-artcraft-studio")).toHaveCount(0);
  await expect(page.getByTestId("artcraft-card-artcraft-studio").getByRole("link")).toBeVisible();

  // Ouvrir l'application native (mock).
  const card = page.getByTestId("artcraft-card-photocraft");
  await page.getByTestId("artcraft-open-photocraft").click();
  await expect(card.getByRole("button", { name: /Arrêter/ })).toBeVisible();
  await expect(card.locator(".artcraft-badge.is-live")).toContainText("PID");

  // Piloter une action via le MCP officiel (mock) et vérifier l'artefact.
  await page.getByTestId("artcraft-test-photocraft").click();
  await expect(page.getByTestId("artcraft-artifacts")).toContainText("PhotoCraft");
  const artifact = page.getByTestId("artcraft-artifact-photocraft");
  await expect(artifact).toContainText("sample.png");
  await artifact.getByRole("button", { name: "Ouvrir dans l’app" }).click();
  const calls = await page.evaluate(
    () =>
      (
        window as unknown as {
          __glmE2E?: { artcraft?: { calls: string[] } };
        }
      ).__glmE2E?.artcraft?.calls ?? [],
  );
  expect(calls).toContain("test:photocraft");
  expect(calls.some((call) => call.startsWith("artifact:"))).toBe(true);

  // Arrêter l'application.
  await card.getByRole("button", { name: /Arrêter/ }).click();
  await expect(card.getByRole("button", { name: /^Ouvrir$/ })).toBeVisible();
});

test("accueil : rangée ArtCraft et accès aux réglages", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(() => {
    const e2e = (window as unknown as { __glmE2E?: { seed: () => void } }).__glmE2E;
    e2e?.seed();
  });
  const row = page.getByTestId("home-artcraft");
  await expect(row).toBeVisible();
  await expect(row.locator(".home-artcraft-app")).toHaveCount(17);
  await row.getByRole("button", { name: "Configurer" }).click();
  await expect(page.getByTestId("artcraft-settings")).toBeVisible();
});
