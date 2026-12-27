//! Suite E2E du lot 2.39.0 : snapshots de maintenance, rétention des données,
//! sélection Documents, conditions webhook, modèles étiquetés et actions palette.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

interface Scenario {
  preview?: Record<string, unknown>;
  templates?: Array<Record<string, unknown>>;
  documents?: Array<Record<string, unknown>>;
  automation?: Record<string, unknown>;
  deliveries?: Array<Record<string, unknown>>;
  paletteGroups?: Array<Record<string, unknown>>;
  automationRecords?: Array<Record<string, unknown>>;
}

async function installMock(page: Page, scenario: Scenario) {
  await page.addInitScript(
    ({ scenario }) => {
      const calls: MockCall[] = [];
      const callbacks = new Map<number, (...args: unknown[]) => void>();
      const listeners = new Map<string, number[]>();
      let callbackId = 1;
      let listenerId = 1;
      let snapshots = [
        {
          name: "glm-precompact-1.db",
          kind: "precompact",
          bytes: 4096,
          createdAt: 1_700_000_000_000,
        },
        {
          name: "glm-pre-migration-v46-1.db",
          kind: "premigration",
          bytes: 2048,
          createdAt: 1_700_000_000_000,
        },
      ];
      let documents = [...(scenario.documents ?? [])];
      let templates = [...(scenario.templates ?? [])];
      const doctor = {
        databaseBytes: 3_000_000,
        integrityOk: true,
        schemaVersion: 47,
        counts: {
          sessions: 1,
          messages: 4,
          bots: 0,
          subagentTemplates: 0,
          customAgents: 0,
          documents: documents.length,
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
      const retentionCounts = {
        sessions: 2,
        messages: 5,
        auditEvents: 3,
        webhookDeliveries: 1,
        missionRequests: 4,
        images: 2,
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
        if (cmd === "maintenance_snapshots_list") return snapshots;
        if (cmd === "maintenance_snapshot_inspect") {
          return {
            info: snapshots.find((entry) => entry.name === args.name) ?? snapshots[0],
            inspection: {
              schemaVersion: 46,
              currentSchemaVersion: 47,
              integrityOk: true,
              olderSchema: true,
              newerSchema: false,
              counts: doctor.counts,
              conflicts: {},
            },
          };
        }
        if (cmd === "maintenance_snapshot_restore") {
          return { mode: "overwrite", schemaVersion: 47, counts: doctor.counts };
        }
        if (cmd === "maintenance_snapshot_delete") {
          snapshots = snapshots.filter((entry) => entry.name !== args.name);
          return true;
        }
        if (cmd === "maintenance_snapshot_export") return String(args.target ?? "");
        if (cmd === "approvals_list") return { approvals: [], tools: [] };
        if (cmd === "retention_preview") return retentionCounts;
        if (cmd === "retention_purge") return retentionCounts;

        if (cmd === "documents_list") return documents;
        if (cmd === "documents_stats") {
          return {
            documents: documents.length,
            chunks: 2,
            embeddedChunks: 2,
            corpusBytes: 240_000,
            quotaBytes: 512_000_000,
            databaseBytes: 900_000,
          };
        }
        if (cmd === "documents_reindex") return { documents, failed: [] };
        if (cmd === "documents_delete_many") {
          const ids = (args.documentIds as string[]) ?? [];
          documents = documents.filter((entry) => !ids.includes(String(entry.id)));
          return ids.length;
        }
        if (cmd === "documents_search") return [];
        if (cmd === "documents_open_path") return null;

        if (cmd === "automations_list") {
          return scenario.automation ? [scenario.automation] : (scenario.automationRecords ?? []);
        }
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
        if (cmd === "automation_save")
          return (args.automation ?? scenario.automation) as Record<string, unknown>;
        if (cmd === "automation_runs_list") return [];
        if (cmd === "automation_profiles" || cmd === "connections_list" || cmd === "prompts_list")
          return [];

        if (cmd === "missions_list") return [];
        if (cmd === "mission_requests_list") return [];
        if (cmd === "mission_plan_preview") return scenario.preview;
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
            tags: input.tags ?? [],
            createdAt: 1,
            updatedAt: 1,
            usageCount: 0,
            lastUsedAt: null,
          };
          templates = [saved, ...templates];
          return saved;
        }
        if (cmd === "mission_template_mark_used") {
          const input = args as Record<string, unknown>;
          const source = templates.find((entry) => entry.id === input.id) ?? templates[0];
          return { ...source, usageCount: 1, lastUsedAt: 1_700_000_000_000 };
        }
        if (cmd === "mission_start_with_plan") {
          return {
            id: "mission-direct",
            parentSession: "s1",
            repo: "/repo/e2e",
            providerId: null,
            model: null,
            goal: "Corriger le bug",
            acceptance: "tests verts",
            verifyCommand: "cargo test",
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
              subagentCalls: 0,
              orchestrationCalls: 0,
              subagentRuns: 0,
            },
            events: [],
            planCritique: null,
            review: null,
          };
        }

        if (cmd === "palette_search") {
          return {
            query: args.query ?? "",
            groups: scenario.paletteGroups ?? [],
            total: 2,
            tookMs: 1,
          };
        }
        if (cmd === "automation_run_now") return null;
        if (cmd === "automations_list" && scenario.automationRecords)
          return scenario.automationRecords;
        if (cmd === "subagent_profiles_list" || cmd === "tools_catalog") return [];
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
      (window as unknown as Record<string, unknown>).__glmRelease239 = { calls };
    },
    { scenario },
  );
}

