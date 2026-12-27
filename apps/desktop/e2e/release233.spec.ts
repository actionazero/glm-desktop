//! Suite E2E du lot 2.33.0 : recherche → message surligné, actions rapides
//! de la palette.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

async function installSearchMock(page: Page) {
  await page.addInitScript(() => {
    const calls: MockCall[] = [];
    const callbacks = new Map<number, (...args: unknown[]) => void>();
    const listeners = new Map<string, number[]>();
    let callbackId = 1;
    let listenerId = 1;
    const targetMessage = {
      id: "m-hit",
      sessionId: "e2e-session-1",
      role: "assistant",
      content: "Voici le résultat ciblé sur la tarte aux pommes.",
      reasoning: null,
      model: null,
      tokensIn: null,
      tokensOut: null,
      providerId: null,
      costUsd: null,
      createdAt: Date.now() - 5000,
      seq: 1,
      skills: [],
    };
    const userMessage = {
      ...targetMessage,
      id: "m-user",
      role: "user",
      content: "Recette tarte aux pommes",
      createdAt: Date.now() - 6000,
      seq: 0,
    };
    const invoke = async (cmd: string, args: Record<string, unknown> = {}) => {
      calls.push({ cmd, args });
      if (cmd === "plugin:event|listen") {
        const id = listenerId++;
        const event = String(args.event);
        listeners.set(event, [...(listeners.get(event) ?? []), id]);
        return id;
      }
      if (cmd === "plugin:event|unlisten") return null;
      if (cmd === "get_settings") return {};
      if (cmd === "set_setting") return null;
      if (cmd === "check_update") return { available: false };
      if (cmd === "list_providers") return [];
      if (cmd === "ollama_models") return { available: false, models: [], error: null };
      if (cmd === "voice_status" || cmd === "voice_conversation_status") return null;
      if (cmd === "cost_report" || cmd === "hardware_info") return null;
      if (cmd === "search_messages_hybrid") {
        return String(args.query ?? "").includes("cibl") ? [targetMessage] : [];
      }
      if (cmd === "list_messages") return [userMessage, targetMessage];
      if (cmd === "session_injected_memories" || cmd === "message_rag_sources") return [];
      if (cmd === "tool_calls_list" || cmd === "session_attachments_list") return [];
      if (cmd === "checkpoint_get") return null;
      if (
        cmd.startsWith("list_") ||
        cmd.endsWith("_list") ||
        cmd === "tools_catalog" ||
        cmd === "prompts_list"
      ) {
        return [];
      }
      return null;
    };
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      invoke,
      convertFileSrc: (path: string) => path,
      transformCallback: (callback: (...args: unknown[]) => void) => {
        const id = callbackId++;
        callbacks.set(id, callback);
        return id;
      },
      unregisterCallback: (id: number) => callbacks.delete(id),
      metadata: {
        currentWindow: { label: "main" },
        currentWebview: { label: "main" },
      },
    };
    (window as unknown as Record<string, unknown>).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
      unregisterListener: (_event: string, id: number) => {
        for (const [event, ids] of listeners) {
          listeners.set(
            event,
            ids.filter((entry) => entry !== id),
          );
        }
      },
    };
    (globalThis as unknown as Record<string, unknown>).isTauri = true;
    (window as unknown as Record<string, unknown>).__glmRelease233 = { calls };
  });
}

async function callsFor(page: Page, cmd: string): Promise<MockCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmRelease233?: { calls: MockCall[] } }).__glmRelease233;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

test("recherche de messages — un clic ouvre la session et surligne le message", async ({
  page,
}) => {
  await installSearchMock(page);
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(() => {
    const e2e = (window as unknown as { __glmE2E?: { seed: () => void } }).__glmE2E;
    e2e?.seed();
  });

  await page.getByRole("button", { name: "Rechercher", exact: true }).click();
  const input = page.getByLabel("Rechercher messages et conversations…");
  await input.fill("ciblé");
  const hit = page.locator(".session-hit").first();
  await expect(hit).toBeVisible();
  await expect(hit).toContainText("ciblé");
  await hit.click();

  await expect
    .poll(async () => {
      const calls = await callsFor(page, "list_messages");
      return calls[0]?.args;
    })
    .toEqual({ sessionId: "e2e-session-1" });
  const active = await page.evaluate(
    () =>
      (
        window as unknown as {
          __glmE2E: { chat: { getState: () => { activeSessionId: string | null } } };
        }
      ).__glmE2E.chat.getState().activeSessionId,
  );
  expect(active).toBe("e2e-session-1");
  const highlighted = page.locator(".message-row.is-nav-target");
  await expect(highlighted).toContainText("résultat ciblé");
});

test("palette — actions rapides vers les réglages du serveur local", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(() => {
    const e2e = (window as unknown as { __glmE2E?: { seed: () => void } }).__glmE2E;
    e2e?.seed();
  });
  await page.keyboard.press("Control+k");
  await expect(page.locator(".palette")).toBeVisible();
  await expect(page.locator('.palette-group[data-group="actions"]')).toBeVisible();
  await page.keyboard.type("serveur local");
  await expect(page.locator(".palette-item").first()).toContainText("Serveur local");
  await page.keyboard.press("Enter");
  const state = await page.evaluate(() => {
    const app = (
      window as unknown as {
        __glmE2E: { app: { getState: () => { view: string; settingsSection: string } } };
      }
    ).__glmE2E.app.getState();
    return { view: app.view, section: app.settingsSection };
  });
  expect(state).toEqual({ view: "settings", section: "server" });
});
