//! Suite E2E du lot 2.42.0 : raccourcis personnalisables, centre de stockage,
//! Studio recherche/remplacement, capture web Documents et accueil Reprendre.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

interface Scenario {
  documents?: Array<Record<string, unknown>>;
}

async function installMock(page: Page, scenario: Scenario = {}) {
  await page.addInitScript(
    ({ scenario }) => {
      const calls: MockCall[] = [];
      const callbacks = new Map<number, (event: Record<string, unknown>) => void>();
      const listeners = new Map<string, number[]>();
      let callbackId = 1;
      let listenerId = 1;
      const settings: Record<string, string> = {};
      let documents = [...(scenario.documents ?? [])];
      const storageEntries = [
        { id: "database", label: "Base SQLite", bytes: 3_000_000, items: 1, purgeable: false },
        { id: "embeddingCache", label: "Cache", bytes: 2_000_000, items: 12, purgeable: true },
        { id: "codeIndex", label: "Code", bytes: 500_000, items: 40, purgeable: true },
      ];
      const sessions = [
        {
          id: "sess-1",
          title: "Conversation récente",
          model: "gemma4:e2b",
          botId: "glm",
          createdAt: 1_700_000_000_000,
          updatedAt: 1_700_000_000_000,
          pinnedAt: null,
          archivedAt: null,
        },
      ];
      const mission = {
        id: "m-run",
        goal: "Mission en cours",
        status: "running",
        createdAt: 1_700_000_000_000,
        updatedAt: 1_700_000_000_000,
        finishedAt: null,
        tasksDone: 0,
        tasksTotal: 2,
        tasksFailed: 0,
        tasksReplaced: 0,
        verificationPassed: null,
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
        error: null,
      };
      const scheduled = {
        id: "sched-home",
        goal: "Mission planifiée accueil",
        repo: "/repo/e2e",
        acceptance: "",
        verifyCommand: null,
        budgetUsd: null,
        plan: { tasks: [], integrationStrategy: "" },
        critique: null,
        runAt: 1_800_000_000_000,
        status: "pending",
        missionId: null,
        error: null,
        createdAt: 1_700_000_000_000,
        updatedAt: 1_700_000_000_000,
      };
      const counts = {
        sessions: 1,
        messages: 1,
        bots: 1,
        subagentTemplates: 0,
        customAgents: 0,
        documents: 1,
        documentChunks: 2,
        automations: 0,
        prompts: 0,
        settings: 1,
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
        schemaVersion: 50,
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
      const emitEvent = (event: string, payload: unknown) => {
        for (const handlerId of listeners.get(event) ?? []) {
          const callback = callbacks.get(handlerId);
          if (callback) callback({ event, id: handlerId, payload });
        }
      };
      void emitEvent;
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
            version: "2.42.0",
            tauriVersion: "2",
            dataDir: "/home/e2e/.local/share/glm-desktop",
            platform: "linux",
            arch: "x86_64",
            debug: true,
          };
        }
        if (cmd === "get_settings") return { ...settings };
        if (cmd === "set_setting") {
          const key = String(args.key ?? "");
          const value = String(args.value ?? "");
          settings[key] = value;
          return null;
        }
        if (cmd === "get_working_dir") return "/repo/e2e";
        if (cmd === "hardware_info" || cmd === "get_session_summary") return null;
        if (cmd === "cost_report") {
          return {
            generatedAt: 1_700_000_000_000,
            windowDays: 30,
            windowStartMs: 1_699_000_000_000,
            total30dUsd: 1.25,
            totals: {
              chatUsd: 1.25,
              fleetUsd: 0,
              subagentsUsd: 0,
              orchestrationUsd: 0,
              totalUsd: 1.25,
            },
            byDay: [
              {
                date: "2026-12-28",
                chatUsd: 1.25,
                fleetUsd: 0,
                subagentsUsd: 0,
                orchestrationUsd: 0,
                totalUsd: 1.25,
              },
            ],
            byProvider: [],
            monthTotalUsd: 1.25,
            monthByProvider: [],
          };
        }
        if (cmd === "daily_budget_status") {
          return {
            enabled: true,
            budgetUsd: 5,
            spentTodayUsd: 1.25,
            ratio: 0.25,
            level: "ok",
          };
        }
        if (cmd === "check_update") return { available: false };
        if (cmd === "list_providers" || cmd === "list_bots") return [];
        if (cmd === "ollama_models") {
          return { reachable: true, baseUrl: "", models: [], error: null };
        }
        if (cmd === "list_sessions") return sessions;
        if (
          cmd === "list_messages" ||
          cmd === "list_tool_calls" ||
          cmd === "session_injected_memories"
        )
          return [];
        if (cmd === "message_rag_sources") return [];
        if (cmd === "list_recent_dirs") return [];
        if (cmd === "app_lock_status") {
          return { enabled: false, configured: false, idleMinutes: 15 };
        }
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
        if (cmd === "documents_tags_list") return [];
        if (cmd === "documents_ingest_url") {
          const url = String(args.url ?? "");
          const created = {
            id: "doc-web-1",
            name: "Article capturé",
            path: "/home/e2e/.local/share/glm-desktop/web-documents/abc.md",
            kind: "text",
            size: 4200,
            chars: 4000,
            pages: null,
            title: "Article capturé",
            status: "ready",
            error: null,
            chunkCount: 3,
            embedModel: "nomic-embed-text",
            createdAt: 1_700_000_000_000,
            updatedAt: 1_700_000_000_000,
            indexedAt: 1_700_000_000_000,
            sourceUrl: url,
            tags: [],
          };
          documents = [created, ...documents.filter((doc) => doc.id !== created.id)];
          return created;
        }
        if (cmd === "open_external_url") return null;
        if (cmd === "storage_report") {
          return {
            generatedAt: 1_700_000_000_000,
            dataDir: "/home/e2e/.local/share/glm-desktop",
            totalBytes: storageEntries.reduce((sum, entry) => sum + entry.bytes, 0),
            freeBytes: 50_000_000_000,
            entries: storageEntries,
          };
        }
        if (cmd === "storage_purge") {
          const kind = String(args.kind ?? "");
          if (kind === "embeddings") {
            const target = storageEntries.find((entry) => entry.id === "embeddingCache");
            if (target) {
              target.bytes = 0;
              target.items = 0;
            }
          }
          return { kind, removedFiles: 0, removedRows: 12, freedBytes: 2_000_000 };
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
        if (cmd === "maintenance_snapshots_list") return [];
        if (cmd === "approvals_list") return { approvals: [], tools: [] };
        if (cmd === "studio_list_dir") {
          return { root: "/repo/e2e", path: "", entries: [], truncated: false };
        }
        if (cmd === "studio_git_available") return false;
        if (cmd === "studio_search_content") {
          return {
            query: "foo",
            matches: [
              {
                path: "src/main.rs",
                line: 3,
                column: 5,
                preview: "let foo = 1;",
                matched: "foo",
              },
              {
                path: "src/lib.rs",
                line: 8,
                column: 1,
                preview: "foo();",
                matched: "foo",
              },
            ],
            filesScanned: 4,
            filesMatched: 2,
            truncated: false,
          };
        }
        if (cmd === "studio_replace_content") {
          return { files: ["src/main.rs", "src/lib.rs"], replacements: 2 };
        }
        if (cmd === "missions_list") return [mission];
        if (cmd === "mission_schedule_list") return [scheduled];
        if (cmd === "mission_requests_list") return [];
        if (cmd === "studio_git_status" || cmd === "studio_git_log") return null;
        if (cmd.startsWith("list_") || cmd.endsWith("_list")) return [];
        return null;
      };
      try {
        Object.defineProperty(navigator, "clipboard", {
          configurable: true,
          value: {
            writeText: async () => undefined,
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
      (window as unknown as Record<string, unknown>).__glmRelease242 = { calls, settings };
    },
    { scenario },
  );
}

async function callsFor(page: Page, cmd: string): Promise<MockCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmRelease242?: { calls: MockCall[] } }).__glmRelease242;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

test("Raccourcis — remappage de la palette, persistance et utilisation globale", async ({
  page,
}) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page
    .locator(".settings-nav")
    .getByRole("button", { name: "Raccourcis", exact: true })
    .click();
  await page.getByTestId("shortcut-edit-palette").click();
  const capture = page.getByTestId("shortcut-capture");
  await capture.focus();
  await page.keyboard.press("Control+Alt+k");
  await expect
    .poll(
      async () =>
        (await callsFor(page, "set_setting")).filter(
          (call) => call.args.key === "shortcuts.palette",
        ).length,
    )
    .toBe(1);
  expect(
    (await callsFor(page, "set_setting")).find((call) => call.args.key === "shortcuts.palette")
      ?.args,
  ).toMatchObject({ key: "shortcuts.palette", value: "Mod+Alt+K" });
  await expect(page.getByTestId("shortcut-row-palette")).toContainText("Ctrl + Alt + K");
  await page.locator(".sidebar-actions .new-chat-button").click();
  await page.keyboard.press("Control+k");
  await expect(page.locator(".palette")).toHaveCount(0);
  await page.keyboard.press("Control+Alt+k");
  await expect(page.locator(".palette")).toBeVisible();
});

