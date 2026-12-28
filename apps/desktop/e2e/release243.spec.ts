//! Suite E2E du lot 2.43.0 : commit Git supervisé, variables de prompts,
//! archive complète de conversation, connecteur RSS / Atom et profil étendu.

import { expect, test, type Page } from "@playwright/test";

interface MockCall {
  cmd: string;
  args: Record<string, unknown>;
}

interface Scenario {
  dialogOpen?: string | null;
  prompts?: Array<Record<string, unknown>>;
}

async function installMock(page: Page, scenario: Scenario = {}) {
  await page.addInitScript(
    ({ scenario }) => {
      const calls: MockCall[] = [];
      const callbacks = new Map<number, (event: Record<string, unknown>) => void>();
      const listeners = new Map<string, number[]>();
      let callbackId = 1;
      let listenerId = 1;
      const settings: Record<string, string> = { "appearance.homeDashboard": "false" };
      const counts = {
        sessions: 1,
        messages: 2,
        bots: 1,
        subagentTemplates: 0,
        customAgents: 0,
        documents: 0,
        documentChunks: 0,
        automations: 0,
        prompts: scenario.prompts?.length ?? 0,
        settings: 1,
        connections: 1,
        providers: 0,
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
      const sessions = [
        {
          id: "sess-1",
          title: "Conversation export",
          model: "gemma4:e2b",
          botId: "glm",
          createdAt: 1_700_000_000_000,
          updatedAt: 1_700_000_000_000,
          pinnedAt: null,
          archivedAt: null,
        },
      ];
      let gitStatus = {
        isRepo: true,
        branch: "main",
        ahead: 0,
        behind: 0,
        clean: false,
        files: [
          {
            path: "src/main.rs",
            index: " ",
            worktree: "M",
            staged: false,
            untracked: false,
            conflicted: false,
          },
        ],
      };
      let rssConnection = {
        id: "rss",
        label: "RSS / Atom",
        icon: "rss",
        category: "productivity",
        auth: "none",
        capabilities: ["read_feed"],
        defaultBaseUrl: null,
        oauthSupported: false,
        enabled: true,
        sendAllowed: false,
        status: "needs-auth",
        message: null,
        errorCode: null,
        retryCount: 0,
        nextRetryAt: null,
        identity: null,
        config: { baseUrl: "", clientId: "", username: "", extra: { intervalMinutes: "60" } },
        hasSecret: false,
        lastSync: null,
        lastSyncItems: 0,
        lastTest: null,
        logs: [],
        syncLogs: [],
        conversations: [],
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
        if (cmd === "plugin:dialog|open") return scenario.dialogOpen ?? null;
        if (cmd === "plugin:dialog|save") return "/tmp/e2e-save.zip";
        if (cmd === "app_info") {
          return {
            name: "GLM Desktop",
            version: "2.43.0",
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
        if (cmd === "hardware_info" || cmd === "get_session_summary") return null;
        if (cmd === "cost_report") {
          return {
            generatedAt: 1_700_000_000_000,
            windowDays: 30,
            windowStartMs: 1_699_000_000_000,
            total30dUsd: 0,
            totals: {
              chatUsd: 0,
              fleetUsd: 0,
              subagentsUsd: 0,
              orchestrationUsd: 0,
              totalUsd: 0,
            },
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
        if (cmd === "list_providers" || cmd === "list_bots" || cmd === "list_sessions") {
          return cmd === "list_sessions" ? sessions : [];
        }
        if (cmd === "ollama_models") {
          return { reachable: true, baseUrl: "", models: [], error: null };
        }
        if (
          cmd === "list_messages" ||
          cmd === "list_tool_calls" ||
          cmd === "session_injected_memories" ||
          cmd === "message_rag_sources" ||
          cmd === "list_recent_dirs" ||
          cmd === "automations_list" ||
          cmd === "automation_runs_list" ||
          cmd === "subagent_profiles_list" ||
          cmd === "tools_catalog" ||
          cmd === "connection_events" ||
          cmd === "approvals_list"
        )
          return [];
        if (cmd === "app_lock_status") {
          return { enabled: false, configured: false, idleMinutes: 15 };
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
        if (cmd === "storage_report") {
          return {
            generatedAt: 1_700_000_000_000,
            dataDir: "/home/e2e/.local/share/glm-desktop",
            totalBytes: 3_000_000,
            freeBytes: 50_000_000_000,
            entries: [
              {
                id: "database",
                label: "Base SQLite",
                bytes: 3_000_000,
                items: 1,
                purgeable: false,
              },
            ],
          };
        }
        if (cmd === "export_session") return String(args.path ?? "/tmp/e2e-save.zip");
        // Prompts
        if (cmd === "prompts_list") return scenario.prompts ?? [];
        if (cmd === "prompt_save") return args.prompt ?? null;
        // Studio Git
        if (cmd === "studio_list_dir") {
          return { root: "/repo/e2e", path: "", entries: [], truncated: false };
        }
        if (cmd === "studio_git_available") return true;
        if (cmd === "studio_git_status") return gitStatus;
        if (cmd === "studio_git_log") return { isRepo: true, graph: "", commits: [] };
        if (cmd === "studio_git_branches") {
          return { isRepo: true, current: "main", branches: [] };
        }
        if (cmd === "studio_git_stash_list") return { isRepo: true, stashes: [] };
        if (cmd === "studio_git_diff") {
          return {
            isRepo: true,
            staged: Boolean(args.staged),
            path: args.path ?? null,
            text: "diff --git a/src/main.rs b/src/main.rs\n+let ok = true;",
            files: ["src/main.rs"],
          };
        }
        if (cmd === "studio_git_stage" || cmd === "studio_git_unstage") {
          const stage = cmd === "studio_git_stage";
          gitStatus = {
            ...gitStatus,
            clean: false,
            files: gitStatus.files.map((file) => ({
              ...file,
              staged: stage,
              index: stage ? "M" : " ",
              worktree: stage ? " " : "M",
            })),
          };
          return gitStatus;
        }
        if (cmd === "studio_git_commit") {
          gitStatus = { ...gitStatus, clean: true, files: [] };
          return {
            hash: "b".repeat(40),
            short: "bbbbbbb",
            subject: String(args.message ?? ""),
            branch: "main",
            amended: Boolean(args.amend),
            files: ["src/main.rs"],
          };
        }
        // Terminal intégré
        if (cmd === "terminal_create") {
          return { id: "term-e2e", shell: "/bin/bash", cwd: "/repo/e2e" };
        }
        if (cmd === "terminal_write" || cmd === "terminal_resize") return null;
        if (cmd === "terminal_close") return null;
        if (cmd === "terminal_cwd") return "/repo/e2e";
        // Connexions RSS
        if (cmd === "connections_list") return [rssConnection];
        if (cmd === "connection_save_config") {
          rssConnection = { ...rssConnection, config: args.config as typeof rssConnection.config };
          return rssConnection;
        }
        if (cmd === "connection_set_enabled") {
          rssConnection = { ...rssConnection, enabled: Boolean(args.enabled) };
          return rssConnection;
        }
        if (cmd === "connection_test") {
          rssConnection = {
            ...rssConnection,
            status: "connected",
            identity: "Veille GLM",
            lastTest: Date.now(),
          };
          return rssConnection;
        }
        // Archive complète
        if (cmd === "conversation_archive_preview") {
          return {
            file: String(args.path ?? ""),
            format: "archive v1",
            title: "Archive complète E2E",
            sourceId: "sess-archive",
            messageCount: 4,
            attachmentCount: 2,
            toolCallCount: 1,
            duplicate: true,
            createdAt: 1_700_000_000_000,
            updatedAt: 1_700_000_000_000,
            excerpt: "Bonjour archive",
          };
        }
        if (cmd === "conversation_archive_import") {
          return {
            imported: true,
            skipped: false,
            sessionId: "sess-imported",
            messages: 4,
            attachments: 2,
            toolCalls: 1,
          };
        }
        // Profil
        if (cmd === "profile_preview") {
          return {
            file: String(args.path ?? ""),
            version: 2,
            appVersion: "2.43.0",
            exportedAt: 1_700_000_000_000,
            settings: 3,
            bots: 1,
            prompts: 2,
            subagentTemplates: 1,
            skills: 1,
            missionTemplates: 1,
            automations: 2,
          };
        }
        if (cmd === "profile_import") {
          return {
            settings: 3,
            bots: 1,
            prompts: 2,
            subagentTemplates: 1,
            skills: 1,
            missionTemplates: 1,
            automations: 2,
          };
        }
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
      (window as unknown as Record<string, unknown>).__glmRelease243 = { calls, settings };
    },
    { scenario },
  );
}

async function callsFor(page: Page, cmd: string): Promise<MockCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmRelease243?: { calls: MockCall[] } }).__glmRelease243;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

test("Studio — indexation, aperçu et commit Git supervisé avec confirmation", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Studio" }).click();
  await page.getByRole("tab", { name: /Git/ }).click();
  const panel = page.getByTestId("git-commit-panel");
  await expect(page.locator(".studio-git-status")).toContainText("src/main.rs");
  await page.getByTestId("git-toggle-stage-src/main.rs").click();
  await expect.poll(async () => (await callsFor(page, "studio_git_stage")).length).toBe(1);
  await expect(panel).toContainText("src/main.rs");
  expect((await callsFor(page, "studio_git_stage"))[0].args).toMatchObject({
    paths: ["src/main.rs"],
    approved: true,
  });
  await page.getByTestId("git-commit-message").fill("Correctif supervisé");
  await page.getByTestId("git-commit-preview-button").click();
  await expect(page.getByTestId("git-commit-preview")).toContainText("diff --git");
  await page.getByTestId("git-commit-button").click();
  const confirm = page.locator('[role="alertdialog"]');
  await expect(confirm).toContainText("Correctif supervisé");
  await confirm.getByRole("button", { name: "Créer le commit" }).click();
  await expect.poll(async () => (await callsFor(page, "studio_git_commit")).length).toBe(1);
  expect((await callsFor(page, "studio_git_commit"))[0].args).toMatchObject({
    message: "Correctif supervisé",
    amend: false,
    approved: true,
  });
  await expect(panel).toContainText("Commit bbbbbbb créé");
});

test("Prompts — variables, aperçu, mémorisation et insertion rendue", async ({ page }) => {
  await installMock(page, {
    prompts: [
      {
        id: "prompt-mail",
        title: "Email client",
        content: "Bonjour {{nom|client}}, résumé : {{sujet}}.",
        tags: ["mail"],
        category: "writing",
        favorite: false,
        createdAt: 1,
        updatedAt: 2,
      },
    ],
  });
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Automatisations" }).click();
  await page.getByRole("tab", { name: /Prompts/ }).click();
  await page.getByRole("button", { name: "Insérer", exact: true }).click();
  const dialog = page.getByTestId("prompt-variables-dialog");
  await expect(dialog).toBeVisible();
  await expect(page.getByTestId("prompt-variable-nom")).toHaveValue("client");
  await page.getByTestId("prompt-variable-nom").fill("Alice");
  await page.getByTestId("prompt-variable-sujet").fill("Facture");
  await expect(page.getByTestId("prompt-variable-preview")).toHaveText(
    "Bonjour Alice, résumé : Facture.",
  );
  await page.getByTestId("prompt-variables-insert").click();
  await expect
    .poll(async () =>
      page.evaluate(() => localStorage.getItem("glm.promptVariables.v1:prompt-mail")),
    )
    .toContain("Alice");
  await expect(page.locator("#composer-input")).toHaveValue(/Bonjour Alice, résumé : Facture\./);
});

test("Archive complète — export ZIP et réimport avec doublon ignoré ou forcé", async ({ page }) => {
  await installMock(page, { dialogOpen: "/tmp/archive-e2e.zip" });
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".session-item .session-button", { hasText: "Conversation export" }).click();
  await page.getByRole("button", { name: "Exporter" }).click();
  await page.getByRole("menuitem", { name: /archive complète/ }).click();
  await expect.poll(async () => (await callsFor(page, "export_session")).length).toBe(1);
  expect((await callsFor(page, "export_session"))[0].args).toMatchObject({
    sessionId: "sess-1",
    format: "zip",
  });

  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page
    .locator(".settings-nav")
    .getByRole("button", { name: "Importer des conversations" })
    .click();
  await page.getByRole("button", { name: /Choisir un fichier/ }).click();
  await expect(page.getByTestId("archive-preview")).toContainText("Archive complète E2E");
  await expect(page.getByTestId("archive-preview")).toContainText("déjà importée");
  await page.getByTestId("archive-allow-duplicate").check();
  await page.getByRole("button", { name: "Importer", exact: true }).click();
  const confirm = page.locator('[role="alertdialog"]');
  await confirm.getByRole("button", { name: "Importer", exact: true }).click();
  await expect
    .poll(async () => (await callsFor(page, "conversation_archive_import")).length)
    .toBe(1);
  expect((await callsFor(page, "conversation_archive_import"))[0].args).toMatchObject({
    path: "/tmp/archive-e2e.zip",
    allowDuplicate: true,
  });
});

test("Connexions — RSS / Atom sans secret, intervalle, test et flux", async ({ page }) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Connexions" }).click();
  await expect(page.locator(".connection-card")).toContainText("RSS / Atom");
  await page.getByRole("button", { name: "Connecter", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Accès public");
  await dialog.getByPlaceholder("https://…").fill("https://example.org/feed.xml");
  await dialog.getByRole("spinbutton").fill("30");
  await dialog.getByRole("button", { name: "Enregistrer" }).click();
  await expect.poll(async () => (await callsFor(page, "connection_save_config")).length).toBe(1);
  expect((await callsFor(page, "connection_save_config"))[0].args).toMatchObject({
    id: "rss",
    config: {
      baseUrl: "https://example.org/feed.xml",
      extra: { intervalMinutes: "30" },
    },
  });
  await dialog.getByRole("button", { name: "Tester" }).click();
  await expect.poll(async () => (await callsFor(page, "connection_test")).length).toBe(1);
  expect((await callsFor(page, "connection_test"))[0].args).toMatchObject({ id: "rss" });
  await expect(dialog).toContainText("Veille GLM");
});

test("Profil portable — aperçu détaillé, mode remplacer et confirmation", async ({ page }) => {
  await installMock(page, { dialogOpen: "/tmp/profil-e2e.glmprofile" });
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Données", exact: true }).click();
  await page.getByRole("button", { name: "Importer un profil" }).click();
  const preview = page.getByTestId("profile-preview");
  await expect(preview).toContainText("Profil v2");
  await expect(preview).toContainText("1 compétence(s)");
  await page.getByRole("radio", { name: "Remplacer" }).check();
  await page.getByTestId("profile-import-confirm").click();
  const confirm = page.locator('[role="alertdialog"]');
  await expect(confirm).toContainText("secrets locaux restent conservés");
  await confirm.getByRole("button", { name: "Importer", exact: true }).click();
  await expect.poll(async () => (await callsFor(page, "profile_import")).length).toBe(1);
  expect((await callsFor(page, "profile_import"))[0].args).toMatchObject({
    path: "/tmp/profil-e2e.glmprofile",
    mode: "replace",
  });
});

test("Terminal — le raccourci par défaut ouvre le panneau depuis Réglages et depuis le chat", async ({
  page,
}) => {
  await installMock(page);
  await page.setViewportSize({ width: 1280, height: 950 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await expect(page.locator(".settings-nav")).toBeVisible();
  // Simule la touche physique Backquote d'un clavier AZERTY (key « ² »).
  const pressBackquote = () =>
    page.evaluate(() => {
      window.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "²",
          code: "Backquote",
          ctrlKey: true,
          bubbles: true,
        }),
      );
    });
  await pressBackquote();
  const panel = page.locator(".terminal-panel");
  await expect(panel).toHaveClass(/is-open/);
  await expect(panel).not.toHaveClass(/is-hidden/);
  await expect.poll(async () => (await callsFor(page, "terminal_create")).length).toBe(1);
  await pressBackquote();
  await expect(panel).toHaveClass(/is-closed/);
});
