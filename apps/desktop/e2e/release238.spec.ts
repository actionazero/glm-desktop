//! Suite E2E du lot 2.38.0 : relance file headless, diff/modèles de plans,
//! journal webhook filtrable, Documents par type, portabilité plugins et favoris palette.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

interface Scenario {
  preview?: Record<string, unknown>;
  templates?: Array<Record<string, unknown>>;
  requests?: Array<Record<string, unknown>>;
  plugins?: Array<Record<string, unknown>>;
  documents?: Array<Record<string, unknown>>;
  hits?: Array<Record<string, unknown>>;
  automation?: Record<string, unknown>;
  deliveries?: Array<Record<string, unknown>>;
  paletteItems?: Array<Record<string, unknown>>;
}

async function installMock(page: Page, scenario: Scenario) {
  await page.addInitScript(
    ({ scenario }) => {
      const calls: MockCall[] = [];
      const callbacks = new Map<number, (...args: unknown[]) => void>();
      const listeners = new Map<string, number[]>();
      const clipboardWrites: string[] = [];
      let callbackId = 1;
      let listenerId = 1;
      let templates = [...(scenario.templates ?? [])];
      let requests = [...(scenario.requests ?? [])];
      const doctor = {
        databaseBytes: 3_000_000,
        integrityOk: true,
        schemaVersion: 46,
        counts: {
          sessions: 0,
          messages: 0,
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

        if (cmd === "missions_list") return [];
        if (cmd === "mission_plan_preview") return scenario.preview;
        if (cmd === "mission_detail") {
          return {
            id: args.id ?? "mission-9",
            parentSession: "s1",
            repo: "/repo/e2e",
            providerId: null,
            model: null,
            goal: "Mission liée",
            acceptance: "",
            verifyCommand: null,
            status: "running",
            createdAt: 1,
            updatedAt: 2,
            finishedAt: null,
            durationMs: 0,
            baseCommit: "abc",
            integrationWorktree: "/wt",
            integrationBranch: "glm/m",
            integrationCommit: null,
            integrationDiff: null,
            tasks: [],
            testReport: null,
            verification: null,
            report: null,
            error: null,
            replans: 0,
            cost: {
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
            },
            events: [],
            planCritique: null,
            review: null,
          };
        }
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
            createdAt: 1,
            updatedAt: 1,
            usageCount: 0,
            lastUsedAt: null,
          };
          templates = [saved, ...templates];
          return saved;
        }
        if (cmd === "mission_template_update") {
          const input = args as Record<string, unknown>;
          const existing = templates.find((item) => item.id === input.id) ?? templates[0];
          const updated = {
            ...existing,
            name: input.name,
            goal: input.goal,
            plan: input.plan,
            updatedAt: 2,
          };
          templates = templates.map((item) => (item.id === updated.id ? updated : item));
          return updated;
        }
        if (cmd === "mission_template_duplicate") {
          const source = templates.find((item) => item.id === args.id) ?? templates[0];
          const copy = {
            ...source,
            id: `tpl-${templates.length + 1}`,
            name: `${String(source.name)} (copie)`,
            usageCount: 0,
            lastUsedAt: null,
          };
          templates = [copy, ...templates];
          return copy;
        }
        if (cmd === "mission_template_mark_used") {
          const source = templates.find((item) => item.id === args.id);
          const used = { ...source, usageCount: 1, lastUsedAt: 1_700_000_000_000 };
          templates = templates.map((item) => (item.id === args.id ? used : item));
          return used;
        }
        if (cmd === "mission_template_delete") {
          templates = templates.filter((item) => item.id !== args.id);
          return true;
        }
        if (cmd === "mission_requests_list") {
          const status = typeof args.status === "string" ? args.status : null;
          return status ? requests.filter((entry) => entry.status === status) : requests;
        }
        if (cmd === "mission_request_cancel") {
          requests = requests.map((entry) =>
            entry.id === args.id ? { ...entry, status: "canceled", processedAt: 3 } : entry,
          );
          return requests.find((entry) => entry.id === args.id);
        }
        if (cmd === "mission_request_retry") {
          requests = requests.map((entry) =>
            entry.id === args.id
              ? { ...entry, status: "queued", error: null, processedAt: null }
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
            chunks: scenario.hits?.length ?? 0,
            embeddedChunks: scenario.hits?.length ?? 0,
            corpusBytes: 240_000,
            quotaBytes: 512_000_000,
            databaseBytes: 900_000,
          };
        }
        if (cmd === "documents_search") return scenario.hits ?? [];
        if (cmd === "documents_chunk") return "Le marsupial bondit dans la forêt.";
        if (cmd === "documents_open_path" || cmd === "documents_reindex") return null;

        if (cmd === "automations_list") return scenario.automation ? [scenario.automation] : [];
        if (cmd === "automation_webhook_status") {
          return { configuredPort: 38761, activePort: 38761, running: true, error: null };
        }
        if (cmd === "automation_webhook_info" && scenario.automation) {
          return {
            url: "http://127.0.0.1:38761/webhook/auto-webhook",
            configured: true,
            port: 38761,
            running: true,
            activePort: 38761,
            error: null,
            token: null,
          };
        }
        if (cmd === "automation_webhook_deliveries") return scenario.deliveries ?? [];
        if (cmd === "automation_webhook_replay_failures") {
          return { attempted: 2, succeeded: 1, failed: 1 };
        }
        if (cmd === "automation_webhook_deliveries_prune") return 2;
        if (cmd === "automation_runs_list") return [];
        if (cmd === "automation_profiles" || cmd === "connections_list" || cmd === "prompts_list")
          return [];

        if (cmd === "palette_search") {
          return {
            query: args.query ?? "",
            groups: [{ kind: "actions", items: scenario.paletteItems ?? [] }],
            total: scenario.paletteItems?.length ?? 0,
            tookMs: 1,
          };
        }
        if (cmd === "data_doctor") return doctor;
        if (cmd === "backup_sync_status") {
          return {
            configured: false,
            directory: "",
            machineId: "m",
            machineName: "M",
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
        if (cmd.startsWith("list_") || cmd.endsWith("_list") || cmd === "tools_catalog") return [];
        return null;
      };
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
        // clipboard indisponible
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
        metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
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
      (window as unknown as Record<string, unknown>).__glmRelease238 = { calls, clipboardWrites };
    },
    { scenario },
  );
}

async function callsFor(page: Page, cmd: string): Promise<MockCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmRelease238?: { calls: MockCall[] } }).__glmRelease238;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