test("Stockage — répartition, purge du cache d'embeddings et copie du rapport", async ({
  page,
}) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Données", exact: true }).click();
  const center = page.getByTestId("storage-center");
  await expect(center).toContainText("2.0 Mo");
  await page.getByTestId("storage-purge-embeddingCache").click();
  const confirm = page.locator('[role="alertdialog"]');
  await confirm.getByRole("button", { name: "Purger" }).click();
  await expect.poll(async () => (await callsFor(page, "storage_purge")).length).toBe(1);
  expect((await callsFor(page, "storage_purge"))[0].args).toMatchObject({ kind: "embeddings" });
  await expect(page.getByTestId("storage-entry-embeddingCache")).toContainText("0 o");
  await page.getByTestId("storage-copy").click();
});

test("Studio — recherche de contenu et remplacement global confirmé", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Studio" }).click();
  await expect(page.locator(".studio-view")).toBeVisible();
  await page.getByTestId("studio-search-replace-open").click();
  const dialog = page.getByTestId("studio-replace-dialog");
  await dialog.getByTestId("studio-replace-query").fill("foo");
  await dialog.getByTestId("studio-replace-value").fill("bar");
  await dialog.getByTestId("studio-replace-search").click();
  await expect(dialog.getByTestId("studio-replace-results")).toContainText("src/main.rs");
  await expect(dialog.getByTestId("studio-replace-summary")).toContainText("2 résultat(s)");
  await dialog.getByTestId("studio-replace-all").click();
  const confirm = page.locator('[role="alertdialog"]');
  await confirm.getByRole("button", { name: "Remplacer tout" }).click();
  await expect.poll(async () => (await callsFor(page, "studio_replace_content")).length).toBe(1);
  expect((await callsFor(page, "studio_replace_content"))[0].args).toMatchObject({
    query: "foo",
    replacement: "bar",
    paths: ["src/main.rs", "src/lib.rs"],
    approved: true,
  });
  await expect(dialog).toContainText("2 remplacement(s) dans 2 fichier(s)");
});

