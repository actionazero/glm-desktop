import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { SettingsData } from "./SettingsData";
import { SettingsContext } from "./settings/context";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

const counts = {
  sessions: 2,
  messages: 10,
  bots: 1,
  subagentTemplates: 0,
  customAgents: 0,
  documents: 3,
  documentChunks: 8,
  automations: 0,
  prompts: 1,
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
  schemaVersion: 44,
  counts,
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

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  vi.mocked(invoke).mockReset();
  let doctorCalls = 0;
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    switch (command) {
      case "data_doctor":
        doctorCalls += 1;
        return { ...doctor, databaseBytes: doctorCalls > 1 ? 2_000_000 : 3_000_000 };
      case "backup_sync_status":
        return {
          configured: false,
          directory: "",
          machineId: "machine-1",
          machineName: "Machine",
          state: "disabled",
          localFingerprint: "",
          lastPublishedAt: null,
          lastAppliedAt: null,
          lastAppliedMachine: null,
          machines: [],
        };
      case "vault_status":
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
      case "backup_age_identity_get":
        return null;
      case "backup_compact":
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
      default:
        return undefined;
    }
  });
});

afterEach(() => cleanup());

describe("Réglages — Données", () => {
  it("optimise la base SQLite et affiche les tailles avant/après", async () => {
    const onNotice = vi.fn();
    render(
      <SettingsContext.Provider
        value={
          {
            t: (key: string) => key,
            locale: "fr",
            get: (_key: string, fallback?: string) => fallback ?? "",
            update: vi.fn(async () => undefined),
          } as never
        }
      >
        <SettingsData onNotice={onNotice} />
      </SettingsContext.Provider>,
    );
    const button = await screen.findByTestId("data-compact-button");
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("data_doctor"));
    expect(button.textContent).toContain("Optimiser la base");
    fireEvent.click(button);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("backup_compact"));
    const result = await screen.findByTestId("data-compact-result");
    expect(result.textContent).toContain("Base optimisée : 3.0 Mo → 2.0 Mo (1.0 Mo libérés).");
    const details = await screen.findByTestId("data-compact-details");
    expect(details.textContent).toContain(
      "Sauvegarde pré-compaction : /tmp/glm/backups/glm-precompact-1.db (2.5 Mo)",
    );
    expect(details.textContent).toContain("Durée : 240 ms");
    expect(details.textContent).toContain("WAL : 4 ko → 0 o");
    expect(details.textContent).toContain("checkpoint WAL effectué");
    expect(onNotice).toHaveBeenCalledWith("Base optimisée : 3.0 Mo → 2.0 Mo (1.0 Mo libérés).");
    await waitFor(() =>
      expect(
        vi.mocked(invoke).mock.calls.filter(([command]) => command === "data_doctor"),
      ).toHaveLength(2),
    );
  });

  it("liste, inspecte, restaure et supprime les snapshots de maintenance", async () => {
    let snapshots = [
      {
        name: "glm-precompact-1.db",
        kind: "precompact",
        bytes: 2048,
        createdAt: 1_700_000_000_000,
      },
      {
        name: "glm-pre-migration-v45-1.db",
        kind: "premigration",
        bytes: 1024,
        createdAt: 1_700_000_000_000,
      },
    ];
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      switch (command) {
        case "data_doctor":
          return doctor;
        case "backup_sync_status":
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
        case "vault_status":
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
        case "backup_age_identity_get":
          return null;
        case "maintenance_snapshots_list":
          return snapshots;
        case "maintenance_snapshot_inspect":
          return {
            info: snapshots[0],
            inspection: {
              schemaVersion: 45,
              currentSchemaVersion: 47,
              integrityOk: true,
              olderSchema: true,
              newerSchema: false,
              counts,
              conflicts: {},
            },
          };
        case "maintenance_snapshot_restore":
          return { mode: "overwrite", schemaVersion: 47, counts };
        case "maintenance_snapshot_delete": {
          const name = (args as { name: string }).name;
          snapshots = snapshots.filter((snapshot) => snapshot.name !== name);
          return true;
        }
        default:
          return undefined;
      }
    });
    render(
      <SettingsContext.Provider
        value={
          {
            t: (key: string) => key,
            locale: "fr",
            get: (_key: string, fallback?: string) => fallback ?? "",
            update: vi.fn(async () => undefined),
          } as never
        }
      >
        <SettingsData onNotice={vi.fn()} />
      </SettingsContext.Provider>,
    );
    expect(await screen.findByTestId("snapshot-glm-precompact-1.db")).toBeTruthy();
    expect(screen.getByTestId("snapshot-glm-pre-migration-v45-1.db").textContent).toContain(
      "pré-migration",
    );
    fireEvent.click(screen.getByTestId("snapshot-inspect-glm-precompact-1.db"));
    const report = await screen.findByTestId("snapshot-inspect-report");
    expect(report.textContent).toContain("glm-precompact-1.db");
    expect(report.textContent).toContain("Intégrité : OK");
    expect(report.textContent).toContain("schéma v45 (actuel v47)");
    fireEvent.click(screen.getByTestId("snapshot-restore-glm-precompact-1.db"));
    const restoreButtons = screen.getAllByRole("button", { name: "Restaurer" });
    fireEvent.click(restoreButtons[restoreButtons.length - 1]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("maintenance_snapshot_restore", {
        name: "glm-precompact-1.db",
      }),
    );
    fireEvent.click(await screen.findByTestId("snapshot-delete-glm-pre-migration-v45-1.db"));
    const deleteButtons = screen.getAllByRole("button", { name: "Supprimer" });
    fireEvent.click(deleteButtons[deleteButtons.length - 1]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("maintenance_snapshot_delete", {
        name: "glm-pre-migration-v45-1.db",
      }),
    );
    await waitFor(() =>
      expect(screen.queryByTestId("snapshot-glm-pre-migration-v45-1.db")).toBeNull(),
    );
  });
  it("prévisualise un profil, choisit le mode remplacement et confirme l'import", async () => {
    const notice = vi.fn();
    const original = vi.mocked(invoke).getMockImplementation();
    vi.mocked(open).mockResolvedValueOnce("/tmp/profil.glmprofile");
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "profile_preview") {
        return {
          file: "/tmp/profil.glmprofile",
          version: 2,
          appVersion: "2.45.0",
          exportedAt: 1,
          settings: 4,
          bots: 1,
          prompts: 2,
          subagentTemplates: 1,
          skills: 1,
          missionTemplates: 1,
          automations: 2,
        };
      }
      if (command === "profile_import") {
        expect(args).toEqual({ path: "/tmp/profil.glmprofile", mode: "replace" });
        return {
          settings: 4,
          bots: 1,
          prompts: 2,
          subagentTemplates: 1,
          skills: 1,
          missionTemplates: 1,
          automations: 2,
        };
      }
      return original ? original(command, args as never) : undefined;
    });
    render(
      <SettingsContext.Provider
        value={
          {
            t: (key: string, vars?: Record<string, string | number>) =>
              vars ? `${key} ${JSON.stringify(vars)}` : key,
            locale: "fr",
            get: (_key: string, fallback?: string) => fallback ?? "",
            update: vi.fn(async () => undefined),
          } as never
        }
      >
        <SettingsData onNotice={notice} />
      </SettingsContext.Provider>,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Importer un profil" }));
    expect(await screen.findByTestId("profile-preview")).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "Remplacer" }));
    fireEvent.click(screen.getByTestId("profile-import-confirm"));
    const dialog = await screen.findByRole("alertdialog");
    fireEvent.click(dialog.querySelector(".cta-danger") as HTMLElement);
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("profile_import", {
        path: "/tmp/profil.glmprofile",
        mode: "replace",
      }),
    );
    await waitFor(() => expect(notice).toHaveBeenCalled());
  });
});
