//! Suite E2E des liens externes dans le chat : le clic doit appeler
//! l'ouverture navigateur (mock local `window.open` en aperçu) sans naviguer
//! la WebView ni bloquer l'interface.

import { expect, test, type Page } from "@playwright/test";

async function openSeededApp(page: Page) {
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(() => {
    const e2e = (window as unknown as { __glmE2E?: { seed: () => void } }).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.seed();
    const opened: string[] = [];
    (window as unknown as { __openedLinks: string[] }).__openedLinks = opened;
    window.open = ((url?: string | URL) => {
      opened.push(String(url));
      return {} as Window;
    }) as typeof window.open;
    const chat = (
      window as unknown as {
        __glmE2E: { chat: { setState: (state: unknown) => void } };
      }
    ).__glmE2E.chat;
    chat.setState({
      status: "idle",
      stream: null,
      error: null,
      messages: [
        {
          id: "e2e-link-1",
          sessionId: "e2e-session-0",
          role: "user",
          content: "Donne-moi le lien.",
          reasoning: null,
          model: null,
          tokensIn: null,
          tokensOut: null,
          createdAt: Date.now() - 2000,
          seq: 1,
        },
        {
          id: "e2e-link-2",
          sessionId: "e2e-session-0",
          role: "assistant",
          content:
            "Voici mes données https://actionazero.blogspot.com/2026/12/glm-desktop-290-sauvegarder-restaurer.html\n\nEt [un lien Markdown](https://example.com/docs).",
          reasoning: null,
          model: "deepseek-ai/deepseek-v4.1-flash-1017",
          tokensIn: 10,
          tokensOut: 20,
          createdAt: Date.now() - 1000,
          seq: 2,
        },
      ],
    });
  });
  await expect(page.locator(".message--assistant .markdown a")).toHaveCount(2);
}

test("les liens du chat s'ouvrent au clic sans naviguer la WebView", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openSeededApp(page);
  const links = page.locator(".message--assistant .markdown a");
  const first = links.nth(0);
  await expect(first).toHaveAttribute(
    "href",
    "https://actionazero.blogspot.com/2026/12/glm-desktop-290-sauvegarder-restaurer.html",
  );
  await first.click();
  await expect
    .poll(async () =>
      page.evaluate(
        () => (window as unknown as { __openedLinks: string[] }).__openedLinks,
      ),
    )
    .toContain("https://actionazero.blogspot.com/2026/12/glm-desktop-290-sauvegarder-restaurer.html");

  await links.nth(1).click();
  await expect
    .poll(async () =>
      page.evaluate(
        () => (window as unknown as { __openedLinks: string[] }).__openedLinks,
      ),
    )
    .toContain("https://example.com/docs");

  // La page de l'application n'a pas été remplacée par le lien.
  await expect(page).toHaveURL(/\/\?e2e=1$/);
  await expect(page.locator(".composer")).toBeVisible();
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);
});