async function callsFor(page: Page, cmd: string): Promise<MockCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmRelease239?: { calls: MockCall[] } }).__glmRelease239;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

test("Données — snapshots de maintenance et rétention des données", async ({ page }) => {
  await installMock(page, {});
  await page.setViewportSize({ width: 1366, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Confidentialité" }).click();
  const preview = page.getByTestId("retention-preview");
  await expect(preview).toContainText("À purger");
  await page.getByTestId("retention-sessions").fill("30");
  await expect
    .poll(async () =>
      (await callsFor(page, "retention_preview")).some(
        (call) => (call.args.policy as Record<string, unknown>)?.sessionsDays === 30,
      ),
    )
    .toBeTruthy();
  await page.getByTestId("retention-purge").click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Purger maintenant" }).click();
  await expect(page.locator(".settings-notice")).toContainText("élément(s) purgé(s)");
  await expect
    .poll(async () => (await callsFor(page, "retention_purge"))[0]?.args)
    .toMatchObject({ policy: { sessionsDays: 30 } });

  await page.locator(".settings-nav").getByRole("button", { name: "Données", exact: true }).click();
  await expect(page.getByTestId("snapshot-glm-precompact-1.db")).toBeVisible();
  await page.getByTestId("snapshot-inspect-glm-precompact-1.db").click();
  const report = page.getByTestId("snapshot-inspect-report");
  await expect(report).toContainText("Intégrité : OK");
  await expect(report).toContainText("schéma v46 (actuel v47)");
  await page.getByTestId("snapshot-restore-glm-precompact-1.db").click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Restaurer" }).click();
  await expect
    .poll(async () => (await callsFor(page, "maintenance_snapshot_restore"))[0]?.args)
    .toEqual({ name: "glm-precompact-1.db" });
  await page.getByTestId("snapshot-delete-glm-pre-migration-v46-1.db").click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Supprimer" }).click();
  await expect(page.getByTestId("snapshot-glm-pre-migration-v46-1.db")).toHaveCount(0);
});

test("Documents — tri, filtre par statut et actions groupées", async ({ page }) => {
  await installMock(page, {
    documents: [
      {
        id: "doc-1",
        name: "a.pdf",
        path: "/tmp/a.pdf",
        kind: "pdf",
        size: 120_000,
        chars: 42_000,
        pages: 12,
        title: "Guide",
        status: "ready",
        error: null,
        chunkCount: 2,
        embedModel: "nomic-embed-text",
        createdAt: 1_700_000_000_000,
        updatedAt: 1_700_000_100_000,
        indexedAt: 1_700_000_100_000,
      },
      {
        id: "doc-2",
        name: "b.md",
        path: "/tmp/b.md",
        kind: "md",
        size: 2_000,
        chars: 1_000,
        pages: null,
        title: null,
        status: "failed",
        error: "OCR impossible",
        chunkCount: 0,
        embedModel: null,
        createdAt: 1_700_000_000_000,
        updatedAt: 1_700_000_100_000,
        indexedAt: null,
      },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Documents" }).click();
  await expect(page.getByText("a.pdf")).toBeVisible();
  await page.getByTestId("documents-sort").selectOption("size");
  await page.getByTestId("documents-status-filter").selectOption("failed");
  await expect(page.getByText("a.pdf")).toHaveCount(0);
  await expect(page.getByText("b.md")).toBeVisible();
  await page.getByTestId("documents-select-all").check();
  await expect(page.getByText("1 sélectionné(s)")).toBeVisible();
  await page.getByTestId("documents-reindex-selected").click();
  await expect
    .poll(async () => (await callsFor(page, "documents_reindex"))[0]?.args)
    .toEqual({ documentId: null, documentIds: ["doc-2"] });
  await page.getByTestId("documents-status-filter").selectOption("all");
  await page.getByTestId("documents-select-doc-1").check();
  await page.getByTestId("documents-delete-selected").click();
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: "Supprimer la sélection" })
    .click();
  await expect
    .poll(async () => (await callsFor(page, "documents_delete_many"))[0]?.args)
    .toEqual({ documentIds: ["doc-1"] });
  await expect(page.getByText("a.pdf")).toHaveCount(0);
});

test("Webhooks — conditions de déclenchement et motif ignoré", async ({ page }) => {
  await installMock(page, {
    automation: {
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
    },
    deliveries: [
      {
        id: 10,
        automationId: "auto-webhook",
        statusCode: 202,
        ok: true,
        runId: null,
        error: null,
        skippedReason: "ignoré par condition : event equals pull_request",
        durationMs: 2,
        payloadBytes: 18,
        payload: '{"event":"pull_request"}',
        createdAt: 1_800_000_000_000,
      },
    ],
  });
  await page.setViewportSize({ width: 1366, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Automatisations" }).click();
  await page.locator(".automation-card-actions .icon-button").nth(1).click();
  await expect(page.getByTestId("webhook-skipped-10")).toContainText("ignoré par condition");
  await expect(page.getByTestId("webhook-replay-10")).toHaveCount(0);
  await page.getByTestId("webhook-condition-add").click();
  await page.getByTestId("webhook-condition-path-0").fill("event");
  await page.getByTestId("webhook-condition-op-0").selectOption("equals");
  await page.getByTestId("webhook-condition-value-0").fill("push");
  await page.getByTestId("automation-form-save").click();
  await expect
    .poll(async () => (await callsFor(page, "automation_save"))[0]?.args)
    .toMatchObject({
      automation: {
        triggerConfig: {
          conditions: [{ path: "event", op: "equals", value: "push" }],
        },
      },
    });
});

test("Missions — étiquettes, import de bibliothèque et lancement direct", async ({ page }) => {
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
    templates: [
      {
        id: "tpl-init",
        name: "Alpha",
        goal: "But A",
        acceptance: "",
        requiresVerification: false,
        plan: {
          tasks: [
            {
              id: "t1",
              agentId: "codex",
              prompt: "Analyser",
              dependsOn: [],
              filesScope: [],
              acceptance: "",
            },
          ],
          integrationStrategy: "séquentiel",
        },
        critique: null,
        tags: ["rust"],
        createdAt: 1,
        updatedAt: 1,
        usageCount: 0,
        lastUsedAt: null,
      },
    ],
  });
  await page.setViewportSize({ width: 1366, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Missions" }).click();
  await page.getByTestId("mission-plan-preview-open").click();
  const dialog = page.getByTestId("mission-plan-preview");
  await dialog.getByTestId("plan-preview-goal").fill("Corriger le bug");
  await dialog.getByTestId("plan-preview-repo").fill("/repo/e2e");
  await dialog.getByTestId("plan-preview-acceptance").fill("tests verts");
  await dialog.getByTestId("plan-preview-verify").fill("cargo test");
  await dialog.getByTestId("plan-preview-run").click();
  await expect(dialog.getByTestId("mission-template-tpl-init")).toContainText("rust");
  await dialog.getByTestId("template-tag-filter").selectOption("rust");
  await expect(dialog.getByTestId("mission-template-tpl-init")).toBeVisible();
  await dialog.getByTestId("template-tag-filter").selectOption("all");
  await dialog.getByTestId("plan-preview-template-name").fill("Beta");
  await dialog.getByTestId("plan-preview-template-tags").fill("bug, hotfix");
  await dialog.getByTestId("plan-preview-template-save").click();
  await expect(dialog.getByTestId("mission-template-tpl-2")).toContainText("hotfix");
  await expect
    .poll(async () => (await callsFor(page, "mission_template_save"))[0]?.args)
    .toMatchObject({ name: "Beta", tags: ["bug", "hotfix"] });
  await dialog.getByTestId("template-launch-tpl-2").click();
  await expect
    .poll(async () => (await callsFor(page, "mission_start_with_plan"))[0]?.args)
    .toMatchObject({
      goal: "Corriger le bug",
      repo: "/repo/e2e",
      verifyCommand: "cargo test",
    });
});

test("Palette — lancement direct d'automatisation et actions rapides", async ({ page }) => {
  const paletteGroups = [
    {
      kind: "actions",
      items: [
        {
          id: "action:mission-requests",
          title: "File headless : 0 en file, 0 en échec",
          subtitle: "Ouvrir le panneau Demandes API dans Missions",
          group: "actions",
          sessionId: null,
          messageId: null,
          target: "missions-requests",
        },
        {
          id: "action:clear-documents-history",
          title: "Effacer l'historique des recherches Documents",
          subtitle: "Supprimer les recherches récentes",
          group: "actions",
          sessionId: null,
          messageId: null,
          target: "clear-documents-history",
        },
      ],
    },
    {
      kind: "automations",
      items: [
        {
          id: "automation:auto-1",
          title: "Veille E2E",
          subtitle: "Résumé quotidien",
          group: "automations",
          sessionId: null,
          messageId: null,
          target: "automations",
        },
      ],
    },
  ];
  await installMock(page, {
    paletteGroups,
    automationRecords: [
      {
        id: "auto-1",
        name: "Veille E2E",
        description: "Résumé quotidien",
        prompt: "Résume",
        profileId: null,
        triggerKind: "cron",
        triggerConfig: { expression: "0 8 * * *" },
        enabled: true,
        cursor: null,
        nextRunAt: null,
        lastRunAt: null,
        createdAt: 1,
        updatedAt: 2,
      },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(() => {
    window.localStorage.setItem("glm-documents-search-history", JSON.stringify(["marsupial"]));
  });
  await page.keyboard.press("Control+k");
  await expect(page.locator(".palette")).toBeVisible();
  await page.getByTestId("palette-run-automation:auto-1").click();
  await expect
    .poll(async () => (await callsFor(page, "automation_run_now"))[0]?.args)
    .toEqual({ id: "auto-1" });
  await expect(page.getByTestId("palette-action-message")).toContainText("Veille E2E");
  await page.locator(".palette-item", { hasText: "Effacer l'historique" }).click();
  await expect
    .poll(async () =>
      page.evaluate(() => window.localStorage.getItem("glm-documents-search-history")),
    )
    .toBeNull();
  await page.keyboard.press("Control+k");
  await page.locator(".palette-item", { hasText: "File headless" }).click();
  await expect(page.locator(".missions-view")).toBeVisible();
  await expect(page.getByTestId("mission-api-requests")).toBeVisible();
});
