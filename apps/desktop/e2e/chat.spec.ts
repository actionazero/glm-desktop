//! Suite E2E du chat : rendu des messages, streaming simulé dans le store et
//! changement de session, sans backend ni service externe.

import { createServer } from "node:http";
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


test("conversation streaming complète contre un mock OpenAI-compatible local", async ({
  page,
}) => {
  let requests = 0;
  const server = createServer((request, response) => {
    const cors = {
      "Access-Control-Allow-Origin": "*",
      "Access-Control-Allow-Headers": "content-type",
      "Access-Control-Allow-Methods": "POST, OPTIONS",
    };
    if (request.method === "OPTIONS") {
      response.writeHead(204, cors);
      response.end();
      return;
    }
    if (request.method !== "POST" || request.url !== "/v1/chat/completions") {
      response.writeHead(404, cors);
      response.end();
      return;
    }
    requests += 1;
    let body = "";
    request.on("data", (chunk) => {
      body += chunk.toString();
    });
    request.on("end", () => {
      const parsed = JSON.parse(body) as { stream?: boolean; model?: string };
      expect(parsed.stream).toBe(true);
      response.writeHead(200, {
        ...cors,
        "Content-Type": "text/event-stream",
        "Cache-Control": "no-cache",
      });
      const send = (delta: string, finish: string | null = null) => {
        response.write(
          `data: ${JSON.stringify({
            id: "chatcmpl-e2e",
            object: "chat.completion.chunk",
            model: parsed.model ?? "mock",
            choices: [{ index: 0, delta: { content: delta }, finish_reason: finish }],
          })}\n\n`,
        );
      };
      send("Bonjour");
      send(" depuis le mock SSE.");
      send("", "stop");
      response.write(
        `data: ${JSON.stringify({
          id: "chatcmpl-e2e",
          choices: [],
          usage: { prompt_tokens: 5, completion_tokens: 4 },
        })}\n\n`,
      );
      response.write("data: [DONE]\n\n");
      response.end();
    });
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  const port = typeof address === "object" && address ? address.port : 0;
  const backendUrl = `http://127.0.0.1:${port}`;
  try {
    await page.setViewportSize({ width: 1024, height: 768 });
    await openSeededApp(page);
    await page.evaluate((url) => {
      const e2e = (
        window as unknown as {
          __glmE2E?: {
            chatBackendUrl?: string;
            app: { setState: (state: unknown) => void };
            chat: { setState: (state: unknown) => void };
          };
        }
      ).__glmE2E;
      if (!e2e) throw new Error("Point d'entrée E2E absent");
      e2e.chatBackendUrl = url;
      e2e.app.setState({ runtime: "tauri" });
      e2e.chat.setState({ activeSessionId: null, sessions: [], messages: [] });
    }, backendUrl);

    await page.locator("#composer-input").fill("Bonjour mock SSE");
    await page.locator("#composer-input").press("Enter");
    await expect(page.locator(".message--user")).toContainText("Bonjour mock SSE");
    await expect(page.locator(".message--assistant")).toContainText(
      "Bonjour depuis le mock SSE.",
    );
    await expect
      .poll(async () =>
        page.evaluate(() => {
          const e2e = (
            window as unknown as {
              __glmE2E?: {
                chat: {
                  getState: () => {
                    status: string;
                    activeSessionId: string | null;
                    sessions: Array<{ id: string; title: string }>;
                    messages: Array<{ role: string; content: string; tokensOut: number | null }>;
                  };
                };
              };
            }
          ).__glmE2E;
          const state = e2e!.chat.getState();
          return {
            status: state.status,
            sessions: state.sessions.length,
            active: state.activeSessionId,
            title: state.sessions[0]?.title ?? "",
            assistant: state.messages
              .filter((message) => message.role === "assistant")
              .map((message) => message.content),
            tokensOut: state.messages.find((message) => message.role === "assistant")?.tokensOut,
          };
        }),
      )
      .toMatchObject({
        status: "idle",
        sessions: 1,
        title: "Bonjour mock SSE",
        assistant: ["Bonjour depuis le mock SSE."],
        tokensOut: 4,
      });
    expect(requests).toBe(1);
    await expect(page.locator(".session-button").first()).toContainText("Bonjour mock SSE");
  } finally {
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
});
