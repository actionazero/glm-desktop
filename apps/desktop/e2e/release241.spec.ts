//! Suite E2E du lot 2.41.0 : verrouillage applicatif, missions planifiées,
//! webhooks sortants, collections de documents et comparateur de modèles.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

interface Scenario {
  lockEnabled?: boolean;
  documents?: Array<Record<string, unknown>>;
  preview?: Record<string, unknown>;
}

async function installMock(page: Page, scenario: Scenario = {}) {
  await page.addInitScript(
    ({ scenario }) => {
      const calls: MockCall[] = [];
      const callbacks = new Map<number, (event: Record<string, unknown>) => void>();
      const listeners = new Map<string, number[]>();
      let callbackId = 1;
      let listenerId = 1;
      let lockEnabled = Boolean(scenario.lockEnabled);
      const lockStatus = () => ({
        enabled: lockEnabled,
        configured: lockEnabled,
        idleMinutes: 15,
      });
      let documents = [...(scenario.documents ?? [])];
      let scheduled: Array<Record<string, unknown>> = [];
      let savedAutomation: Record<string, unknown> | null = null;
      const preview = scenario.preview ?? {
        goal: "Corriger le bug",
        repo: "/repo/e2e",
        acceptance: "tests verts",
        integrationStrategy: "séquentiel",
        tasks: [
          {
            id: "t1",
            agentId: "dev-senior",
            prompt: "Corrige le bug",
            dependsOn: [],
            filesScope: ["src"],
            acceptance: "tests verts",
          },
        ],
        critique: null,
        requiresVerification: false,
      };
      const emitEvent = (event: string, payload: unknown) => {
        for (const handlerId of listeners.get(event) ?? []) {
          const callback = callbacks.get(handlerId);
          if (callback) callback({ event, id: handlerId, payload });
        }
      };
      const invoke = async (cmd: string, args: Record<string, unknown> = {}) => {
        calls.push({ cmd, args });
        if (cmd === "plugin:event|listen") {
          const id = listenerId++;
          const event = String(args.event);
          listeners.set(event, [...(listeners.get(event) ?? []), Number(args.handler)]);
          return id;
        }
        if (cmd === "plugin:event|unlisten") return null;
        if (cmd === "app_info") {
          return {
            name: "GLM Desktop",
            version: "2.41.0",
            tauriVersion: "2",
            dataDir: "/home/e2e/.local/share/glm-desktop",
            platform: "linux",
            arch: "x86_64",
            debug: true,
          };
        }
        if (cmd === "get_settings" || cmd === "get_working_dir" || cmd === "hardware_info")
          return cmd === "get_settings" ? {} : cmd === "get_working_dir" ? null : null;
        if (cmd === "set_setting") {
          if (args.key === "security.appLockIdleMin") return null;
          return null;
        }
        if (cmd === "check_update") return { available: false };
        if (cmd === "list_providers" || cmd === "list_bots" || cmd === "list_messages") return [];
        if (cmd === "list_sessions" || cmd === "list_recent_dirs" || cmd === "list_tool_calls")
          return [];
        if (cmd === "message_rag_sources" || cmd === "session_injected_memories") return [];
        if (cmd === "get_session_summary" || cmd === "cost_report") return null;
        if (cmd === "list_provider_catalog" || cmd === "list_provider_models") return [];
        if (cmd === "ollama_models")
          return { reachable: true, baseUrl: "", models: [], error: null };
        if (cmd === "app_lock_status") return lockStatus();
        if (cmd === "app_lock_verify") {
          return String(args.passphrase ?? "").trim() === "phrase-test";
        }
        if (cmd === "app_lock_enable") {
          lockEnabled = true;
          return lockStatus();
        }
        if (cmd === "app_lock_disable") {
          lockEnabled = false;
          return lockStatus();
        }
        if (cmd === "documents_list") return documents;
        if (cmd === "documents_stats") {
          return {
            documents: documents.length,
            chunks: 4,
            embeddedChunks: 4,
            corpusBytes: 240_000,
            quotaBytes: 512_000_000,
            databaseBytes: 900_000,
          };
        }
        if (cmd === "documents_tags_list") {
          const tags = new Set<string>();
          for (const document of documents) {
            for (const tag of (document.tags as string[] | undefined) ?? []) tags.add(tag);
          }
          return [...tags].sort();
        }
        if (cmd === "documents_bulk_tag") {
          const ids = (args.documentIds as string[]) ?? [];
          const tags = ((args.tags as string[]) ?? []).map((tag) => tag.trim().toLowerCase());
          const action = String(args.action ?? "add");
          documents = documents.map((document) => {
            if (!ids.includes(String(document.id))) return document;
            const current = [...((document.tags as string[] | undefined) ?? [])];
            const next =
              action === "replace"
                ? tags
                : action === "remove"
                  ? current.filter((tag) => !tags.includes(tag))
                  : Array.from(new Set([...current, ...tags]));
            return { ...document, tags: next };
          });
          return ids.length;
        }
        if (cmd === "documents_search") return [];
        if (cmd === "documents_reindex" || cmd === "documents_watch_scan")
          return { documents, failed: [] };
        if (cmd === "mission_plan_preview" || cmd === "mission_plan_preview_critique")
          return preview;
        if (
          cmd === "mission_template_list" ||
          cmd === "missions_list" ||
          cmd === "mission_requests_list"
        )
          return [];
        if (cmd === "mission_schedule_list") return scheduled;
        if (cmd === "mission_schedule_create") {
          const created = {
            id: "sched-1",
            goal: args.goal,
            repo: args.repo,
            acceptance: args.acceptance ?? "",
            verifyCommand: args.verifyCommand ?? null,
            budgetUsd: args.budgetUsd ?? null,
            plan: args.plan,
            critique: args.critique ?? null,
            runAt: args.runAt,
            status: "pending",
            missionId: null,
            error: null,
            createdAt: 1_700_000_000_000,
            updatedAt: 1_700_000_000_000,
          };
          scheduled = [created];
          return created;
        }
        if (cmd === "mission_schedule_reschedule") {
          scheduled = scheduled.map((entry) =>
            entry.id === args.id ? { ...entry, runAt: args.runAt } : entry,
          );
          return scheduled[0];
        }
        if (cmd === "mission_schedule_cancel") {
          scheduled = scheduled.map((entry) =>
            entry.id === args.id ? { ...entry, status: "canceled" } : entry,
          );
          return scheduled[0];
        }
        if (cmd === "automations_list") return savedAutomation ? [savedAutomation] : [];
        if (cmd === "automation_runs_list" || cmd === "automation_profiles") return [];
        if (cmd === "automation_webhook_status") {
          return { configuredPort: 38761, activePort: null, running: false, error: null };
        }
        if (cmd === "prompts_list" || cmd === "connections_list" || cmd === "tools_catalog")
          return [];
        if (cmd === "automation_outgoing_token_status") return false;
        if (cmd === "automation_outgoing_test") {
          return { statusCode: 200, ok: true, durationMs: 21, body: "ok" };
        }
        if (cmd === "automation_save") {
          const input = (args.automation ?? {}) as Record<string, unknown>;
          savedAutomation = {
            id: "auto-outgoing-1",
            name: input.name,
            description: input.description ?? "",
            prompt: input.prompt ?? "",
            profileId: input.profileId ?? null,
            triggerKind: input.triggerKind ?? "interval",
            triggerConfig: input.triggerConfig ?? {},
            enabled: input.enabled ?? true,
            cursor: null,
            nextRunAt: null,
            lastRunAt: null,
            createdAt: 1_700_000_000_000,
            updatedAt: 1_700_000_000_000,
            actionKind: input.actionKind ?? "webhook",
            actionConfig: input.actionConfig ?? {},
          };
          return savedAutomation;
        }
        if (cmd === "automation_outgoing_token_set") return true;
        if (cmd === "list_all_models") {
          return [
            {
              providerId: "ollama-local",
              providerName: "Ollama local",
              protocol: "ollama",
              local: true,
              models: [
                { name: "gemma4:e2b", size: 4_600_000_000, parameterSize: "2.3B" },
                { name: "lfm3:1.7b", size: 1_100_000_000, parameterSize: "1.7B" },
              ],
              error: null,
            },
          ];
        }
        if (cmd === "model_compare_start") {
          const targetA = args.targetA as { providerId: string; model: string };
          const targetB = args.targetB as { providerId: string; model: string };
          window.setTimeout(() => {
            emitEvent("compare://delta", {
              comparisonId: "cmp-1",
              side: "a",
              delta: "Réponse A au prompt",
              thinking: false,
            });
            emitEvent("compare://delta", {
              comparisonId: "cmp-1",
              side: "b",
              delta: "Réponse B au prompt",
              thinking: false,
            });
            emitEvent("compare://done", {
              comparisonId: "cmp-1",
              side: "a",
              providerId: targetA.providerId,
              model: targetA.model,
              content: "Réponse A au prompt",
              reasoning: "",
              usage: { promptTokens: 6, evalTokens: 4 },
              latencyMs: 120,
              firstTokenMs: 30,
              stopped: false,
              costUsd: 0,
              error: null,
            });
            emitEvent("compare://done", {
              comparisonId: "cmp-1",
              side: "b",
              providerId: targetB.providerId,
              model: targetB.model,
              content: "Réponse B au prompt",
              reasoning: "",
              usage: { promptTokens: 6, evalTokens: 5 },
              latencyMs: 140,
              firstTokenMs: 40,
              stopped: false,
              costUsd: 0,
              error: null,
            });
          }, 30);
          return "cmp-1";
        }
        if (cmd === "model_compare_cancel") return true;
        if (cmd === "model_compare_save_session") {
          return {
            id: "cmp-session-1",
            title: "Comparaison",
            model: args.model,
            botId: "glm",
            createdAt: 1_700_000_000_000,
            updatedAt: 1_700_000_000_000,
            pinnedAt: null,
            archivedAt: null,
          };
        }
        if (cmd.startsWith("list_") || cmd.endsWith("_list")) return [];
        return null;
      };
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
      (window as unknown as Record<string, unknown>).__glmRelease241 = { calls };
    },
    { scenario },
  );
}

