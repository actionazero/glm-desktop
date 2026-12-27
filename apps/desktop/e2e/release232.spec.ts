//! Suite E2E du lot 2.32.0 : Missions 4.0 (critique, revue, DAG, reprise
//! ciblée), webhooks locaux (statut + port à chaud) et rotation de clé age.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

type Scenario = {
  mode: "missions" | "automations" | "rotation";
  missionDetail?: Record<string, unknown>;
  automation?: Record<string, unknown>;
  dialogPath?: string;
};

async function installMock(page: Page, scenario: Scenario) {
  await page.addInitScript(
    ({ scenario }) => {
      const calls: MockCall[] = [];
      const callbacks = new Map<number, (...args: unknown[]) => void>();
      const listeners = new Map<string, number[]>();
      let callbackId = 1;
      let listenerId = 1;
      let currentPort = 38761;
      const settings: Record<string, string> = {};
      const zeros = {
        sessions: 0,
        messages: 0,
        bots: 0,
        subagentTemplates: 0,
        customAgents: 0,
        documents: 0,
        documentChunks: 0,
        automations: 1,
        prompts: 0,
        settings: 1,
        connections: 0,
        providers: 0,
        images: 0,
        memories: 0,
        userMemories: 0,
        agentRuns: 0,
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
        if (cmd === "plugin:dialog|open") return scenario.dialogPath ?? null;
        if (cmd === "plugin:dialog|save") return "/tmp/e2e-save";
        if (cmd === "get_settings") return settings;
        if (cmd === "set_setting") {
          settings[String(args.key)] = String(args.value);
          return null;
        }
        if (cmd === "check_update") return { available: false };
        if (cmd === "list_providers") return [];
        if (cmd === "ollama_models") return { available: false, models: [], error: null };
        if (cmd === "voice_status" || cmd === "voice_conversation_status") return null;
        if (cmd === "cost_report" || cmd === "hardware_info") return null;

        if (scenario.mode === "missions") {
          if (cmd === "missions_list") {
            return scenario.missionDetail
              ? [
                  {
                    id: scenario.missionDetail.id,
                    goal: scenario.missionDetail.goal,
                    status: scenario.missionDetail.status,
                    createdAt: 1,
                    updatedAt: 2,
                    finishedAt: 2,
                    tasksDone: 1,
                    tasksTotal: 2,
                    tasksFailed: 1,
                    tasksReplaced: 0,
                    verificationPassed: null,
                    cost: scenario.missionDetail.cost,
                    error: "échec",
                  },
                ]
              : [];
          }
          if (cmd === "mission_detail") return scenario.missionDetail ?? null;
          if (cmd === "mission_lessons_list") return [];
          if (cmd === "mission_review_diff") {
            return (scenario.missionDetail?.review as Record<string, unknown>) ?? null;
          }
          if (cmd === "mission_resume") return scenario.missionDetail ?? null;
        }

        if (scenario.mode === "automations") {
          if (cmd === "automations_list") {
            return scenario.automation ? [scenario.automation] : [];
          }
          if (cmd === "automation_webhook_status") {
            return {
              configuredPort: currentPort,
              activePort: currentPort,
              running: true,
              error: null,
            };
          }
          if (cmd === "automation_webhook_info") {
            return {
              url: `http://127.0.0.1:${currentPort}/webhook/${String(scenario.automation?.id ?? "hook")}`,
              configured: true,
              port: currentPort,
              running: true,
              activePort: currentPort,
              error: null,
              token: null,
            };
          }
          if (cmd === "automation_webhook_restart") {
            currentPort = Number(args.port ?? currentPort);
            return {
              configuredPort: currentPort,
              activePort: currentPort,
              running: true,
              error: null,
            };
          }
          if (cmd === "automation_webhook_token_reset") {
            return {
              url: `http://127.0.0.1:${currentPort}/webhook/${String(scenario.automation?.id ?? "hook")}`,
              configured: true,
              port: currentPort,
              running: true,
              activePort: currentPort,
              error: null,
              token: "sk-glm-e2e-token",
            };
          }
          if (cmd === "automation_webhook_test") {
            return { statusCode: 202, ok: true, durationMs: 9, body: "{}" };
          }
          if (cmd === "automation_webhook_delivery_replay") {
            return { statusCode: 202, ok: true, durationMs: 7, body: "{}" };
          }
          if (cmd === "automation_webhook_deliveries") {
            return [
              {
                id: 1,
                automationId: String(scenario.automation?.id ?? "hook"),
                statusCode: 202,
                ok: true,
                runId: "run-e2e-1",
                error: null,
                durationMs: 12,
                payloadBytes: 18,
                payload: '{"event":"push"}',
                createdAt: Date.now() - 5000,
              },
            ];
          }
          if (cmd === "connections_list") return [];
        }

        if (scenario.mode === "rotation") {
          if (cmd === "data_doctor") {
            return {
              databaseBytes: 245_760,
              integrityOk: true,
              schemaVersion: 41,
              counts: zeros,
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
          }
          if (cmd === "backup_sync_status") {
            return {
              configured: false,
              directory: "",
              machineId: "e2e-machine",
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
              path: "/home/e2e/.local/share/glm-desktop/vault.glmvault",
              exists: true,
              bytes: 512,
              modifiedAt: Date.now() - 60_000,
              encrypted: true,
              mode: "passphrase",
              lastExportAt: null,
              lastImportAt: null,
              lastPath: null,
            };
          }
          if (cmd === "backup_age_identity_get") return null;
          if (cmd === "backup_reencrypt") {
            return { path: String(args.path ?? ""), bytes: 123_456 };
          }
          if (cmd === "vault_local_reencrypt") {
            return { accounts: 2, bytes: 7_890 };
          }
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
      (window as unknown as Record<string, unknown>).__glmRelease232 = { calls };
    },
    { scenario },
  );
}

async function callsFor(page: Page, cmd: string): Promise<MockCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmRelease232?: { calls: MockCall[] } }).__glmRelease232;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

const COST = {
  totalUsd: 0.01,
  workerUsd: 0.01,
  plannerUsd: 0,
  verifierUsd: 0,
  replanUsd: 0,
  otherUsd: 0,
  promptTokens: 10,
  evalTokens: 5,
  subagentRuns: 1,
  orchestrationCalls: 0,
};

const MISSION_DETAIL = {
  id: "mission-e2e",
  parentSession: "s1",
  repo: "/repo/e2e",
  providerId: "ollama-local",
  model: "gemma4:e2b",
  goal: "Corriger le bug",
  acceptance: "tests verts",
  verifyCommand: "cargo test",
  status: "failed",
  createdAt: 1,
  updatedAt: 2,
  finishedAt: 2,
  durationMs: 1000,
  baseCommit: "abc",
  integrationWorktree: "/worktree",
  integrationBranch: "glm/mission-e2e",
  integrationCommit: "def123",
  integrationDiff:
    "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-ancien\n+nouveau\n",
  tasks: [
    {
      id: "t1",
      agentId: "codex",
      prompt: "Première tâche",
      dependsOn: [],
      filesScope: [],
      acceptance: "ok",
      status: "done",
      worktree: null,
      branch: null,
      subagentId: null,
      startedAt: 1,
      finishedAt: 2,
      report: null,
      commit: "aaa",
      error: null,
      resumes: 0,
    },
    {
      id: "t2",
      agentId: "opencode",
      prompt: "Deuxième tâche",
      dependsOn: ["t1"],
      filesScope: [],
      acceptance: "ok",
      status: "failed",
      worktree: null,
      branch: null,
      subagentId: null,
      startedAt: 1,
      finishedAt: 2,
      report: null,
      commit: null,
      error: "échec des tests",
      resumes: 0,
    },
  ],
  testReport: null,
  verification: null,
  report: null,
  error: "échec des tests",
  replans: 0,
  cost: COST,
  events: [],
  planCritique: {
    verdict: "approve",
    summary: "Plan cohérent pour E2E",
    issues: ["Surveiller les migrations"],
  },
  review: {
    findings: [
      {
        severity: "blocking",
        file: "src/lib.rs",
        line: 12,
        justification: "Régression E2E",
      },
    ],
    summary: "Une régression détectée",
    model: "test-model",
    error: null,
  },
};

test("Missions 4.0 — critique, revue, DAG et reprise ciblée", async ({ page }) => {
  await installMock(page, { mode: "missions", missionDetail: MISSION_DETAIL });
  await page.setViewportSize({ width: 1366, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Missions" }).click();

  await expect(page.getByTestId("mission-plan-critique")).toContainText("Plan cohérent pour E2E");
  await expect(page.getByTestId("mission-diff-review")).toContainText("Régression E2E");
  const legend = page.locator(".mission-dag-legend");
  await expect(legend).toHaveAttribute("aria-label", "Légende des statuts");
  await expect(legend).toContainText("Échouée");

  await page.locator('.mission-dag-node[aria-label^="t1"]').click();
  await expect(page.locator("#mission-task-t1")).toHaveClass(/is-focused/);

  await page.getByTestId("mission-review-rerun").click();
  await expect
    .poll(async () => (await callsFor(page, "mission_review_diff")).length)
    .toBeGreaterThan(0);

  await page.getByTestId("mission-task-resume-t2").click();
  await expect
    .poll(async () => (await callsFor(page, "mission_resume"))[0]?.args)
    .toEqual({ id: "mission-e2e", taskId: "t2" });
});

const WEBHOOK_AUTOMATION = {
  id: "auto-hook",
  name: "Hook local",
  description: "Déclenchement HTTP",
  prompt: "Vérifie le dépôt",
  profileId: null,
  triggerKind: "webhook",
  triggerConfig: {},
  enabled: true,
  cursor: null,
  nextRunAt: null,
  lastRunAt: null,
  createdAt: 1,
  updatedAt: 2,
  actionKind: "mission",
  actionConfig: { repo: "/repo", goal: "Vérifier", verifyCommand: "cargo test" },
};

test("webhook local — statut global, statut dans la fiche et port à chaud", async ({ page }) => {
  await installMock(page, { mode: "automations", automation: WEBHOOK_AUTOMATION });
  await page.setViewportSize({ width: 1366, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  const nav = page.locator(".sidebar-nav").getByRole("button", { name: "Automatisations" });
  await nav.scrollIntoViewIfNeeded();
  await nav.click();

  await expect(page.getByTestId("webhook-server-status")).toContainText("38761");
  await page.getByRole("button", { name: "Modifier" }).click();
  await expect(page.getByTestId("webhook-runtime-status")).toContainText("actif");
  await page.getByTestId("webhook-port").fill("39000");
  await page.getByTestId("webhook-apply-port").click();
  await expect
    .poll(async () => (await callsFor(page, "automation_webhook_restart"))[0]?.args)
    .toEqual({ port: 39000 });
  await expect(page.getByTestId("webhook-runtime-status")).toContainText("39000");
  await expect(page.getByTestId("webhook-deliveries")).toContainText("HTTP 202");
  await expect(page.getByTestId("webhook-deliveries")).toContainText("run-e2e-1");
  await page.getByTestId("webhook-test").click();
  await expect
    .poll(async () => (await callsFor(page, "automation_webhook_test"))[0]?.args)
    .toEqual({ id: "auto-hook" });
  await expect(page.getByTestId("webhook-test-result")).toContainText("HTTP 202");
  await expect(page.getByTestId("webhook-deliveries")).toContainText("Payload JSON");
  await page.getByTestId("webhook-replay-1").click();
  await expect
    .poll(async () => (await callsFor(page, "automation_webhook_delivery_replay"))[0]?.args)
    .toEqual({ id: "auto-hook", deliveryId: 1 });
});

test("rotation de clé age — bundle .glmbackup et coffre local", async ({ page }) => {
  await installMock(page, {
    mode: "rotation",
    dialogPath: "/tmp/e2e-rotate.glmbackup",
  });
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Données", exact: true }).click();
  const section = page.getByTestId("age-rotate");
  await expect(section).toBeVisible();
  await page.getByTestId("rotate-old").fill("ancienne-phrase-e2e");
  await page.getByTestId("rotate-new").fill("nouvelle-phrase-e2e");

  await page.getByTestId("rotate-bundle").click();
  await expect(page.locator(".settings-notice")).toContainText(
    "Bundle e2e-rotate.glmbackup rechiffré",
  );
  const bundleCalls = await callsFor(page, "backup_reencrypt");
  expect(bundleCalls[0]?.args).toEqual({
    path: "/tmp/e2e-rotate.glmbackup",
    oldPassphrase: "ancienne-phrase-e2e",
    newPassphrase: "nouvelle-phrase-e2e",
    recipient: null,
  });

  await page.getByTestId("rotate-old").fill("ancienne-phrase-e2e");
  await page.getByTestId("rotate-new").fill("nouvelle-phrase-e2e");
  await page.getByTestId("rotate-vault").click();
  await expect(page.locator(".settings-notice")).toContainText(
    "Coffre local rechiffré : 2 secret(s)",
  );
  const vaultCalls = await callsFor(page, "vault_local_reencrypt");
  expect(vaultCalls[0]?.args).toMatchObject({
    oldPassphrase: "ancienne-phrase-e2e",
    newPassphrase: "nouvelle-phrase-e2e",
    recipient: null,
  });
});
