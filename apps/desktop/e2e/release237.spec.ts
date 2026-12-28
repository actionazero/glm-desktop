//! Suite E2E du lot 2.37.0 : modèles de plans et demandes API headless,
//! édition du stockage plugins, recherche Documents enrichie et compaction.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

interface Scenario {
  preview?: Record<string, unknown>;
  created?: Record<string, unknown>;
  templates?: Array<Record<string, unknown>>;
  requests?: Array<Record<string, unknown>>;
  plugins?: Array<Record<string, unknown>>;
  documents?: Array<Record<string, unknown>>;
  hits?: Array<Record<string, unknown>>;
  chunkContent?: string;
}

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
      let templates = [...(scenario.templates ?? [])];
      let requests = [...(scenario.requests ?? [])];
      const doctor = {
        databaseBytes: 3_000_000,
        integrityOk: true,
        schemaVersion: 45,
        counts: {
          sessions: 1,
          messages: 4,
          bots: 0,
          subagentTemplates: 0,
          customAgents: 0,
          documents: scenario.documents?.length ?? 0,
          documentChunks: 1,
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
              tasksTotal: 1,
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
          return { verdict: "approve", summary: "Critique relancée", issues: [] };
        }
        if (cmd === "mission_start_with_plan" || cmd === "mission_start") {
          started = true;
          return scenario.created;
        }
        if (cmd === "mission_lessons_list" || cmd === "mission_impacted_tests") return [];
        if (cmd === "mission_template_list") return templates;
        if (cmd === "mission_template_save") {
          const input = args as Record<string, unknown>;
          const saved = {
            id: `tpl-${templates.length + 1}`,
            name: input.name,
            goal: input.goal,
            acceptance: input.acceptance ?? "",
            requiresVerification: input.requiresVerification,
            plan: input.plan,
            critique: input.critique ?? null,
            createdAt: Date.now(),
          };
          templates = [saved, ...templates];
          return saved;
        }
        if (cmd === "mission_template_delete") {
          templates = templates.filter((entry) => entry.id !== args.id);
          return true;
        }
        if (cmd === "mission_requests_list") return requests;
        if (cmd === "mission_request_cancel") {
          requests = requests.map((entry) =>
            entry.id === args.id
              ? { ...entry, status: "canceled", processedAt: Date.now() }
              : entry,
          );
          return requests.find((entry) => entry.id === args.id);
        }

        if (cmd === "plugins_list") return scenario.plugins ?? [];
        if (cmd === "plugin_ui_views") return [];

        if (cmd === "documents_list") return scenario.documents ?? [];
        if (cmd === "documents_stats") {
          return {
            documents: scenario.documents?.length ?? 0,
            chunks: 1,
            embeddedChunks: 1,
            corpusBytes: 120_000,
            quotaBytes: 512_000_000,
            databaseBytes: 900_000,
          };
        }
        if (cmd === "documents_search") return scenario.hits ?? [];
        if (cmd === "documents_chunk") {
          return scenario.chunkContent ?? "Le marsupial bondit dans la forêt.";
        }
        if (cmd === "documents_open_path" || cmd === "documents_reindex") return null;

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
      const clipboardWrites: string[] = [];
      try {
        Object.defineProperty(navigator, "clipboard", {
          configurable: true,
          value: {
            writeText: async (text: string) => {
              clipboardWrites.push(text);
            },
          },
        });
      } catch {
        // API clipboard indisponible dans ce contexte.
      }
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
      (window as unknown as Record<string, unknown>).__glmRelease237 = {
        calls,
        clipboardWrites,
      };
    },
    { scenario },
  );
}

async function callsFor(page: Page, cmd: string): Promise<MockCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmRelease237?: { calls: MockCall[] } }).__glmRelease237;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

async function clipboardWrites(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const hook = (window as unknown as { __glmRelease237?: { clipboardWrites: string[] } })
      .__glmRelease237;
    return hook?.clipboardWrites ?? [];
  });
}

function missionDetail(cost: Record<string, unknown>, goal: string) {
  return {
    id: "mission-new-e2e",
    parentSession: "s1",
    repo: "/repo/e2e",
    providerId: null,
    model: null,
    goal,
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
  };
}