async function callsFor(page: Page, cmd: string): Promise<MockCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmRelease241?: { calls: MockCall[] } }).__glmRelease241;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

test("Verrouillage — démarrage verrouillé, erreur puis déverrouillage et verrouillage manuel", async ({
  page,
}) => {
  await installMock(page, { lockEnabled: true });
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await expect(page.locator(".lock-screen")).toBeVisible();
  const input = page.locator(".lock-screen input[type=password]");
  await input.fill("mauvaise-phrase");
  await page.getByRole("button", { name: "Déverrouiller" }).click();
  await expect(page.locator(".lock-error")).toContainText("incorrecte");
  await input.fill("phrase-test");
  await page.getByRole("button", { name: "Déverrouiller" }).click();
  await expect(page.locator(".app-shell")).toBeVisible();
  await page.getByTestId("sidebar-lock").click();
  await expect(page.locator(".lock-screen")).toBeVisible();
  await page.locator(".lock-screen input[type=password]").fill("phrase-test");
  await page.getByRole("button", { name: "Déverrouiller" }).click();
  await expect(page.locator(".app-shell")).toBeVisible();
  expect((await callsFor(page, "app_lock_verify")).length).toBe(3);
});

test("Missions — planification, report et annulation", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Missions" }).click();
  await page.getByTestId("mission-plan-preview-open").click();
  const dialog = page.getByTestId("mission-plan-preview");
  await dialog.getByTestId("plan-preview-goal").fill("Corriger le bug");
  await dialog.getByTestId("plan-preview-repo").fill("/repo/e2e");
  await dialog.getByTestId("plan-preview-verify").fill("cargo test");
  await dialog.getByTestId("plan-preview-run").click();
  await dialog.getByTestId("plan-preview-task-t1").waitFor();
  await dialog.getByTestId("plan-preview-schedule-at").fill("2030-01-02T10:30");
  await dialog.getByTestId("plan-preview-schedule").click();
  await expect.poll(async () => (await callsFor(page, "mission_schedule_create")).length).toBe(1);
  expect((await callsFor(page, "mission_schedule_create"))[0].args).toMatchObject({
    goal: "Corriger le bug",
    repo: "/repo/e2e",
    runAt: new Date("2030-01-02T10:30").getTime(),
  });
  await dialog.getByRole("button", { name: "Fermer" }).click();
  const panel = page.getByTestId("mission-scheduled");
  await expect(panel).toContainText("Corriger le bug");
  await panel.getByTestId("mission-scheduled-when-sched-1").fill("2030-02-03T11:00");
  await panel.getByTestId("mission-scheduled-reschedule-sched-1").click();
  await expect
    .poll(async () => (await callsFor(page, "mission_schedule_reschedule")).length)
    .toBe(1);
  await panel.getByTestId("mission-scheduled-cancel-sched-1").click();
  await expect.poll(async () => (await callsFor(page, "mission_schedule_cancel")).length).toBe(1);
});