const WEBHOOK_AUTOMATION = {
  id: "auto-webhook",
  name: "Hook local",
  description: "Webhook E2E",
  prompt: "But",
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

test("Missions — diff de plan, mise à jour/duplication de modèle et relance de demande API", async ({
  page,
}) => {
  await installMock(page, {
    preview: {
      goal: "Corriger le bug",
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
    requests: [
      {
        id: "req-failed",
        repo: "/repo/e2e",
        goal: "Mission échouée",
        acceptance: "",
        verifyCommand: null,
        budgetUsd: null,
        status: "failed",
        missionId: null,
        error: "dépôt introuvable",
        createdAt: 1_700_000_000_000,
        processedAt: 1_700_000_001_000,
      },
      {
        id: "req-accepted",
        repo: "/repo/e2e",
        goal: "Mission liée",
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
  await expect(page.getByTestId("mission-api-request-req-failed")).toContainText(
    "dépôt introuvable",
  );
  await page.getByTestId("mission-api-retry-req-failed").click();
  await expect(page.getByTestId("mission-api-request-req-failed")).toContainText("En file");
  await expect
    .poll(async () => (await callsFor(page, "mission_request_retry"))[0]?.args)
    .toEqual({ id: "req-failed" });
  await page.getByTestId("mission-api-status-filter").selectOption("failed");
  await expect
    .poll(async () =>
      (await callsFor(page, "mission_requests_list")).some((call) => call.args.status === "failed"),
    )
    .toBeTruthy();
  await page.getByTestId("mission-api-status-filter").selectOption("all");
  await page.getByTestId("mission-api-open-req-accepted").click();
  await expect
    .poll(async () => (await callsFor(page, "mission_detail"))[0]?.args)
    .toEqual({ id: "mission-9" });

  await page.getByTestId("mission-plan-preview-open").click();
  const dialog = page.getByTestId("mission-plan-preview");
  await dialog.getByTestId("plan-preview-goal").fill("Corriger le bug");
  await dialog.getByTestId("plan-preview-repo").fill("/repo/e2e");
  await dialog.getByTestId("plan-preview-acceptance").fill("tests verts");
  await dialog.getByTestId("plan-preview-run").click();
  await expect(dialog.getByTestId("plan-preview-diff")).toContainText("Aucune modification");
  await dialog.getByTestId("plan-preview-files-t1").fill("src/a.rs");
  await expect(dialog.getByTestId("plan-preview-diff")).toContainText("périmètre fichiers");
  await dialog.getByTestId("plan-preview-template-name").fill("Modèle E2E");
  await dialog.getByTestId("plan-preview-template-save").click();
  await expect(dialog.getByTestId("mission-template-tpl-1")).toContainText("Modèle E2E");
  await dialog.getByTestId("plan-preview-template-name").fill("Modèle E2E renommé");
  await dialog.getByTestId("plan-preview-template-update").click();
  await expect(dialog.getByTestId("mission-template-tpl-1")).toContainText("Modèle E2E renommé");
  await expect
    .poll(async () => (await callsFor(page, "mission_template_update"))[0]?.args)
    .toMatchObject({ id: "tpl-1", name: "Modèle E2E renommé" });
  await dialog.getByTestId("template-duplicate-tpl-1").click();
  await expect(dialog.getByTestId("mission-template-tpl-2")).toContainText("(copie)");
  await dialog.getByTestId("template-load-tpl-1").click();
  await expect(dialog.getByTestId("template-usage-tpl-1")).toContainText("1 utilisation");
});

test("Webhooks — filtres, rejeu groupé des échecs, purge et copie", async ({ page }) => {
  await installMock(page, {
    automation: WEBHOOK_AUTOMATION,
    deliveries: [
      {
        id: 9,
        automationId: "auto-webhook",
        statusCode: 202,
        ok: true,
        runId: "run-ok",
        error: null,
        durationMs: 8,
        payloadBytes: 12,
        payload: '{"event":"push"}',
        createdAt: 1_800_000_000_000,
      },
      {
        id: 10,
        automationId: "auto-webhook",
        statusCode: 500,
        ok: false,
        runId: null,
        error: "échec",
        durationMs: 4,
        payloadBytes: 12,
        payload: '{"event":"fail"}',
        createdAt: 1_800_000_000_000,
      },
    ],
  });
  await page.setViewportSize({ width: 1366, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Automatisations" }).click();
  await page
    .locator(".automation-card-actions .icon-button")
    .filter({ has: page.locator("svg") })
    .nth(1)
    .click();
  await expect(page.getByTestId("webhook-delivery-10")).toBeVisible();
  await page.getByTestId("webhook-filter-status").selectOption("errors");
  await page.getByTestId("webhook-filter-period").selectOption("7d");
  await expect
    .poll(async () =>
      (await callsFor(page, "automation_webhook_deliveries")).some(
        (call) => call.args.ok === false && typeof call.args.sinceMs === "number",
      ),
    )
    .toBeTruthy();
  await page.getByTestId("webhook-replay-failures").click();
  await expect(page.getByTestId("webhook-test-result")).toContainText("1/2 réussis");
  await expect
    .poll(async () => (await callsFor(page, "automation_webhook_replay_failures"))[0]?.args)
    .toEqual({ id: "auto-webhook" });
  await page.getByTestId("webhook-prune").click();
  await expect(page.getByTestId("webhook-notice")).toContainText("2 livraison(s) purgée(s)");
  await expect
    .poll(async () => (await callsFor(page, "automation_webhook_deliveries_prune"))[0]?.args)
    .toEqual({ id: "auto-webhook", olderThanDays: 30 });
  await page.getByTestId("webhook-copy-id-9").click();
  await expect
    .poll(async () =>
      page.evaluate(
        () =>
          (window as unknown as { __glmRelease238?: { clipboardWrites: string[] } }).__glmRelease238
            ?.clipboardWrites ?? [],
      ),
    )
    .toContain("9");
  await page.getByTestId("webhook-copy-payload-9").click();
  await expect(page.getByTestId("webhook-copy-payload-9")).toContainText("Copié");
});

test("Documents — filtre par type, groupes et export Markdown", async ({ page }) => {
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
      {
        id: "doc-2",
        name: "notes.md",
        path: "/home/azero/Documents/notes.md",
        kind: "md",
        size: 2_000,
        chars: 1_200,
        pages: null,
        title: null,
        status: "ready",
        error: null,
        chunkCount: 1,
        embedModel: null,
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
      {
        chunkId: "chunk-2",
        documentId: "doc-2",
        name: "notes.md",
        path: "/home/azero/Documents/notes.md",
        seq: 0,
        content: "Note sur le marsupial.",
        section: null,
        page: null,
        score: 0.31,
        cosine: null,
        origin: "plein-texte",
      },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Documents" }).click();
  await page.getByTestId("documents-kind-filter").selectOption("md");
  await page.getByPlaceholder("Rechercher dans les documents…").fill("marsupial");
  await page
    .locator(".documents-search")
    .getByRole("button", { name: /Rechercher/ })
    .click();
  await expect
    .poll(async () => (await callsFor(page, "documents_search"))[0]?.args)
    .toEqual({ query: "marsupial", topK: 8, documentId: null, kind: "md", tag: null });
  await expect(page.getByTestId("documents-result-group-doc-1")).toContainText("guide.pdf");
  await expect(page.getByTestId("documents-result-group-doc-2")).toContainText("notes.md");
  const downloadPromise = page.waitForEvent("download");
  await page.getByTestId("documents-export-markdown").click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toBe("glm-documents-recherche.md");
  await page.getByTestId("documents-history-clear").click();
  await expect(page.getByTestId("documents-search-history")).toHaveCount(0);
  expect(
    await page.evaluate(() => window.localStorage.getItem("glm-documents-search-history")),
  ).toBeNull();
});

test("Plugins — import/export JSON du stockage namespacé", async ({ page }) => {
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
  });
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Plugins" }).click();
  await expect(page.getByTestId("plugin-storage-keys-plugin-gallery")).toContainText("theme");
  const downloadPromise = page.waitForEvent("download");
  await page.getByTestId("plugin-export-storage-plugin-gallery").click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toBe("plugin-storage-plugin-gallery.json");
  await page.getByTestId("plugin-import-mode-plugin-gallery").selectOption("replace");
  await page.getByTestId("plugin-import-storage-plugin-gallery").setInputFiles({
    name: "storage.json",
    mimeType: "application/json",
    buffer: Buffer.from(
      JSON.stringify({
        format: "glm-plugin-storage",
        version: 1,
        plugin: "plugin-gallery",
        entries: { lang: "fr", newKey: "value" },
      }),
    ),
  });
  await expect
    .poll(async () =>
      page.evaluate(() => window.localStorage.getItem("glm-plugin-storage:plugin-gallery:lang")),
    )
    .toBe("fr");
  await expect
    .poll(async () =>
      page.evaluate(() => window.localStorage.getItem("glm-plugin-storage:plugin-gallery:theme")),
    )
    .toBeNull();
  await expect(page.locator(".settings-notice")).toContainText("2 clé(s) importée(s)");
});

test("Palette — favoris, filtre et section Récents", async ({ page }) => {
  await installMock(page, {
    paletteItems: [
      {
        id: "action:toggle-theme",
        title: "Basculer le thème",
        subtitle: "Parcourir les thèmes",
        group: "actions",
        sessionId: null,
        messageId: null,
        target: "theme",
      },
      {
        id: "action:settings-voice",
        title: "Réglages : Voix",
        subtitle: "Ouvrir les réglages voix",
        group: "actions",
        sessionId: null,
        messageId: null,
        target: "settings:voice",
      },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.keyboard.press("Control+k");
  await expect(page.locator(".palette")).toBeVisible();
  await page.getByTestId("palette-favorite-action:settings-voice").click();
  await expect(page.locator(".palette")).toBeVisible();
  await page.getByTestId("palette-favorites-filter").click();
  await expect(page.locator(".palette-item")).toHaveCount(1);
  await expect(page.locator(".palette-item")).toContainText("Réglages : Voix");
  await page.getByTestId("palette-favorites-filter").click();
  await page.locator(".palette-item", { hasText: "Basculer le thème" }).first().click();
  await expect(page.locator(".palette")).toHaveCount(0);
  await page.keyboard.press("Control+k");
  await expect(page.locator('.palette-group[data-group="recent"]')).toContainText(
    "Basculer le thème",
  );
});
