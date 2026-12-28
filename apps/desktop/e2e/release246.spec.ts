//! Suite E2E du lot 2.46.0 : Fast Core II — panneau Performance dans Doctor,
//! approbations groupées et approbation des modifications du dossier pour la
//! session.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

async function installMock(page: Page) {
  await page.addInitScript(() => {
    const calls: MockCall[] = [];
    const callbacks = new Map<number, (event: Record<string, unknown>) => void>();
    const listeners = new Map<string, number[]>();
    let callbackId = 1;
    let listenerId = 1;
    const settings: Record<string, string> = { "appearance.homeDashboard": "false" };
    const counts = {
      sessions: 1,
      messages: 2,
      bots: 1,
      subagentTemplates: 0,
      customAgents: 0,
      documents: 1,
      documentChunks: 2,
      automations: 0,
      prompts: 0,
      settings: 0,
      connections: 0,
      providers: 1,
      images: 0,
      memories: 0,
      userMemories: 0,
      agentRuns: 0,
    };
    const doctor = {
      databaseBytes: 3_000_000,
      integrityOk: true,
      schemaVersion: 48,
      counts,
      dataDir: "/home/e2e/.local/share/glm-desktop",
      backupsDir: "/home/e2e/.local/share/glm-desktop/backups",
      backups: [],
      lastBackup: null,
      lastExportAt: null,
      lastExportPath: null,
      lastBundleIntegrity: null,
      lastBundleEncrypted: null,
      lastRestoreAt: null,
    };
    const support = {
      generatedAt: 1_700_000_000_000,
      version: "2.46.0",
      checks: [
        { id: "app", label: "Application", status: "ok", detail: "GLM Desktop 2.46.0" },
        { id: "database", label: "Base SQLite", status: "ok", detail: "schéma v48" },
      ],
      markdown: "# Rapport de support GLM Desktop\n\nRapport expurgé.",
      json: "{}",
    };
    const perf = {
      totalMs: 2400,
      prepMs: 12,
      keyringMs: 0,
      approvalMs: 350,
      firstTokenMs: 480,
      llmMs: 1500,
      toolsMs: 420,
      llmCalls: 3,
      contextTokens: 12000,
      promptTokens: 15400,
      evalTokens: 2100,
      cachedTokens: 9200,
      cacheCreationTokens: 1800,
      iterations: 2,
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
          version: "2.46.0",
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
      if (cmd === "data_doctor") return doctor;
      if (cmd === "support_report") return support;
      if (cmd === "perf_report") {
        return {
          generatedAt: 1_700_000_000_000,
          version: "2.46.0",
          lastTurn: perf,
          history: [perf],
          cacheStats: {
            providerHits: 2,
            providerMisses: 1,
            promptHits: 1,
            promptMisses: 0,
            toolRegistryHits: 1,
            toolRegistryMisses: 0,
            toolResultHits: 0,
            toolResultMisses: 0,
            summaryHits: 0,
            summaryMisses: 0,
            queryCacheHits: 0,
            queryCacheMisses: 0,
            totalHits: 4,
            totalMisses: 1,
            hitRate: 0.8,
          },
        };
      }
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
      if (cmd === "list_providers" || cmd === "list_sessions" || cmd === "bot_stats_list")
        return [];
      if (cmd === "list_bots") return [];
      if (cmd === "ollama_models") {
        return { reachable: true, baseUrl: "", models: [], error: null };
      }
      if (cmd === "list_attachments" || cmd === "list_recent_dirs") return [];
      if (cmd === "subagents_list" || cmd === "subagent_templates_list") return [];
      if (cmd === "app_lock_status") {
        return { enabled: false, configured: false, idleMinutes: 15 };
      }
      if (cmd === "approvals_list") return { approvals: [], tools: [] };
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
    (window as unknown as Record<string, unknown>).__glmRelease246 = {
      calls,
      emitApproval: (payload: Record<string, unknown>) => {
        let count = 0;
        for (const id of listeners.get("chat://approval") ?? []) {
          const callback = callbacks.get(id);
          if (callback) {
            callback({ event: "chat://approval", id: 1, payload });
            count += 1;
          }
        }
        return count;
      },
      approvalListenerCount: () => (listeners.get("chat://approval") ?? []).length,
    };
  });
}

test("Doctor — panneau Performance du dernier tour", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Doctor" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Performance du dernier tour");
  const perf = dialog.getByTestId("doctor-performance");
  await expect(perf).toContainText("Préparation");
  await expect(perf).toContainText("12 ms");
  await expect(perf).toContainText("Premier token");
  await expect(perf).toContainText("480 ms");
  await expect(perf).toContainText("Attente approbations");
  await expect(perf).toContainText("350 ms");
  await expect(perf).toContainText("9200");
  await expect(perf).toContainText("Appels LLM");
});

test("Approbations — lot groupé et dossier pour cette session", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await expect
    .poll(async () =>
      page.evaluate(() =>
        (
          window as unknown as { __glmRelease246: { approvalListenerCount: () => number } }
        ).__glmRelease246.approvalListenerCount(),
      ),
    )
    .toBeGreaterThan(0);
  const emitted = await page.evaluate(() => {
    const api = (
      window as unknown as {
        __glmRelease246: { emitApproval: (payload: Record<string, unknown>) => number };
      }
    ).__glmRelease246;
    return api.emitApproval({
      sessionId: "sess-246",
      messageId: "msg-246",
      callId: "group-246",
      name: "2 outils",
      arguments: [],
      requiresApproval: true,
      autoApprovable: true,
      alwaysAllowEnabled: true,
      security: null,
      securityReason: null,
      workspaceApprovable: true,
      workspaceRoot: "/repo/e2e",
      calls: [
        {
          callId: "c1",
          name: "write_file",
          arguments: { path: "src/a.ts", content: "x" },
          security: null,
          securityReason: null,
        },
        {
          callId: "c2",
          name: "edit_file",
          arguments: { path: "src/b.ts", old_string: "a", new_string: "b" },
          security: null,
          securityReason: null,
        },
      ],
    });
  });
  expect(emitted).toBeGreaterThan(0);
  const dialog = page.getByRole("alertdialog");
  await expect(dialog).toBeVisible();
  await expect(dialog.getByTestId("approval-group")).toBeVisible();
  await expect(dialog).toContainText("2 outils à approuver");
  await expect(dialog).toContainText("write_file");
  await expect(dialog).toContainText("edit_file");
  await dialog.getByRole("button", { name: /Modifications du dossier pour cette session/ }).click();
  const call = await page.evaluate(() => {
    const calls = (
      window as unknown as {
        __glmRelease246: { calls: Array<{ cmd: string; args: Record<string, unknown> }> };
      }
    ).__glmRelease246.calls;
    return calls.find((entry) => entry.cmd === "resolve_tool_approval") ?? null;
  });
  expect(call?.args).toEqual({
    callId: "group-246",
    approved: true,
    scope: "workspace",
  });
});