test("Automatisations — action webhook sortant, test et jeton", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Automatisations" }).click();
  await page.getByRole("button", { name: "Nouvelle automatisation" }).first().click();
  await page.getByRole("tab", { name: "Webhook sortant" }).click();
  await page.getByTestId("automation-outgoing-url").fill("https://example.test/hook");
  await page.getByTestId("automation-outgoing-secret").fill("jeton-secret");
  await page.getByTestId("automation-outgoing-test").click();
  await expect(page.getByTestId("automation-outgoing-test-result")).toContainText("HTTP 200");
  // Le nom est requis pour enregistrer.
  await page.locator(".modal--automation input").first().fill("Notification sortante");
  await page.getByTestId("automation-form-save").click();
  await expect.poll(async () => (await callsFor(page, "automation_save")).length).toBe(1);
  expect((await callsFor(page, "automation_save"))[0].args.automation).toMatchObject({
    actionKind: "webhook",
    actionConfig: { url: "https://example.test/hook" },
  });
  await expect
    .poll(async () => (await callsFor(page, "automation_outgoing_token_set")).length)
    .toBe(1);
  expect((await callsFor(page, "automation_outgoing_token_set"))[0].args).toMatchObject({
    id: "auto-outgoing-1",
    token: "jeton-secret",
  });
});

