//! Suite E2E du lot 2.34.0 : aperçu de plan de mission, stockage des plugins
//! et échantillon vocal avec arrêt.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

type Scenario = {
  mode: "plan" | "plugins" | "voice";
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

        if (scenario.mode === "voice") {
          if (cmd === "voice_status") {
            return {
              stt: "/usr/bin/superwhisper",
              tts: "/usr/bin/piper",
              recorder: "/usr/bin/pw-record",
              sttReady: true,
              ttsReady: true,
            };
          }
          if (cmd === "voice_conversation_status") {
            return {
              state: "idle",
              level: 0,
              queue: 0,
              listening: false,
              speaking: false,
              lastTranscript: null,
              bargeIn: null,
              ttsReady: true,
            };
          }
          if (cmd === "list_piper_voices") return ["/voix/fr.onnx", "/voix/en.onnx"];
          if (cmd === "voice_speak_text" || cmd === "voice_speak_stop") return null;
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
      (window as unknown as Record<string, unknown>).__glmRelease234 = { calls };
    },
    { scenario },
  );
}

async function callsFor(page: Page, cmd: string): Promise<MockCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmRelease234?: { calls: MockCall[] } }).__glmRelease234;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

test("Missions — aperçu de plan à blanc puis lancement direct", async ({ page }) => {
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
  await expect(page.getByTestId("mission-plan-preview")).toBeVisible();
  await page.getByTestId("plan-preview-goal").fill("Corriger le bug E2E");
  await page.getByTestId("plan-preview-repo").fill("/repo/e2e");
  await page.getByTestId("plan-preview-acceptance").fill("tests verts");
  await page.getByTestId("plan-preview-run").click();
  await expect(page.getByTestId("plan-preview-result")).toContainText("Plan solide");
  await expect(page.getByTestId("plan-preview-result")).toContainText("t1");
  await page.getByTestId("plan-preview-rerun-critique").click();
  await expect(page.getByTestId("plan-preview-critique")).toContainText("Critique relancée E2E");
  await expect(page.getByTestId("plan-preview-verify-warning")).toBeVisible();
  await expect(page.getByTestId("plan-preview-launch")).toBeDisabled();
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
            id: "t1",
            agentId: "codex",
            prompt: "Analyser",
            dependsOn: [],
            filesScope: ["src/lib.rs"],
            acceptance: "diagnostic",
          },
        ],
        integrationStrategy: "séquentiel",
      },
      critique: { verdict: "approve", summary: "Critique relancée E2E", issues: [] },
    });
  await expect(page.getByTestId("mission-plan-preview")).toHaveCount(0);
  await expect(page.locator(".mission-detail")).toContainText("Corriger le bug E2E");
});

test("Plugins — occupation du stockage et purge depuis Réglages → Plugins", async ({ page }) => {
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
  });
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Plugins" }).click();
  const row = page.getByTestId("plugin-storage-plugin-gallery");
  await expect(row).toContainText("4 / 50000");
  await page.getByTestId("plugin-clear-storage-plugin-gallery").click();
  await expect
    .poll(async () =>
      page.evaluate(() => window.localStorage.getItem("glm-plugin-storage:plugin-gallery:theme")),
    )
    .toBeNull();
  await expect(row).toContainText("0 / 50000");
  await expect(page.locator(".settings-notice")).toContainText("vidé");
});

test("Voix — écouter un échantillon puis arrêter la lecture", async ({ page }) => {
  await installMock(page, { mode: "voice" });
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Voix" }).click();
  const voiceSelect = page.getByTestId("piper-voice-select");
  await expect(voiceSelect.locator("option", { hasText: "fr.onnx" })).toHaveCount(1);
  await voiceSelect.selectOption("/voix/fr.onnx");
  await expect
    .poll(
      async () =>
        (await callsFor(page, "set_setting")).find((call) => call.args.key === "voice.piperVoice")
          ?.args,
    )
    .toEqual({ key: "voice.piperVoice", value: "/voix/fr.onnx" });
  await expect(page.getByTestId("voice-sample-play")).toBeEnabled();
  await page.getByTestId("voice-sample-play").click();
  await expect
    .poll(async () => (await callsFor(page, "voice_speak_text"))[0]?.args)
    .toEqual({
      text: "Bonjour, je suis GLM. La synthèse vocale est prête.",
      voiceId: "/voix/fr.onnx",
    });
  await expect(page.locator(".settings-notice")).toContainText("Synthèse vocale jouée");
  await page.getByTestId("voice-sample-stop").click();
  await expect
    .poll(async () => (await callsFor(page, "voice_speak_stop")).length)
    .toBeGreaterThan(0);
  await expect(page.locator(".settings-notice")).toContainText("Lecture arrêtée");
});
