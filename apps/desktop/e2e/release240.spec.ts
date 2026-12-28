//! Suite E2E du lot 2.40.0 : sessions épinglées/archivées, instructions de
//! projet AGENTS.md, dossiers surveillés, modèles Ollama et Doctor/support.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

async function installMock(page: Page, scenario: { workDir?: string; instructions?: string } = {}) {
  await page.addInitScript(
    ({ scenario }) => {
      const calls: MockCall[] = [];
      let callbackId = 1;
      const sessions = [
        {
          id: "s-active",
          title: "Conversation active",
          model: "gemma4:e2b",
          botId: "glm",
          createdAt: 1_700_000_000_000,
          updatedAt: 1_700_000_000_000,
          pinnedAt: null as number | null,
          archivedAt: null as number | null,
        },
        {
          id: "s-pinned",
          title: "Conversation épinglée",
          model: "gemma4:e2b",
          botId: "glm",
          createdAt: 1_700_000_000_000,
          updatedAt: 1_700_000_000_000,
          pinnedAt: 1_700_000_000_000,
          archivedAt: null,
        },
        {
          id: "s-archived",
          title: "Conversation archivée",
          model: "gemma4:e2b",
          botId: "glm",
          createdAt: 1_700_000_000_000,
          updatedAt: 1_700_000_000_000,
          pinnedAt: null,
          archivedAt: 1_700_000_000_000,
        },
      ];
      let folders = [
        {
          id: "folder-1",
          path: "/home/e2e/Documents/notes",
          enabled: true,
          createdAt: 1_700_000_000_000,
          lastScanAt: 1_700_000_000_000,
          lastAdded: 1,
          lastUpdated: 0,
          lastRemoved: 0,
          lastFailed: 0,
          lastError: null as string | null,
        },
      ];
      let instructionContent = scenario.instructions ?? "";
      const counts = {
        sessions: 3,
        messages: 12,
        bots: 1,
        subagentTemplates: 0,
        customAgents: 0,
        documents: 2,
        documentChunks: 6,
        automations: 0,
        prompts: 0,
        settings: 5,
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
        version: "2.40.0",
        checks: [
          {
            id: "app",
            label: "Application",
            status: "ok",
            detail: "GLM Desktop 2.40.0 · linux x86_64",
          },
          {
            id: "database",
            label: "Base SQLite",
            status: "ok",
            detail: "schéma v48 · intégrité OK · 3.0 Mo",
          },
          {
            id: "ollama",
            label: "Ollama",
            status: "ok",
            detail: "1 modèle · 4.6 Go",
          },
        ],
        markdown: "# Rapport de support GLM Desktop\n\n### [OK] Application\nGLM Desktop 2.40.0\n",
        json: "{}",
      };
      const modelStatus = {
        baseUrl: "http://127.0.0.1:11434",
        reachable: true,
        models: [
          {
            name: "gemma4:e2b",
            size: 4_600_000_000,
            parameterSize: "2.3B",
            quantization: "Q4_K_M",
            family: "gemma4",
            contextLength: 32768,
            vision: false,
            tools: true,
            modifiedAt: "2026-01-02T10:00:00Z",
          },
        ],
        totalBytes: 4_600_000_000,
        error: null,
      };
      const instructionView = () => ({
        directory: scenario.workDir ?? "/repo/e2e",
        relativePath: ".glm/AGENTS.md",
        exists: instructionContent.trim().length > 0,
        content: instructionContent,
        bytes: instructionContent.length,
        updatedAt: 1_700_000_000_000,
        truncated: false,
      });
      const invoke = async (cmd: string, args: Record<string, unknown> = {}) => {
        calls.push({ cmd, args });
        if (cmd === "plugin:event|listen") return 1;
        if (cmd === "plugin:event|unlisten") return null;
        if (cmd === "app_info") {
          return {
            version: "2.40.0",
            tauriVersion: "2",
            dataDir: "/home/e2e/.local/share/glm-desktop",
            platform: "linux",
            arch: "x86_64",
            debug: true,
          };
        }
        if (cmd === "get_settings") return {};
        if (cmd === "set_setting") return null;
        if (cmd === "check_update") return { available: false };
        if (cmd === "list_providers") return [];
        if (cmd === "ollama_models")
          return { reachable: true, baseUrl: "", models: [], error: null };
        if (cmd === "cost_report" || cmd === "hardware_info") return null;
        if (cmd === "get_working_dir") return scenario.workDir ?? "/repo/e2e";
        if (cmd === "list_recent_dirs") return [];
        if (cmd === "project_instructions_get") return instructionView();
        if (cmd === "project_instructions_save") {
          instructionContent = String(args.content ?? "");
          return instructionView();
        }
        if (cmd === "list_sessions") return sessions;
        if (
          cmd === "list_bots" ||
          cmd === "list_messages" ||
          cmd === "list_tool_calls" ||
          cmd === "message_rag_sources" ||
          cmd === "session_injected_memories" ||
          cmd === "get_session_summary"
        ) {
          return cmd === "get_session_summary" ? null : [];
        }
        if (cmd === "session_set_pinned") {
          const updated = sessions.find((entry) => entry.id === args.sessionId)!;
          updated.pinnedAt = args.pinned ? 1_700_000_000_500 : null;
          return updated;
        }
        if (cmd === "session_set_archived") {
          const updated = sessions.find((entry) => entry.id === args.sessionId)!;
          updated.archivedAt = args.archived ? 1_700_000_000_500 : null;
          return updated;
        }
        if (cmd === "documents_watch_list") return folders;
        if (cmd === "documents_watch_scan") {
          folders = folders.map((folder) => ({
            ...folder,
            lastScanAt: 1_700_000_100_000,
            lastAdded: folder.lastAdded + 2,
            lastUpdated: folder.lastUpdated + 1,
          }));
          return [
            {
              folderId: "folder-1",
              path: "/home/e2e/Documents/notes",
              added: 2,
              updated: 1,
              removed: 0,
              failed: 0,
              skipped: 2,
              truncated: false,
              error: null,
            },
          ];
        }
        if (cmd === "documents_watch_set_enabled") {
          const updated = { ...folders[0], enabled: Boolean(args.enabled) };
          folders = [updated];
          return updated;
        }
        if (cmd === "documents_watch_remove") {
          folders = [];
          return undefined;
        }
        if (cmd === "documents_stats") {
          return {
            documents: 2,
            chunks: 6,
            embeddedChunks: 6,
            corpusBytes: 240_000,
            quotaBytes: 512_000_000,
            databaseBytes: 900_000,
          };
        }
        if (cmd === "ollama_manager_status") return modelStatus;
        if (cmd === "ollama_pull_start") return undefined;
        if (cmd === "ollama_pull_cancel") return true;
        if (cmd === "ollama_model_delete") return undefined;
        if (cmd === "ollama_model_test") {
          return { ok: true, latencyMs: 37, response: "OK", error: null };
        }
        if (cmd === "data_doctor") return doctor;
        if (cmd === "support_report") return support;
        if (cmd === "documents_reindex") return { documents: [{ id: "d1" }], failed: [] };
        if (cmd === "plugin:dialog|save") return "/home/e2e/glm-support.md";
        if (cmd === "save_text_file") return String(args.path ?? "");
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
        if (cmd === "backup_age_identity_get" || cmd === "maintenance_snapshots_list") return [];
        if (cmd === "approvals_list") return { approvals: [], tools: [] };
        if (cmd === "retention_preview") {
          return {
            sessions: 0,
            messages: 0,
            auditEvents: 0,
            webhookDeliveries: 0,
            missionRequests: 0,
            images: 0,
          };
        }
        if (cmd.startsWith("list_") || cmd.endsWith("_list")) return [];
        return null;
      };
      const copied: string[] = [];
      try {
        Object.defineProperty(navigator, "clipboard", {
          configurable: true,
          value: {
            writeText: async (text: string) => {
              copied.push(text);
            },
          },
        });
      } catch {
        // clipboard indisponible
      }
      (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
        invoke,
        convertFileSrc: (path: string) => path,
        transformCallback: () => callbackId++,
        unregisterCallback: () => undefined,
        metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
      };
      (window as unknown as Record<string, unknown>).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
        unregisterListener: () => undefined,
      };
      (globalThis as unknown as Record<string, unknown>).isTauri = true;
      (window as unknown as Record<string, unknown>).__glmRelease240 = { calls, copied };
    },
    { scenario },
  );
}

