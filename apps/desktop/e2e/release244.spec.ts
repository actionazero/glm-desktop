//! Suite E2E du lot 2.44.0 : Task Engine unique — rôles Dots consultatifs
//! rapides (consult_bot), suppression de la délégation automatique et UI des
//! tâches de code en arrière-plan.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

async function installMock(page: Page, scenario: { withTask?: boolean } = {}) {
  await page.addInitScript((scenario) => {
    const calls: MockCall[] = [];
    const callbacks = new Map<number, (event: Record<string, unknown>) => void>();
    const listeners = new Map<string, number[]>();
    let callbackId = 1;
    let listenerId = 1;
    const settings: Record<string, string> = { "appearance.homeDashboard": "false" };
    const coder = {
      id: "coder",
      name: "Coder",
      persona: "Tu es Coder, expert en développement.",
      avatarSeed: "coder",
      avatarPalette: null,
      model: null,
      providerId: null,
      tools: [],
      skills: [],
      memoryScope: "session",
      memoryEnabled: true,
      temperature: null,
      maxTokens: null,
      topP: null,
      voiceId: null,
      status: "active",
      isPreset: true,
      createdAt: 1,
      updatedAt: 1,
    };
    const session = {
      id: "sess-244",
      title: "Consultation rôle",
      model: "cloud-model",
      botId: "glm",
      createdAt: 1_700_000_000_000,
      updatedAt: 1_700_000_000_000,
      pinnedAt: null,
      archivedAt: null,
    };
    const message = {
      id: "assistant-244",
      sessionId: "sess-244",
      role: "assistant",
      content: "Voici la recommandation demandée au rôle Coder.",
      reasoning: null,
      model: "cloud-model",
      tokensIn: 120,
      tokensOut: 40,
      providerId: "cloud",
      costUsd: 0.002,
      createdAt: 1_700_000_000_000,
      seq: 2,
      skills: [],
    };
    const toolCall = {
      id: "call-consult-1",
      messageId: "assistant-244",
      name: "consult_bot",
      arguments: JSON.stringify({
        bot: "coder",
        task: "Quelle structure pour la page d'accueil ?",
      }),
      result:
        "Consultation rapide de « Coder » (cloud-model) :\nUtilise une grille CSS Grid responsive.",
      status: "done",
      durationMs: 850,
      autoApproved: false,
      security: null,
      errorClass: null,
      injectionSeverity: null,
      injectionExcerpt: null,
      createdAt: 1_700_000_000_000,
    };
    const taskView = {
      id: "task-244",
      parentSession: "sess-244",
      task: "Corriger le test de pagination",
      worktree: "/repo/e2e/.worktrees/task-244",
      branch: "glm/task-244",
      profileId: null,
      profileName: null,
      templateId: "qa-tests",
      templateName: "Tests QA",
      templateIcon: "flask",
      status: "running",
      reasoning: "",
      output: "",
      logs: [],
      report: "",
      diff: "",
      filesChanged: 0,
      insertions: 0,
      deletions: 0,
      budgetUsed: 1,
      budgetTotal: 10,
      budgetExhausted: false,
      tokensIn: 10,
      tokensOut: 5,
      costUsd: 0.001,
      providerId: "cloud",
      model: "cloud-model",
      activeTool: null,
      error: null,
      createdAt: 1,
      updatedAt: 2,
    };
    const invoke = async (cmd: string, args: Record<string, unknown> = {}) => {
      calls.push({ cmd, args });
      if (cmd === "plugin:event|listen") {
        const id = listenerId++;
        listeners.set(String(args.event), [
          ...(listeners.get(String(args.event)) ?? []),
          Number(args.handler),
        ]);
        return id;
      }
      if (cmd === "plugin:event|unlisten") return null;
      if (cmd === "app_info") {
        return {
          name: "GLM Desktop",
          version: "2.44.0",
          tauriVersion: "2",
          dataDir: "/home/e2e/.local/share/glm-desktop",
          platform: "linux",
          arch: "x86_64",
          debug: true,
        };
      }
      if (cmd === "get_settings") return { ...settings };
      if (cmd === "set_setting") {
        settings[String(args.key ?? "")] = String(args.value ?? "");
        return null;
      }
      if (cmd === "get_working_dir") return "/repo/e2e";
      if (cmd === "hardware_info" || cmd === "get_session_summary" || cmd === "voice_status") {
        return null;
      }
      if (cmd === "cost_report") {
        return {
          generatedAt: 1_700_000_000_000,
          windowDays: 30,
          windowStartMs: 1_699_000_000_000,
          total30dUsd: 0,
          totals: { chatUsd: 0, fleetUsd: 0, subagentsUsd: 0, orchestrationUsd: 0, totalUsd: 0 },
          byDay: [],
          byProvider: [],
          monthTotalUsd: 0,
          monthByProvider: [],
        };
      }
      if (cmd === "daily_budget_status") {
        return { enabled: false, budgetUsd: null, spentTodayUsd: 0, ratio: 0, level: "ok" };
      }
      if (cmd === "check_update") return { available: false };
      if (cmd === "list_providers" || cmd === "list_sessions" || cmd === "bot_stats_list") {
        return cmd === "list_sessions" ? [session] : [];
      }
      if (cmd === "list_bots") return [coder];
      if (cmd === "ollama_models") {
        return { reachable: true, baseUrl: "", models: [], error: null };
      }
      if (cmd === "list_messages") return [message];
      if (cmd === "list_tool_calls") return [toolCall];
      if (cmd === "session_injected_memories" || cmd === "message_rag_sources") return [];
      if (cmd === "list_attachments" || cmd === "list_recent_dirs") return [];
      if (cmd === "subagents_list") return scenario.withTask ? [taskView] : [];
      if (cmd === "subagent_templates_list") return [];
      if (cmd === "app_lock_status") {
        return { enabled: false, configured: false, idleMinutes: 15 };
      }
      if (cmd.startsWith("list_") || cmd.endsWith("_list")) return [];
      return null;
    };
    try {
      Object.defineProperty(navigator, "clipboard", {
        configurable: true,
        value: { writeText: async () => undefined },
      });
    } catch {
      // clipboard indisponible
    }
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      invoke,
      convertFileSrc: (path: string) => path,
      transformCallback: (callback: (...args: unknown[]) => void) => {
        const id = callbackId++;
        callbacks.set(id, callback as (event: Record<string, unknown>) => void);
        return id;
      },
      unregisterCallback: (id: number) => callbacks.delete(id),
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
    };
    (window as unknown as Record<string, unknown>).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
      unregisterListener: () => undefined,
    };
    (globalThis as unknown as Record<string, unknown>).isTauri = true;
    (window as unknown as Record<string, unknown>).__glmRelease244 = { calls };
  }, scenario);
}

