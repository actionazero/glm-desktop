//! Suite E2E du lot 2.47.0 : télémétrie comparative (historique des tours,
//! compteurs de caches locales, comparaison A/B et export JSON).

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
    const doctor = {
      databaseBytes: 3_000_000,
      integrityOk: true,
      schemaVersion: 48,
      counts: {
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
      },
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
      version: "2.47.0",
      checks: [{ id: "app", label: "Application", status: "ok", detail: "GLM Desktop 2.47.0" }],
      markdown: "# Rapport de support GLM Desktop\n\nRapport expurgé.",
      json: "{}",
    };
    const turn = (at: number, totalMs: number, firstTokenMs: number, cachedTokens: number) => ({
      at,
      sessionId: "sess-247",
      providerId: "deepseek",
      model: "model-a",
      totalMs,
      prepMs: 12,
      keyringMs: 0,
      approvalMs: 300,
      firstTokenMs,
      llmMs: 1500,
      toolsMs: 420,
      llmCalls: 3,
      contextTokens: 12000,
      promptTokens: 15400,
      evalTokens: 2100,
      cachedTokens,
      cacheCreationTokens: 0,
      iterations: 2,
    });
    const perfReport = {
      generatedAt: 1_700_000_000_000,
      version: "2.47.0",
      lastTurn: turn(1_700_000_000_000, 2400, 480, 9200),
      history: [turn(1_699_999_900_000, 3000, 600, 5000), turn(1_700_000_000_000, 2400, 480, 9200)],
      cacheStats: {
        providerHits: 4,
        providerMisses: 1,
        promptHits: 6,
        promptMisses: 1,
        toolRegistryHits: 8,
        toolRegistryMisses: 1,
        toolResultHits: 3,
        toolResultMisses: 2,
        summaryHits: 2,
        summaryMisses: 0,
        queryCacheHits: 1,
        queryCacheMisses: 1,
        totalHits: 24,
        totalMisses: 6,
        hitRate: 0.8,
      },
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
          version: "2.47.0",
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
      if (cmd === "perf_report") return perfReport;
      if (cmd === "perf_export") {
        return String(args.format) === "csv"
          ? "at,sessionId,providerId,model,totalMs\n1,s,p,m,2400"
          : JSON.stringify(perfReport);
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
    (window as unknown as Record<string, unknown>).__glmRelease247 = { calls };
  });
}

test("Doctor — historique, caches locaux, comparaison A/B et export JSON", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Doctor" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByTestId("doctor-performance")).toContainText("480 ms");
  const cache = dialog.getByTestId("doctor-perf-cache");
  await expect(cache).toContainText("Taux de réussite global");
  await expect(cache).toContainText("80 %");
  const compare = dialog.getByTestId("doctor-perf-compare");
  await expect(compare).toContainText("A (précédent)");
  await expect(compare).toContainText("B (dernier)");
  await expect(compare).toContainText("-600 ms");
  await expect(compare).toContainText("+4200");
  const history = dialog.getByTestId("doctor-perf-history");
  await expect(history).toContainText("model-a");
  await dialog.getByRole("button", { name: /Copier JSON/ }).click();
  const call = await page.evaluate(() => {
    const calls = (
      window as unknown as {
        __glmRelease247: { calls: Array<{ cmd: string; args: Record<string, unknown> }> };
      }
    ).__glmRelease247.calls;
    return calls.find((entry) => entry.cmd === "perf_export") ?? null;
  });
  expect(call?.args).toEqual({ format: "json" });
});
