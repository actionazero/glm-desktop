import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  BackupExportResult,
  BackupInspectResult,
  BackupRestoreResult,
  DataCounts,
  DataDoctorReport,
  RestoreMode,
} from "@glm/shared";
import { inTauri } from "./tauri";

export interface BackupE2EMock {
  inspect?: BackupInspectResult;
  inspectError?: string;
  exportResult?: BackupExportResult;
  restoreResult?: BackupRestoreResult;
  doctor?: DataDoctorReport;
  calls?: string[];
  exportPath?: string | null;
  restorePath?: string | null;
}

function backupMock(): BackupE2EMock | undefined {
  return (window as unknown as { __glmE2E?: { backup?: BackupE2EMock } }).__glmE2E?.backup;
}

export function emptyCounts(): DataCounts {
  return {
    sessions: 0,
    messages: 0,
    bots: 0,
    subagentTemplates: 0,
    customAgents: 0,
    documents: 0,
    documentChunks: 0,
    automations: 0,
    prompts: 0,
    settings: 0,
    connections: 0,
    providers: 0,
    images: 0,
    memories: 0,
    userMemories: 0,
    agentRuns: 0,
  };
}

function demoDoctor(): DataDoctorReport {
  return {
    databaseBytes: 0,
    integrityOk: true,
    schemaVersion: 23,
    counts: emptyCounts(),
    dataDir: "~/.local/share/glm-desktop",
    backupsDir: "~/.local/share/glm-desktop/backups",
    backups: [],
    lastBackup: null,
    lastExportAt: null,
    lastExportPath: null,
    lastBundleIntegrity: null,
    lastBundleEncrypted: null,
    lastRestoreAt: null,
  };
}

export async function inspectBackup(
  path: string,
  passphrase: string,
): Promise<BackupInspectResult> {
  if (!inTauri()) {
    const mock = backupMock();
    mock?.calls?.push(`inspect:${path}`);
    if (mock?.inspectError) throw new Error(mock.inspectError);
    if (mock?.inspect) return { ...mock.inspect, path };
  }
  return invoke<BackupInspectResult>("backup_inspect", { path, passphrase });
}

export async function exportBackup(
  path: string,
  includeSecrets: boolean,
  passphrase: string,
): Promise<BackupExportResult> {
  if (!inTauri()) {
    const mock = backupMock();
    mock?.calls?.push(`export:${includeSecrets}`);
    const result = mock?.exportResult
      ? { ...mock.exportResult, includesSecrets: includeSecrets }
      : {
          path,
          bytes: 0,
          counts: emptyCounts(),
          includesSecrets: includeSecrets,
          secretsExported: 0,
          encrypted: true,
        };
    if (mock?.doctor) {
      mock.doctor = {
        ...mock.doctor,
        counts: result.counts,
        lastExportAt: Date.now(),
        lastExportPath: path,
        lastBundleIntegrity: true,
        lastBundleEncrypted: result.encrypted,
      };
    }
    return result;
  }
  return invoke<BackupExportResult>("export_backup", {
    path,
    includeSecrets,
    passphrase,
  });
}

export async function restoreBackup(
  path: string,
  mode: RestoreMode,
  restoreSecrets: boolean,
  passphrase: string,
): Promise<BackupRestoreResult> {
  if (!inTauri()) {
    const mock = backupMock();
    mock?.calls?.push(`restore:${mode}:${restoreSecrets}`);
    const result = mock?.restoreResult ?? {
      path,
      mode,
      schemaVersion: 23,
      counts: emptyCounts(),
      countsMatch: mode === "overwrite" ? true : null,
      preRestoreBackup: null,
      secretsRestored: 0,
      warnings: [],
    };
    if (mock?.doctor) {
      mock.doctor = {
        ...mock.doctor,
        counts: result.counts,
        lastRestoreAt: Date.now(),
        lastBundleIntegrity: true,
      };
    }
    return result;
  }
  return invoke<BackupRestoreResult>("backup_restore", {
    path,
    mode,
    restoreSecrets,
    passphrase,
  });
}

export async function dataDoctor(): Promise<DataDoctorReport> {
  if (!inTauri()) {
    const mock = backupMock();
    return mock?.doctor ?? demoDoctor();
  }
  return invoke<DataDoctorReport>("data_doctor");
}

export async function pickExportPath(defaultName: string): Promise<string | null> {
  if (!inTauri()) {
    const mock = backupMock();
    return mock?.exportPath ?? defaultName;
  }
  const selected = await save({
    title: defaultName,
    defaultPath: defaultName,
    filters: [{ name: "GLM Desktop Backup", extensions: ["glmbackup"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickRestoreFile(): Promise<string | null> {
  if (!inTauri()) {
    const mock = backupMock();
    return mock?.restorePath ?? "glm-desktop-backup.glmbackup";
  }
  const selected = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "GLM Desktop Backup", extensions: ["glmbackup"] }],
  });
  return typeof selected === "string" ? selected : null;
}