test("Documents — collections, filtre et étiquetage groupé", async ({ page }) => {
  await installMock(page, {
    documents: [
      {
        id: "doc-1",
        name: "guide.pdf",
        path: "/tmp/guide.pdf",
        kind: "pdf",
        size: 120_000,
        chars: 5000,
        pages: 4,
        title: "Guide",
        status: "ready",
        error: null,
        chunkCount: 8,
        embedModel: "nomic-embed-text",
        createdAt: 1_700_000_000_000,
        updatedAt: 1_700_000_000_000,
        indexedAt: 1_700_000_000_000,
        tags: ["travail"],
      },
      {
        id: "doc-2",
        name: "facture.pdf",
        path: "/tmp/facture.pdf",
        kind: "pdf",
        size: 80_000,
        chars: 2000,
        pages: 2,
        title: "Facture",
        status: "ready",
        error: null,
        chunkCount: 3,
        embedModel: "nomic-embed-text",
        createdAt: 1_700_000_000_000,
        updatedAt: 1_700_000_000_000,
        indexedAt: 1_700_000_000_000,
        tags: ["perso"],
      },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Documents" }).click();
  await expect(page.getByText("guide.pdf")).toBeVisible();
  await page.getByTestId("documents-tag-filter").selectOption("travail");
  await expect(page.getByText("guide.pdf")).toBeVisible();
  await expect(page.getByText("facture.pdf")).toHaveCount(0);
  await page.getByTestId("documents-tag-filter").selectOption("all");
  await page.getByTestId("documents-select-doc-2").click();
  await page.getByTestId("documents-bulk-tag").click();
  await page.getByTestId("documents-tag-input").fill("urgent");
  await page.getByTestId("documents-tag-add").click();
  await expect.poll(async () => (await callsFor(page, "documents_bulk_tag")).length).toBe(1);
  expect((await callsFor(page, "documents_bulk_tag"))[0].args).toMatchObject({
    documentIds: ["doc-2"],
    tags: ["urgent"],
    action: "add",
  });
  await expect(page.locator(".document-tag", { hasText: "urgent" })).toBeVisible();
});

test("Comparateur — deux modèles en parallèle puis conversation", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.getByTestId("topbar-compare").click();
  const dialog = page.getByTestId("compare-dialog");
  await expect(dialog).toBeVisible();
  await dialog.getByTestId("compare-prompt").fill("Explique le RAG local");
  await expect(dialog.getByTestId("compare-target-a")).not.toHaveValue("");
  await expect(dialog.getByTestId("compare-target-b")).not.toHaveValue("");
  await dialog.getByTestId("compare-start").click();
  await expect(dialog.getByTestId("compare-pane-a")).toContainText("Réponse A au prompt");
  await expect(dialog.getByTestId("compare-pane-b")).toContainText("Réponse B au prompt");
  await expect(dialog.getByTestId("compare-pane-a")).toContainText("Latence 120 ms");
  await dialog.getByTestId("compare-continue-a").click();
  await expect
    .poll(async () => (await callsFor(page, "model_compare_save_session")).length)
    .toBe(1);
  expect((await callsFor(page, "model_compare_save_session"))[0].args).toMatchObject({
    prompt: "Explique le RAG local",
    content: "Réponse A au prompt",
  });
  await expect(dialog).toHaveCount(0);
});