const COST = {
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

test("Missions — modèles de plans, édition complète et demandes API headless", async ({ page }) => {
  await installMock(page, {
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
    created: missionDetail(COST, "Corriger le bug E2E"),
    requests: [
      {
        id: "req-e2e-1",
        repo: "/repo/e2e",
        goal: "Mission API E2E",
        acceptance: "",
        verifyCommand: null,
        budgetUsd: null,
        status: "queued",
        missionId: null,
        error: null,
        createdAt: 1_700_000_000_000,
        processedAt: null,
      },
      {
        id: "req-e2e-2",
        repo: "/repo/e2e",
        goal: "Mission API terminée",
        acceptance: "",
        verifyCommand: null,
        budgetUsd: null,
        status: "accepted",
        missionId: "mission-9",
        error: null,
        createdAt: 1_700_000_000_000,
        processedAt: 1_700_000_002_000,
      },
    ],
  });
  await page.setViewportSize({ width: 1366, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Missions" }).click();
  await expect(page.getByTestId("mission-api-request-req-e2e-1")).toContainText("Mission API E2E");
  await page.getByTestId("mission-api-cancel-req-e2e-1").click();
  await expect(page.getByTestId("mission-api-request-req-e2e-1")).toContainText("Annulée");
  await expect(page.getByTestId("mission-api-request-req-e2e-2")).toContainText("Acceptée");

  await page.getByTestId("mission-plan-preview-open").click();
  const dialog = page.getByTestId("mission-plan-preview");
  await dialog.getByTestId("plan-preview-goal").fill("Corriger le bug E2E");
  await dialog.getByTestId("plan-preview-repo").fill("/repo/e2e");
  await dialog.getByTestId("plan-preview-run").click();
  await expect(dialog.getByTestId("plan-preview-result")).toBeVisible();
  await dialog.getByTestId("plan-preview-files-t1").fill("src/a.rs, README.md");
  await dialog.getByTestId("plan-preview-duplicate-t1").click();
  await expect(dialog.getByTestId("plan-preview-task-t2")).toBeVisible();
  await dialog.getByTestId("plan-preview-depends-t1").fill("t2");
  await dialog.getByTestId("plan-preview-depends-t2").fill("t1");
  await expect(dialog.getByTestId("plan-preview-invalid")).toContainText("Cycle");
  await expect(dialog.getByTestId("plan-preview-launch")).toBeDisabled();
  await dialog.getByTestId("plan-preview-reset").click();
  await expect(dialog.getByTestId("plan-preview-task-t2")).toHaveCount(0);
  await expect(dialog.getByTestId("plan-preview-files-t1")).toHaveValue("src/lib.rs");

  await dialog.getByTestId("plan-preview-template-name").fill("Modèle E2E");
  await dialog.getByTestId("plan-preview-template-save").click();
  await expect(dialog.getByTestId("mission-template-tpl-1")).toContainText("Modèle E2E");
  await dialog.getByTestId("template-load-tpl-1").click();
  await expect(dialog.getByTestId("plan-preview-template-notice")).toContainText("chargé");
  await dialog.getByTestId("template-delete-tpl-1").click();
  await expect(dialog.getByTestId("mission-template-tpl-1")).toHaveCount(0);
  const saved = await callsFor(page, "mission_template_save");
  expect(saved[0]?.args).toMatchObject({
    name: "Modèle E2E",
    goal: "Corriger le bug E2E",
    requiresVerification: true,
  });
});

test("Plugins — édition, ajout de clés et purge des namespaces orphelins", async ({ page }) => {
  await installMock(page, {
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
    window.localStorage.setItem("glm-plugin-storage:plugin-old:legacy", "x");
  });
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Plugins" }).click();
  await page.getByTestId("plugin-edit-key-plugin-gallery-theme").click();
  await page.getByTestId("plugin-edit-value-plugin-gallery-theme").fill("light");
  await page.getByTestId("plugin-save-key-plugin-gallery-theme").click();
  await expect
    .poll(async () =>
      page.evaluate(() => window.localStorage.getItem("glm-plugin-storage:plugin-gallery:theme")),
    )
    .toBe("light");
  await page.getByTestId("plugin-new-key-plugin-gallery").fill("lang");
  await page.getByTestId("plugin-new-value-plugin-gallery").fill("fr");
  await page.getByTestId("plugin-add-key-plugin-gallery").click();
  await expect
    .poll(async () =>
      page.evaluate(() => window.localStorage.getItem("glm-plugin-storage:plugin-gallery:lang")),
    )
    .toBe("fr");
  await page.getByTestId("plugin-purge-orphans").click();
  await expect
    .poll(async () =>
      page.evaluate(() => window.localStorage.getItem("glm-plugin-storage:plugin-old:legacy")),
    )
    .toBeNull();
  await expect
    .poll(async () =>
      page.evaluate(() => window.localStorage.getItem("glm-plugin-storage:plugin-gallery:lang")),
    )
    .toBe("fr");
  await expect(page.locator(".settings-notice")).toContainText("orphelin");
});

test("Documents — filtre ce document, historique, extrait surligné et référence", async ({
  page,
}) => {
  await installMock(page, {
    documents: [
      {
        id: "doc-1",
        name: "guide.pdf",
        path: "/home/azero/Documents/guide.pdf",
        kind: "pdf",
        size: 120_000,
        chars: 42_000,
        pages: 12,
        title: "Guide RAG",
        status: "ready",
        error: null,
        chunkCount: 1,
        embedModel: "nomic-embed-text",
        createdAt: 1_700_000_000_000,
        updatedAt: 1_700_000_100_000,
        indexedAt: 1_700_000_100_000,
      },
    ],
    hits: [
      {
        chunkId: "chunk-1",
        documentId: "doc-1",
        name: "guide.pdf",
        path: "/home/azero/Documents/guide.pdf",
        seq: 2,
        content: "Le marsupial bondit dans la forêt.",
        section: "Faune",
        page: 3,
        score: 0.42,
        cosine: 0.91,
        origin: "hybride",
      },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Documents" }).click();
  await page.getByPlaceholder("Rechercher dans les documents…").fill("marsupial");
  await page
    .locator(".documents-search")
    .getByRole("button", { name: /Rechercher/ })
    .click();
  const result = page.getByTestId("documents-result-chunk-1");
  await expect(result).toBeVisible();
  await expect(result.locator("mark")).toHaveText("marsupial");
  await result.click();
  await expect(page.getByTestId("document-citation-excerpt")).toContainText(
    "Le marsupial bondit dans la forêt.",
  );
  await expect(page.getByTestId("document-citation-excerpt").locator("mark")).toHaveText(
    "marsupial",
  );
  await page.getByTestId("document-citation-copy-ref").click();
  await expect
    .poll(async () => (await clipboardWrites(page))[0])
    .toBe("guide.pdf · page 3 · Faune · chunk #3");
  await expect(page.getByTestId("document-citation-copy-ref")).toContainText("Référence copiée");
  await expect(page.getByTestId("documents-scope-toggle")).toBeEnabled();
  await page.getByTestId("documents-scope-toggle").check();
  await page.getByTestId("documents-topk").selectOption("20");
  await page.getByPlaceholder("Rechercher dans les documents…").fill("forêt");
  await page
    .locator(".documents-search")
    .getByRole("button", { name: /Rechercher/ })
    .click();
  await expect
    .poll(async () => (await callsFor(page, "documents_search"))[1]?.args)
    .toEqual({ query: "forêt", topK: 20, documentId: "doc-1", kind: null, tag: null });
  await expect(page.getByTestId("documents-search-history")).toContainText("forêt");
  await expect(page.getByTestId("documents-search-history")).toContainText("marsupial");
});

test("Données — rapport détaillé de compaction avec sauvegarde et WAL", async ({ page }) => {
  await installMock(page, {});
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Données", exact: true }).click();
  await page.getByTestId("data-compact-button").click();
  const details = page.getByTestId("data-compact-details");
  await expect(details).toContainText("/tmp/glm/backups/glm-precompact-1.db");
  await expect(details).toContainText("Durée : 240 ms");
  await expect(details).toContainText("WAL : 4 ko → 0 o");
  await expect(details).toContainText("checkpoint WAL effectué");
});