async function callsFor(page: Page, cmd: string): Promise<MockCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmRelease240?: { calls: MockCall[] } }).__glmRelease240;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

test("Sessions — épinglage, archivage et recherche", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  const sidebar = page.locator(".sidebar-sessions");
  await expect(sidebar).toContainText("Conversation active");
  await expect(sidebar).toContainText("Conversation épinglée");
  await expect(sidebar).not.toContainText("Conversation archivée");
  await expect(sidebar.locator("section").first()).toContainText("Épinglées");

  await sidebar.getByRole("button", { name: /Archivées/ }).click();
  await expect(sidebar).toContainText("Conversation archivée");
  await expect(sidebar).not.toContainText("Conversation active");
  const archivedItem = sidebar.locator(".session-item", { hasText: "Conversation archivée" });
  await archivedItem.hover();
  await archivedItem.getByRole("button", { name: "Désarchiver la conversation" }).click();
  await expect.poll(async () => (await callsFor(page, "session_set_archived")).length).toBe(1);
  expect((await callsFor(page, "session_set_archived"))[0].args).toMatchObject({
    sessionId: "s-archived",
    archived: false,
  });

  await sidebar.getByRole("button", { name: /^Actives/ }).click();
  const activeItem = sidebar.locator(".session-item", { hasText: "Conversation active" });
  await activeItem.hover();
  await activeItem.getByRole("button", { name: "Épingler la conversation" }).click();
  await expect.poll(async () => (await callsFor(page, "session_set_pinned")).length).toBe(1);
  expect((await callsFor(page, "session_set_pinned"))[0].args).toMatchObject({
    sessionId: "s-active",
    pinned: true,
  });
  await expect(sidebar.locator("section").first()).toContainText("Épinglées");
});

