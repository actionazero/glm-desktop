//! Suite E2E du chat : rendu des messages, streaming simulé dans le store et
//! changement de session, sans backend ni service externe.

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

test("le chat rend les messages Markdown et le streaming local", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openSeededApp(page);
  await page.evaluate(() => {
    const e2e = (
      window as unknown as {
        __glmE2E?: { chat: { setState: (state: unknown) => void } };
      }
    ).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.chat.setState({
      status: "idle",
      stream: null,
      error: null,
      messages: [
        {
          id: "e2e-chat-u1",
          sessionId: "e2e-session-0",
          role: "user",
          content: "Résume le fichier README.",
          reasoning: null,
          model: null,
          tokensIn: null,
          tokensOut: null,
          createdAt: Date.now() - 2000,
          seq: 1,
        },
        {
          id: "e2e-chat-a1",
          sessionId: "e2e-session-0",
          role: "assistant",
          content: "Voici le **résumé** :\n\n- Installation locale\n- Serveur compatible OpenAI",
          reasoning: null,
          model: "deepseek-ai/deepseek-v4.1-flash-1017",
          tokensIn: 12,
          tokensOut: 24,
          createdAt: Date.now() - 1000,
          seq: 2,
        },
      ],
    });
  });
  await expect(page.locator(".message--user")).toContainText("Résume le fichier README.");
  await expect(page.locator(".message--assistant .markdown strong")).toHaveText("résumé");
  await expect(page.locator(".message--assistant .markdown li")).toHaveCount(2);

  // Streaming : le curseur et le contenu partiel s'affichent en direct.
  await page.evaluate(() => {
    const e2e = (
      window as unknown as { __glmE2E?: { chat: { setState: (state: unknown) => void } } }
    ).__glmE2E;
    e2e!.chat.setState({
      status: "streaming",
      stream: {
        sessionId: "e2e-session-0",
        messageId: "e2e-stream-1",
        content: "Réponse en cours de génération",
        reasoning: "",
        active: true,
      },
    });
  });
  const streaming = page.locator(".message--assistant.is-streaming");
  await expect(streaming).toBeVisible();
  await expect(streaming).toContainText("Réponse en cours de génération");
  await expect(streaming.locator(".stream-caret")).toBeVisible();
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);
});

test("le chat permet de changer de session depuis la barre latérale", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openSeededApp(page);
  await page.locator(".session-button").nth(1).click();
  await expect
    .poll(async () =>
      page.evaluate(() => {
        const e2e = (
          window as unknown as { __glmE2E?: { chat: { getState: () => { activeSessionId: string | null } } } }
        ).__glmE2E;
        return e2e?.chat.getState().activeSessionId;
      }),
    )
    .toBe("e2e-session-1");
});
