//! Suite E2E du témoin de budget du composer.
//!
//! Vérifie dans Chrome réel que la reprise d'exécution est un témoin intégré à
//! la ligne méta du composer (même gabarit que le badge de checkpoint) et non
//! une pilule pleine largeur ajoutée sous le formulaire : hauteur du composer
//! inchangée quand le budget passe d'« en cours » à « épuisé avec bilan ».

import { expect, test, type Page } from "@playwright/test";

const MODE_BASE = {
  sessionId: "e2e-session-0",
  messageId: "e2e-message-1",
  used: 30,
  total: 30,
  mode: "code",
  exhausted: false,
  checkpoint: null,
} as const;

async function setBudget(page: Page, budget: Record<string, unknown>) {
  await page.evaluate(
    (value) => {
      const e2e = (window as unknown as { __glmE2E?: { chat: { setState: (s: unknown) => void } } })
        .__glmE2E;
      if (!e2e) throw new Error("Point d'entrée E2E absent");
      e2e.chat.setState({ budget: value, status: "idle" });
    },
    budget,
  );
}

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

test("le témoin de budget épuisé reste dans la ligne méta du composer", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 680 });
  await openSeededApp(page);

  // Référence : budget en cours, simple témoin.
  await setBudget(page, MODE_BASE);
  const witness = page.locator(".composer-meta .composer-budget");
  await expect(witness).toHaveCount(1);
  const before = await page.evaluate(() => ({
    wrap: document.querySelector(".composer-wrap")!.getBoundingClientRect().height,
    meta: document.querySelector(".composer-meta")!.getBoundingClientRect().height,
  }));

  // Budget épuisé avec bilan : le témoin devient l'action de reprise.
  await setBudget(page, {
    ...MODE_BASE,
    exhausted: true,
    checkpoint: "Bilan et prochaine étape.",
  });
  const action = page.locator(".composer-meta .composer-budget.is-action");
  await expect(action).toHaveCount(1);
  await expect(action).toHaveJSProperty("tagName", "BUTTON");
  // Plus aucune pilule hors du composer.
  await expect(page.locator(".budget-resume")).toHaveCount(0);
  await expect(page.locator(".cta-button.budget-resume")).toHaveCount(0);

  const after = await page.evaluate(() => {
    const wrap = document.querySelector(".composer-wrap")!.getBoundingClientRect();
    const meta = document.querySelector(".composer-meta")!.getBoundingClientRect();
    const button = document
      .querySelector(".composer-budget.is-action")!
      .getBoundingClientRect();
    return {
      wrap: wrap.height,
      meta: meta.height,
      metaBottom: meta.bottom,
      buttonTop: button.top,
      buttonBottom: button.bottom,
      buttonHeight: button.height,
      buttonLeft: button.left,
      buttonRight: button.right,
      overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    };
  });

  // Même ligne méta, zéro hauteur ajoutée au composer.
  expect(after.meta).toBeCloseTo(before.meta, 1);
  expect(after.wrap).toBeLessThanOrEqual(before.wrap + 0.5);
  expect(after.buttonHeight).toBeLessThanOrEqual(20.5);
  expect(after.buttonTop).toBeGreaterThanOrEqual(after.metaBottom - 20.5);
  expect(after.buttonBottom).toBeLessThanOrEqual(after.metaBottom + 0.5);

  // Le témoin reste entièrement dans la largeur du composer, sans débordement.
  const composerWidth = await page.evaluate(
    () => document.querySelector(".composer-wrap")!.getBoundingClientRect().width,
  );
  expect(after.buttonRight - after.buttonLeft).toBeLessThanOrEqual(composerWidth);
  expect(after.overflow).toBeLessThanOrEqual(0);

  // Le libellé complet reste accessible.
  await expect(action).toHaveAttribute("aria-label", /Continuer l'exécution/);

  if (process.env.E2E_CAPTURE === "1") {
    await page.screenshot({ path: "e2e-artifacts/budget-witness.png", fullPage: false });
  }
});

test("le témoin de budget ne déborde pas en fenêtre étroite", async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 640 });
  await openSeededApp(page);
  await setBudget(page, {
    ...MODE_BASE,
    exhausted: true,
    checkpoint: "Bilan et prochaine étape.",
  });

  const action = page.locator(".composer-meta .composer-budget.is-action");
  await expect(action).toHaveCount(1);
  const box = await action.boundingBox();
  expect(box).not.toBeNull();
  // Sous 400 px de conteneur, seul le libellé court reste visible.
  await expect(action.locator(".composer-budget-resume-label")).toBeVisible();
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);
});