test("Working dir — instructions de projet AGENTS.md", async ({ page }) => {
  await installMock(page, { workDir: "/repo/e2e", instructions: "Utiliser pnpm test." });
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await expect(page.locator(".working-dir-instructions-flag")).toBeVisible();
  await page.locator(".working-dir-pill").click();
  await expect(page.getByRole("menuitem", { name: /Instructions du projet/ })).toContainText(
    "AGENTS.md actif",
  );
  await page.getByRole("menuitem", { name: /Instructions du projet/ }).click();
  const editor = page.getByRole("textbox", { name: "Instructions du projet" });
  await expect(editor).toHaveValue("Utiliser pnpm test.");
  await editor.fill("Toujours lancer cargo test avant de livrer.");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect.poll(async () => (await callsFor(page, "project_instructions_save")).length).toBe(1);
  expect((await callsFor(page, "project_instructions_save"))[0].args).toMatchObject({
    directory: "/repo/e2e",
    content: "Toujours lancer cargo test avant de livrer.",
  });
  await expect(page.getByRole("dialog", { name: "Instructions du projet" })).toHaveCount(0);
});

test("Documents — dossiers surveillés et scan manuel", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page
    .locator(".settings-nav")
    .getByRole("button", { name: "Documents & RAG", exact: true })
    .click();
  await expect(page.locator(".watched-folder-card")).toContainText("notes");
  await page.getByRole("button", { name: "Analyser maintenant" }).click();
  await expect.poll(async () => (await callsFor(page, "documents_watch_scan")).length).toBe(1);
  expect((await callsFor(page, "documents_watch_scan"))[0].args).toMatchObject({
    folderId: "folder-1",
  });
  await expect(page.locator(".settings-notice")).toContainText("Scan terminé");
  await page.getByRole("button", { name: "Retirer" }).click();
  const confirm = page.locator('[role="alertdialog"]');
  await confirm.getByRole("button", { name: "Retirer" }).click();
  await expect.poll(async () => (await callsFor(page, "documents_watch_remove")).length).toBe(1);
});

test("Modèles Ollama — liste, test, téléchargement et annulation", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page
    .locator(".settings-nav")
    .getByRole("button", { name: "Modèles & Providers", exact: true })
    .click();
  const manager = page.getByTestId("model-manager");
  await expect(manager).toContainText("gemma4:e2b");
  await expect(manager).toContainText("4.6 Go");
  await manager.getByRole("button", { name: "Tester" }).first().click();
  await expect(manager).toContainText("OK en 37 ms");
  await manager.getByPlaceholder("Nom du modèle (ex. gemma4:e2b)").fill("qwen2.5-coder:7b");
  await manager.getByRole("button", { name: "Télécharger" }).first().click();
  await expect.poll(async () => (await callsFor(page, "ollama_pull_start")).length).toBe(1);
  expect((await callsFor(page, "ollama_pull_start"))[0].args).toMatchObject({
    model: "qwen2.5-coder:7b",
  });
  await expect(manager.getByTestId("model-pull-progress")).toBeVisible();
  await manager.getByRole("button", { name: "Annuler" }).click();
  await expect.poll(async () => (await callsFor(page, "ollama_pull_cancel")).length).toBe(1);
});

test("Doctor — contrôles de santé, rapport expurgé et réindexation", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Doctor" }).click();
  const dialog = page.locator('[role="dialog"]');
  await expect(dialog.getByTestId("doctor-checks")).toContainText("Base SQLite");
  await expect(dialog.getByTestId("doctor-checks")).toContainText("schéma v48");
  await dialog.getByRole("button", { name: "Copier le rapport" }).click();
  await expect(dialog).toContainText("Rapport de support copié");
  const copied = await page.evaluate(
    () => (window as unknown as { __glmRelease240: { copied: string[] } }).__glmRelease240.copied,
  );
  expect(copied[0]).toContain("# Rapport de support GLM Desktop");
  await dialog.getByRole("button", { name: "Exporter" }).click();
  await expect.poll(async () => (await callsFor(page, "save_text_file")).length).toBe(1);
  await dialog.getByRole("button", { name: "Réindexer les documents" }).click();
  await expect.poll(async () => (await callsFor(page, "documents_reindex")).length).toBe(1);
  await expect(dialog).toContainText("1 document(s) réindexé(s)");
});
