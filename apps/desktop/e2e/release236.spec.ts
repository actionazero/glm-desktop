//! Suite E2E du lot 2.36.0 : édition du plan dans l'aperçu, gestion clé par
//! clé du stockage des plugins et optimisation de la base SQLite.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

type Scenario = {
  mode: "plan" | "plugins" | "data";
  preview?: Record<string, unknown>;
  created?: Record<string, unknown>;
  plugins?: Array<Record<string, unknown>>;
};

async function installMock(page: Page, scenario: Scenario) {
  await page.addInitScript(
    ({ scenario }) => {
      const calls: MockCall[] = [];
      const callbacks = new Map<number, (...args: unknown[]) => void>();
      const listeners = new Map<string, number[]>();
      let callbackId = 1;
      let listenerId = 1;
      let started = false;
      let doctorCalls = 0;
      const doctor = {
        databaseBytes: 3_000_000,
        integrityOk: true,
        schemaVersion: 44,
        counts: {
          sessions: 1,
          messages: 4,
          bots: 0,
          subagentTemplates: 0,
          customAgents: 0,
          documents: 0,
          documentChunks: 0,
          automations: 0,
          prompts: 0,
          settings: 0,
          connections: 0,
          providers: 0,
          images: 0,
          memories: 0,
          userMemories: 0,
          agentRuns: 0,
        },
        dataDir: "/tmp/glm",
        backupsDir: "/tmp/glm/backups",
        backups: [],
        lastBackup: null,
        lastExportAt: null,
        lastExportPath: null,
        lastBundleIntegrity: null,
        lastBundleEncrypted: null,
        lastRestoreAt: null,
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
        if (cmd === "cost_report" || cmd === "hardware_info") return null;

        if (scenario.mode === "plan") {
          if (cmd === "missions_list") {
            if (!started || !scenario.created) return [];
            return [
              {
                id: scenario.created.id,
                goal: scenario.created.goal,
                status: "running",
                createdAt: 1,
                updatedAt: 2,
                finishedAt: null,
                tasksDone: 0,
                tasksTotal: 2,
                tasksFailed: 0,
                tasksReplaced: 0,
                verificationPassed: null,
                cost: scenario.created.cost,
                error: null,
              },
            ];
          }
          if (cmd === "mission_detail") return started ? scenario.created : null;
          if (cmd === "mission_plan_preview") return scenario.preview;
          if (cmd === "mission_preview_critique") {
            return { verdict: "approve", summary: "Critique relancée E2E", issues: [] };
          }
          if (cmd === "mission_start_with_plan" || cmd === "mission_start") {
            started = true;
            return scenario.created;
          }
          if (cmd === "mission_lessons_list" || cmd === "mission_impacted_tests") return [];
        }

        if (scenario.mode === "plugins") {
          if (cmd === "plugins_list") return scenario.plugins ?? [];
          if (cmd === "plugin_ui_views") return [];
        }

        if (scenario.mode === "data") {
          if (cmd === "data_doctor") {
            doctorCalls += 1;
            return { ...doctor, databaseBytes: doctorCalls > 1 ? 2_000_000 : 3_000_000 };
          }
          if (cmd === "backup_compact") {
            return {
              beforeBytes: 3_000_000,
              afterBytes: 2_000_000,
              savedBytes: 1_000_000,
              integrityBeforeOk: true,
              integrityAfterOk: true,
              walBeforeBytes: 4096,
              walAfterBytes: 0,
              durationMs: 240,
              walCheckpointed: true,
              backupPath: "/tmp/glm/backups/glm-precompact-1.db",
              backupBytes: 2_500_000,
            };
          }
          if (cmd === "backup_sync_status") {
            return {
              configured: false,
              directory: "",
              machineId: "machine-e2e",
              machineName: "Machine E2E",
              state: "disabled",
              localFingerprint: "",
              lastPublishedAt: null,
              lastAppliedAt: null,
              lastAppliedMachine: null,
              machines: [],
            };
          }
          if (cmd === "vault_status") {
            return {
              path: "",
              exists: false,
              bytes: 0,
              modifiedAt: null,
              encrypted: false,
              mode: "none",
              lastExportAt: null,
              lastImportAt: null,
              lastPath: null,
            };
          }
          if (cmd === "backup_age_identity_get") return null;
        }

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
      (window as unknown as Record<string, unknown>).__glmRelease236 = { calls };
    },
    { scenario },
  );
}

async function callsFor(page: Page, cmd: string): Promise<MockCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmRelease236?: { calls: MockCall[] } }).__glmRelease236;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