test("Consultation Dots — carte rapide consult_bot sans sous-agent", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".session-item .session-button", { hasText: "Consultation rôle" }).click();
  const card = page.locator(".message-delegation");
  await expect(card).toBeVisible();
  await expect(card).toContainText("Consultation de Coder");
  await expect(card).toContainText("Quelle structure pour la page d'accueil ?");
  await expect(card).toContainText("Réponse du rôle");
  await expect(card).toContainText("Utilise une grille CSS Grid responsive.");
  await expect(page.locator(".message-delegations-head")).toContainText("Consultations Dots · 1");
  await expect(page.locator(".subagent-rail")).toHaveCount(0);
});

test("Task Engine — tâches de code et Botothèque de rôles experts", async ({ page }) => {
  await installMock(page, { withTask: true });
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".session-item .session-button", { hasText: "Consultation rôle" }).click();
  const rail = page.locator(".subagent-rail");
  await expect(rail).toBeVisible();
  await expect(rail).toContainText("Corriger le test de pagination");
  await page.getByRole("button", { name: "Lancer une tâche de code" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Nouvelle tâche de code");
  await dialog.getByRole("button", { name: "Fermer" }).click();
  await page.locator(".sidebar-nav").getByRole("button", { name: "Botothèque" }).click();
  await expect(page.locator(".bots-view")).toContainText("rôles experts");
  await expect(page.locator(".bots-view")).not.toContainText("Délégation");
});