test("Documents — capture d'une URL, source affichée et ouverture externe", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Documents" }).click();
  await page.getByTestId("documents-add-url").click();
  await page.getByTestId("documents-url-input").fill("https://example.org/article");
  await page.getByTestId("documents-url-submit").click();
  await expect.poll(async () => (await callsFor(page, "documents_ingest_url")).length).toBe(1);
  expect((await callsFor(page, "documents_ingest_url"))[0].args).toMatchObject({
    url: "https://example.org/article",
  });
  await expect(page.locator(".document-name", { hasText: "Article capturé" })).toBeVisible();
  const source = page.getByTestId("document-source-doc-web-1");
  await expect(source).toContainText("https://example.org/article");
  await source.click();
  await expect.poll(async () => (await callsFor(page, "open_external_url")).length).toBe(1);
});

test("Accueil Reprendre — activité récente, action rapide et désactivation", async ({ page }) => {
  await installMock(page, {
    documents: [
      {
        id: "doc-home",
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
        tags: [],
      },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  const dashboard = page.getByTestId("home-dashboard");
  await expect(dashboard).toBeVisible();
  await expect(dashboard).toContainText("Conversation récente");
  await expect(dashboard).toContainText("Mission en cours");
  await expect(dashboard).toContainText("Mission planifiée accueil");
  await expect(dashboard).toContainText("guide.pdf");
  await expect(page.getByTestId("home-cost")).toContainText("$1.25");
  await page.getByTestId("home-compare").click();
  await expect(page.getByTestId("compare-dialog")).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "Fermer" }).click();
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page
    .locator(".settings-nav")
    .getByRole("button", { name: "Apparence", exact: true })
    .click();
  const toggle = page
    .locator(".setting-toggle", { hasText: "Tableau de bord « Reprendre »" })
    .getByRole("switch");
  await toggle.click();
  await page.locator(".sidebar-actions .new-chat-button").click();
  await expect(page.getByTestId("home-dashboard")).toHaveCount(0);
});