test("Missions — édition du plan dans l'aperçu puis lancement du plan édité", async ({ page }) => {
  const cost = {
    totalUsd: 0,
    workerUsd: 0,
    plannerUsd: 0,
    verifierUsd: 0,
    replanUsd: 0,
    otherUsd: 0,
    promptTokens: 0,
    evalTokens: 0,
    subagentRuns: 0,
    orchestrationCalls: 0,
  };
  await installMock(page, {
    mode: "plan",
    preview: {
      goal: "Corriger le bug E2E",
      repo: "/repo/e2e",
      acceptance: "tests verts",
      integrationStrategy: "séquentiel",
      tasks: [
        {
          id: "t1",
          agentId: "codex",
          prompt: "Analyser",
          dependsOn: [],
          filesScope: ["src/lib.rs"],
          acceptance: "diagnostic",
        },
        {
          id: "t2",
          agentId: "opencode",
          prompt: "Corriger",
          dependsOn: ["t1"],
          filesScope: ["src/lib.rs"],
          acceptance: "tests verts",
        },
      ],
      critique: { verdict: "approve", summary: "Plan solide", issues: [] },
      requiresVerification: true,
    },
    created: {
      id: "mission-new-e2e",
      parentSession: "s1",
      repo: "/repo/e2e",
      providerId: null,
      model: null,
      goal: "Corriger le bug E2E",
      acceptance: "tests verts",
      verifyCommand: "cargo test",
      status: "running",
      createdAt: 1,
      updatedAt: 2,
      finishedAt: null,
      durationMs: 0,
      baseCommit: "abc",
      integrationWorktree: "/worktree",
      integrationBranch: "glm/mission-new-e2e",
      integrationCommit: null,
      integrationDiff: null,
      tasks: [],
      testReport: null,
      verification: null,
      report: null,
      error: null,
      replans: 0,
      cost,
      events: [],
      planCritique: null,
      review: null,
    },
  });
  await page.setViewportSize({ width: 1366, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Missions" }).click();
  await page.getByTestId("mission-plan-preview-open").click();
  await page.getByTestId("plan-preview-goal").fill("Corriger le bug E2E");
  await page.getByTestId("plan-preview-repo").fill("/repo/e2e");
  await page.getByTestId("plan-preview-acceptance").fill("tests verts");
  await page.getByTestId("plan-preview-run").click();
  await expect(page.getByTestId("plan-preview-result")).toContainText("Plan solide");
  await page.getByTestId("plan-preview-prompt-t1").fill("Analyser modifié");
  await page.getByTestId("plan-preview-agent-t1").fill("opencode");
  await page.getByTestId("plan-preview-acceptance-t1").fill("diagnostic modifié");
  await page.getByTestId("plan-preview-depends-t2").fill("");
  await page.getByTestId("plan-preview-acceptance-t2").fill("tests verts modifiés");
  await page.getByTestId("plan-preview-add-task").click();
  await expect(page.getByTestId("plan-preview-launch")).toBeDisabled();
  await page.getByTestId("plan-preview-prompt-t3").fill("Vérifier le correctif");
  await page.getByTestId("plan-preview-remove-t1").click();
  await expect(page.getByTestId("plan-preview-task-t1")).toHaveCount(0);
  await page.getByTestId("plan-preview-verify").fill("cargo test");
  await page.getByTestId("plan-preview-launch").click();
  await expect
    .poll(async () => (await callsFor(page, "mission_start_with_plan"))[0]?.args)
    .toEqual({
      goal: "Corriger le bug E2E",
      repo: "/repo/e2e",
      acceptance: "tests verts",
      verifyCommand: "cargo test",
      budgetUsd: null,
      plan: {
        tasks: [
          {
            id: "t2",
            agentId: "opencode",
            prompt: "Corriger",
            dependsOn: [],
            filesScope: ["src/lib.rs"],
            acceptance: "tests verts modifiés",
          },
          {
            id: "t3",
            agentId: "opencode",
            prompt: "Vérifier le correctif",
            dependsOn: [],
            filesScope: [],
            acceptance: "",
          },
        ],
        integrationStrategy: "séquentiel",
      },
      critique: { verdict: "approve", summary: "Plan solide", issues: [] },
    });
  await expect(page.getByTestId("mission-plan-preview")).toHaveCount(0);
  await expect(page.locator(".mission-detail")).toContainText("Corriger le bug E2E");
});

test("Plugins — suppression clé par clé du stockage namespacé", async ({ page }) => {
  await installMock(page, {
    mode: "plugins",
    plugins: [
      {
        name: "plugin-gallery",
        version: "1.0.0",
        description: "Galerie",
        source: "utilisateur",
        root: "/tmp/plugins/plugin-gallery",
        installed: true,
        permissions: ["skills", "gallery", "storage"],
        skills: [],
        mcpServers: [],
        uiViews: ["images"],
      },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(() => {
    window.localStorage.setItem("glm-plugin-storage:plugin-gallery:theme", "dark");
    window.localStorage.setItem("glm-plugin-storage:plugin-gallery:mode", "compact");
  });
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Plugins" }).click();
  const keys = page.getByTestId("plugin-storage-keys-plugin-gallery");
  await expect(keys).toContainText("theme");
  await expect(keys).toContainText("mode");
  await page.getByTestId("plugin-delete-key-plugin-gallery-mode").click();
  await expect
    .poll(async () =>
      page.evaluate(() => window.localStorage.getItem("glm-plugin-storage:plugin-gallery:mode")),
    )
    .toBeNull();
  await expect
    .poll(async () =>
      page.evaluate(() => window.localStorage.getItem("glm-plugin-storage:plugin-gallery:theme")),
    )
    .toBe("dark");
  await expect(page.getByTestId("plugin-storage-plugin-gallery")).toContainText("4 / 50000");
  await page.getByTestId("plugin-clear-storage-plugin-gallery").click();
  await expect(page.getByTestId("plugin-storage-plugin-gallery")).toContainText("0 / 50000");
});

test("Données — optimisation de la base SQLite avec tailles avant/après", async ({ page }) => {
  await installMock(page, { mode: "data" });
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Données", exact: true }).click();
  const button = page.getByTestId("data-compact-button");
  await expect(button).toBeVisible();
  await button.click();
  await expect(page.getByTestId("data-compact-result")).toContainText(
    "Base optimisée : 3.0 Mo → 2.0 Mo (1.0 Mo libérés).",
  );
  const calls = await callsFor(page, "backup_compact");
  expect(calls).toHaveLength(1);
  await expect(page.getByTestId("data-compact")).toContainText("2.0 Mo");
});
