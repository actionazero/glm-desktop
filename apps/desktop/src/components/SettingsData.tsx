import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  Archive,
  Database,
  Download,
  Eye,
  FileDown,
  HardDrive,
  KeyRound,
  Laptop,
  Lock,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  Trash2,
  Upload,
} from "lucide-react";
import type {
  DataCounts,
  DataDoctorReport,
  BackupInspectResult,
  BackupRestoreResult,
  RestoreMode,
  SyncMachine,
  SyncStatus,
  VaultInspectResult,
  VaultStatus,
  ProfileImportMode,
  ProfileImportResult,
  ProfilePreview,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { translate, type MessageKey } from "../i18n";
import { errorMessage, inTauri } from "../lib/tauri";
import {
  dataDoctor,
  exportAgeIdentity,
  exportBackup,
  generateAgeIdentity,
  getAgeIdentity,
  importAgeIdentity,
  inspectBackup,
  pickExportPath,
  pickRestoreFile,
  restoreBackup,
  syncApply,
  syncPublish,
  syncStatus,
} from "../lib/backup";
import {
  vaultExport,
  vaultImport,
  vaultInspect,
  vaultLocalImport,
  vaultLocalSave,
  vaultStatus,
  pickVaultExportPath,
  pickVaultImportPath,
} from "../lib/vault";
import { ConfirmDialog } from "./ConfirmDialog";
import { StorageCenter } from "./settings/StorageCenter";
import { useSettingsContext } from "./settings/context";

interface MaintenanceSnapshotInfo {
  name: string;
  kind: string;
  bytes: number;
  createdAt: number;
}

interface MaintenanceSnapshotInspection {
  info: MaintenanceSnapshotInfo;
  inspection: {
    schemaVersion: number;
    currentSchemaVersion: number;
    integrityOk: boolean;
    olderSchema: boolean;
    newerSchema: boolean;
    counts: DataCounts;
    conflicts: Record<string, number>;
  };
}

const RESTORE_MODES: RestoreMode[] = ["overwrite", "merge", "duplicate"];

function formatBytes(value: number): string {
  if (value >= 1_000_000_000) return `${(value / 1_000_000_000).toFixed(2)} Go`;
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)} Mo`;
  if (value >= 1_000) return `${Math.round(value / 1_000)} ko`;
  return `${value} o`;
}

function formatDurationMs(ms: number): string {
  if (ms < 1000) return `${Math.max(0, Math.round(ms))} ms`;
  return `${(ms / 1000).toFixed(1)} s`;
}

function formatDate(ms: number | null | undefined, locale: string): string {
  if (!ms) return "—";
  return new Date(ms).toLocaleString(locale, {
    dateStyle: "medium",
    timeStyle: "short",
  });
}

function countsRows(counts: DataCounts): Array<[MessageKey, number]> {
  return [
    ["data.count.sessions", counts.sessions],
    ["data.count.messages", counts.messages],
    ["data.count.bots", counts.bots],
    ["data.count.templates", counts.subagentTemplates],
    ["data.count.customAgents", counts.customAgents],
    ["data.count.documents", counts.documents],
    ["data.count.automations", counts.automations],
    ["data.count.prompts", counts.prompts],
    ["data.count.settings", counts.settings],
  ];
}

export function SettingsData({ onNotice }: { onNotice: (text: string) => void }) {
  const locale = useAppStore((state) => state.locale);
  const { get, update } = useSettingsContext();
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const [doctor, setDoctor] = useState<DataDoctorReport | null>(null);
  const [loadingDoctor, setLoadingDoctor] = useState(false);
  const [includeSecrets, setIncludeSecrets] = useState(false);
  const [exportConfirmOpen, setExportConfirmOpen] = useState(false);
  const [exportBusy, setExportBusy] = useState(false);
  const [exportError, setExportError] = useState<string | null>(null);
  const [exportPassphrase, setExportPassphrase] = useState("");
  const [exportPassphraseConfirm, setExportPassphraseConfirm] = useState("");

  const [profileBusy, setProfileBusy] = useState(false);
  const [profileError, setProfileError] = useState<string | null>(null);
  const [profilePreview, setProfilePreview] = useState<{
    path: string;
    preview: ProfilePreview;
    mode: ProfileImportMode;
  } | null>(null);
  const [profileConfirmOpen, setProfileConfirmOpen] = useState(false);
  const [ageRecipient, setAgeRecipient] = useState<string | null>(null);
  const [ageSecret, setAgeSecret] = useState<string | null>(null);
  const [ageImport, setAgeImport] = useState("");
  const [ageBusy, setAgeBusy] = useState(false);
  const [ageError, setAgeError] = useState<string | null>(null);

  const [restorePath, setRestorePath] = useState<string | null>(null);
  const [restorePassphrase, setRestorePassphrase] = useState("");
  const [inspect, setInspect] = useState<BackupInspectResult | null>(null);
  const [inspectBusy, setInspectBusy] = useState(false);
  const [restoreError, setRestoreError] = useState<string | null>(null);
  const [mode, setMode] = useState<RestoreMode>("overwrite");
  const [restoreSecrets, setRestoreSecrets] = useState(false);
  const [restoreConfirmOpen, setRestoreConfirmOpen] = useState(false);
  const [restoreBusy, setRestoreBusy] = useState(false);
  const [lastRestore, setLastRestore] = useState<BackupRestoreResult | null>(null);

  const [sync, setSync] = useState<SyncStatus | null>(null);
  const [syncBusy, setSyncBusy] = useState(false);
  const [syncError, setSyncError] = useState<string | null>(null);
  const [syncPassphrase, setSyncPassphrase] = useState("");
  const [syncConfirm, setSyncConfirm] = useState<{
    machine: SyncMachine;
    mode: "merge" | "overwrite";
  } | null>(null);
  const [lastSyncApply, setLastSyncApply] = useState<BackupRestoreResult | null>(null);

  const [vault, setVault] = useState<VaultStatus | null>(null);
  const [vaultBusy, setVaultBusy] = useState(false);
  const [vaultError, setVaultError] = useState<string | null>(null);
  const [vaultPassphrase, setVaultPassphrase] = useState("");
  const [vaultPreview, setVaultPreview] = useState<VaultInspectResult | null>(null);
  const [vaultPath, setVaultPath] = useState<string | null>(null);
  const [rotateOld, setRotateOld] = useState("");
  const [rotateNew, setRotateNew] = useState("");
  const [rotateBusy, setRotateBusy] = useState(false);
  const [rotateError, setRotateError] = useState<string | null>(null);
  const [compactBusy, setCompactBusy] = useState(false);
  const [compactError, setCompactError] = useState<string | null>(null);
  const [compactResult, setCompactResult] = useState<{
    beforeBytes: number;
    afterBytes: number;
    savedBytes: number;
    integrityBeforeOk: boolean;
    integrityAfterOk: boolean;
    walBeforeBytes: number;
    walAfterBytes: number;
    durationMs: number;
    walCheckpointed: boolean;
    backupPath: string | null;
    backupBytes: number;
  } | null>(null);

  const [snapshots, setSnapshots] = useState<MaintenanceSnapshotInfo[]>([]);
  const [snapshotsLoading, setSnapshotsLoading] = useState(false);
  const [snapshotsError, setSnapshotsError] = useState<string | null>(null);
  const [snapshotInspect, setSnapshotInspect] = useState<MaintenanceSnapshotInspection | null>(
    null,
  );
  const [snapshotBusy, setSnapshotBusy] = useState<string | null>(null);
  const [pendingSnapshotDelete, setPendingSnapshotDelete] = useState<string | null>(null);
  const [pendingSnapshotRestore, setPendingSnapshotRestore] = useState<string | null>(null);
  const [snapshotKeep, setSnapshotKeep] = useState(() => get("backup.snapshotKeep", "5"));

  const refreshSnapshots = useCallback(async () => {
    if (!inTauri()) {
      setSnapshots([]);
      return;
    }
    setSnapshotsLoading(true);
    try {
      const list = await invoke<MaintenanceSnapshotInfo[]>("maintenance_snapshots_list");
      setSnapshots(Array.isArray(list) ? list : []);
      setSnapshotsError(null);
    } catch (cause) {
      setSnapshotsError(errorMessage(cause));
    } finally {
      setSnapshotsLoading(false);
    }
  }, []);

  const refreshSync = useCallback(async () => {
    try {
      setSync(await syncStatus());
    } catch (cause) {
      setSyncError(errorMessage(cause));
    }
  }, []);

  const refreshVault = useCallback(async () => {
    try {
      setVault(await vaultStatus());
    } catch (cause) {
      setVaultError(errorMessage(cause));
    }
  }, []);

  const refreshDoctor = useCallback(async () => {
    setLoadingDoctor(true);
    try {
      setDoctor(await dataDoctor());
    } catch (cause) {
      setExportError(errorMessage(cause));
    } finally {
      setLoadingDoctor(false);
    }
  }, []);

  useEffect(() => {
    void refreshDoctor();
    void refreshSync();
    void refreshVault();
    void refreshSnapshots();
  }, [refreshDoctor, refreshSync, refreshVault, refreshSnapshots]);

  useEffect(() => {
    let cancelled = false;
    void getAgeIdentity()
      .then((recipient) => {
        if (!cancelled) setAgeRecipient(recipient);
      })
      .catch(() => {
        if (!cancelled) setAgeRecipient(null);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function generateIdentity() {
    setAgeBusy(true);
    setAgeError(null);
    try {
      const info = await generateAgeIdentity();
      setAgeRecipient(info.recipient);
      setAgeSecret(null);
    } catch (cause) {
      setAgeError(errorMessage(cause));
    } finally {
      setAgeBusy(false);
    }
  }

  async function revealIdentity() {
    if (ageSecret) {
      setAgeSecret(null);
      return;
    }
    setAgeError(null);
    try {
      setAgeSecret(await exportAgeIdentity());
    } catch (cause) {
      setAgeError(errorMessage(cause));
    }
  }

  async function importIdentity() {
    if (!ageImport.trim()) return;
    setAgeBusy(true);
    setAgeError(null);
    try {
      const recipient = await importAgeIdentity(ageImport.trim());
      setAgeRecipient(recipient);
      setAgeSecret(null);
      setAgeImport("");
    } catch (cause) {
      setAgeError(errorMessage(cause));
    } finally {
      setAgeBusy(false);
    }
  }

  async function runExport(withSecrets: boolean) {
    setExportConfirmOpen(false);
    setExportBusy(true);
    setExportError(null);
    try {
      const defaultName = `glm-desktop-backup-${new Date().toISOString().slice(0, 10)}.glmbackup`;
      const path = await pickExportPath(defaultName);
      if (!path) return;
      const recipient = get("backup.recipient", "").trim();
      const result = await exportBackup(path, withSecrets, exportPassphrase, recipient);
      setExportPassphrase("");
      setExportPassphraseConfirm("");
      onNotice(
        t("data.export.done", {
          path: result.path.split("/").pop() ?? result.path,
          size: formatBytes(result.bytes),
        }),
      );
      await refreshDoctor();
    } catch (cause) {
      setExportError(errorMessage(cause));
    } finally {
      setExportBusy(false);
    }
  }

  function requestExport() {
    const recipient = get("backup.recipient", "").trim();
    if (!recipient) {
      if (exportPassphrase.trim().length < 8) {
        setExportError(t("data.export.passphraseTooShort"));
        return;
      }
      if (exportPassphrase !== exportPassphraseConfirm) {
        setExportError(t("data.export.passphraseMismatch"));
        return;
      }
    }
    setExportError(null);
    if (includeSecrets) {
      setExportConfirmOpen(true);
    } else {
      void runExport(false);
    }
  }

  async function inspectRestorePath(path: string) {
    setInspectBusy(true);
    setRestoreError(null);
    setInspect(null);
    setLastRestore(null);
    try {
      const result = await inspectBackup(path, restorePassphrase);
      setInspect(result);
      setRestoreSecrets(false);
    } catch (cause) {
      setRestoreError(errorMessage(cause));
    } finally {
      setInspectBusy(false);
    }
  }

  async function chooseRestoreBundle() {
    setRestoreError(null);
    let path: string | null;
    try {
      path = await pickRestoreFile();
    } catch (cause) {
      setRestoreError(errorMessage(cause));
      return;
    }
    if (!path) return;
    setRestorePath(path);
    await inspectRestorePath(path);
  }

  async function retryRestoreInspection() {
    if (!restorePath) return;
    await inspectRestorePath(restorePath);
  }

  async function runRestore() {
    if (!restorePath) return;
    setRestoreConfirmOpen(false);
    setRestoreBusy(true);
    setRestoreError(null);
    try {
      const result = await restoreBackup(restorePath, mode, restoreSecrets, restorePassphrase);
      setLastRestore(result);
      setRestorePassphrase("");
      onNotice(t("data.restore.done", { mode: t(`data.mode.${mode}` as MessageKey) }));
      await refreshDoctor();
    } catch (cause) {
      setRestoreError(errorMessage(cause));
    } finally {
      setRestoreBusy(false);
    }
  }

  async function publishSync() {
    setSyncBusy(true);
    setSyncError(null);
    try {
      const result = await syncPublish();
      onNotice(t("data.sync.published", { size: formatBytes(result.bytes) }));
      await Promise.all([refreshSync(), refreshDoctor()]);
    } catch (cause) {
      setSyncError(errorMessage(cause));
    } finally {
      setSyncBusy(false);
    }
  }

  async function runSyncApply() {
    if (!syncConfirm) return;
    const { machine, mode } = syncConfirm;
    setSyncConfirm(null);
    setSyncBusy(true);
    setSyncError(null);
    try {
      const result = await syncApply(machine.machineId, mode, syncPassphrase);
      setLastSyncApply(result);
      setSyncPassphrase("");
      onNotice(
        t("data.sync.applied", {
          name: machine.machineName || machine.machineId,
          mode: t(`data.mode.${mode}` as MessageKey),
        }),
      );
      await Promise.all([refreshSync(), refreshDoctor()]);
    } catch (cause) {
      setSyncError(errorMessage(cause));
    } finally {
      setSyncBusy(false);
    }
  }

  function vaultRecipientValue(): string {
    return get("backup.recipient", "").trim();
  }

  async function runVaultLocalSave() {
    setVaultBusy(true);
    setVaultError(null);
    try {
      const result = await vaultLocalSave(vaultPassphrase, vaultRecipientValue());
      onNotice(
        t("data.vault.savedLocal", {
          accounts: result.accounts,
          size: formatBytes(result.bytes),
        }),
      );
      await Promise.all([refreshVault(), refreshDoctor()]);
    } catch (cause) {
      setVaultError(errorMessage(cause));
    } finally {
      setVaultBusy(false);
    }
  }

  async function runVaultExport() {
    setVaultBusy(true);
    setVaultError(null);
    try {
      const path = await pickVaultExportPath("glm-desktop-vault.glmvault");
      if (!path) return;
      const result = await vaultExport(path, vaultPassphrase, vaultRecipientValue());
      onNotice(
        t("data.vault.exported", {
          path: result.path.split("/").pop() ?? result.path,
          accounts: result.accounts,
          size: formatBytes(result.bytes),
        }),
      );
      await refreshVault();
    } catch (cause) {
      setVaultError(errorMessage(cause));
    } finally {
      setVaultBusy(false);
    }
  }

  async function chooseVaultImport() {
    setVaultError(null);
    try {
      const path = await pickVaultImportPath();
      if (!path) return;
      setVaultPreview(null);
      setVaultPath(null);
      setVaultBusy(true);
      const inspected = await vaultInspect(path, vaultPassphrase);
      setVaultPreview(inspected);
      setVaultPath(path);
    } catch (cause) {
      setVaultError(errorMessage(cause));
    } finally {
      setVaultBusy(false);
    }
  }

  async function runVaultImport() {
    if (!vaultPath) return;
    setVaultBusy(true);
    setVaultError(null);
    try {
      const result = await vaultImport(vaultPath, vaultPassphrase);
      onNotice(
        t("data.vault.imported", {
          imported: result.imported,
          skipped: result.skipped.length,
        }),
      );
      setVaultPreview(null);
      setVaultPath(null);
      await Promise.all([refreshVault(), refreshDoctor()]);
    } catch (cause) {
      setVaultError(errorMessage(cause));
    } finally {
      setVaultBusy(false);
    }
  }

  async function runVaultLocalImport() {
    setVaultBusy(true);
    setVaultError(null);
    try {
      const result = await vaultLocalImport(vaultPassphrase);
      onNotice(
        t("data.vault.imported", {
          imported: result.imported,
          skipped: result.skipped.length,
        }),
      );
      await Promise.all([refreshVault(), refreshDoctor()]);
    } catch (cause) {
      setVaultError(errorMessage(cause));
    } finally {
      setVaultBusy(false);
    }
  }

  async function optimizeDatabase() {
    setCompactBusy(true);
    setCompactError(null);
    try {
      const result = await invoke<{
        beforeBytes: number;
        afterBytes: number;
        savedBytes: number;
        integrityBeforeOk: boolean;
        integrityAfterOk: boolean;
        walBeforeBytes: number;
        walAfterBytes: number;
        durationMs: number;
        walCheckpointed: boolean;
        backupPath: string | null;
        backupBytes: number;
      }>("backup_compact");
      setCompactResult(result);
      onNotice(
        t("data.compact.done", {
          before: formatBytes(result.beforeBytes),
          after: formatBytes(result.afterBytes),
          saved: formatBytes(result.savedBytes),
        }),
      );
      await refreshDoctor();
    } catch (cause) {
      setCompactError(errorMessage(cause));
    } finally {
      setCompactBusy(false);
    }
  }

  async function saveSnapshotKeep(value: string) {
    const cleaned = value.replace(/[^0-9]/g, "").slice(0, 2);
    setSnapshotKeep(cleaned);
    const numeric = Math.min(20, Math.max(1, Number(cleaned) || 1));
    void Promise.resolve(update("backup.snapshotKeep", String(numeric))).then(() =>
      refreshSnapshots(),
    );
  }

  async function inspectSnapshot(name: string) {
    setSnapshotBusy(name);
    setSnapshotsError(null);
    try {
      const report = await invoke<MaintenanceSnapshotInspection>("maintenance_snapshot_inspect", {
        name,
      });
      setSnapshotInspect(report);
    } catch (cause) {
      setSnapshotsError(errorMessage(cause));
    } finally {
      setSnapshotBusy(null);
    }
  }

  async function exportSnapshot(name: string) {
    try {
      const target = await save({
        title: name,
        defaultPath: name,
        filters: [{ name: "SQLite snapshot", extensions: ["db"] }],
      });
      if (!target) return;
      await invoke<string>("maintenance_snapshot_export", { name, target });
      onNotice(t("data.snapshots.exported", { path: target }));
    } catch (cause) {
      setSnapshotsError(errorMessage(cause));
    }
  }

  async function restoreSnapshot(name: string) {
    setPendingSnapshotRestore(null);
    setSnapshotBusy(name);
    setSnapshotsError(null);
    try {
      await invoke("maintenance_snapshot_restore", { name });
      onNotice(t("data.snapshots.restored", { name }));
      setSnapshotInspect(null);
      await refreshSnapshots();
      await refreshDoctor();
    } catch (cause) {
      setSnapshotsError(errorMessage(cause));
    } finally {
      setSnapshotBusy(null);
    }
  }

  async function deleteSnapshot(name: string) {
    setPendingSnapshotDelete(null);
    setSnapshotBusy(name);
    setSnapshotsError(null);
    try {
      await invoke<boolean>("maintenance_snapshot_delete", { name });
      if (snapshotInspect?.info.name === name) setSnapshotInspect(null);
      onNotice(t("data.snapshots.deleted", { name }));
      await refreshSnapshots();
    } catch (cause) {
      setSnapshotsError(errorMessage(cause));
    } finally {
      setSnapshotBusy(null);
    }
  }

  async function rotateBundle() {
    setRotateBusy(true);
    setRotateError(null);
    try {
      const path = await pickRestoreFile();
      if (!path) return;
      const result = await invoke<{ path: string; bytes: number }>("backup_reencrypt", {
        path,
        oldPassphrase: rotateOld,
        newPassphrase: rotateNew,
        recipient: vaultRecipientValue() || null,
      });
      onNotice(
        t("data.rotate.bundleDone", {
          path: result.path.split("/").pop() ?? result.path,
          size: formatBytes(result.bytes),
        }),
      );
      setRotateOld("");
      setRotateNew("");
    } catch (cause) {
      setRotateError(errorMessage(cause));
    } finally {
      setRotateBusy(false);
    }
  }

  async function rotateLocalVault() {
    setRotateBusy(true);
    setRotateError(null);
    try {
      const result = await invoke<{ accounts: number; bytes: number }>("vault_local_reencrypt", {
        oldPassphrase: rotateOld,
        newPassphrase: rotateNew,
        recipient: vaultRecipientValue() || null,
      });
      onNotice(
        t("data.rotate.vaultDone", {
          accounts: result.accounts,
          size: formatBytes(result.bytes),
        }),
      );
      setRotateOld("");
      setRotateNew("");
      await refreshVault();
    } catch (cause) {
      setRotateError(errorMessage(cause));
    } finally {
      setRotateBusy(false);
    }
  }

  async function exportProfile() {
    setProfileBusy(true);
    setProfileError(null);
    try {
      const path = await save({
        title: t("data.profile.export"),
        defaultPath: "glm-desktop-profile.glmprofile",
        filters: [{ name: "Profil GLM Desktop", extensions: ["glmprofile"] }],
      });
      if (!path) return;
      const written = await invoke<string>("profile_export", { path });
      onNotice(t("data.profile.exported", { path: written }));
    } catch (cause) {
      setProfileError(errorMessage(cause));
    } finally {
      setProfileBusy(false);
    }
  }

  async function chooseProfile() {
    setProfileBusy(true);
    setProfileError(null);
    try {
      const selected = await open({
        title: t("data.profile.import"),
        multiple: false,
        filters: [{ name: "Profil GLM Desktop", extensions: ["glmprofile", "json"] }],
      });
      const path = Array.isArray(selected) ? selected[0] : selected;
      if (!path) return;
      const preview = await invoke<ProfilePreview>("profile_preview", { path });
      setProfilePreview({ path, preview, mode: "merge" });
    } catch (cause) {
      setProfilePreview(null);
      setProfileError(errorMessage(cause));
    } finally {
      setProfileBusy(false);
    }
  }

  async function runProfileImport() {
    if (!profilePreview) return;
    setProfileConfirmOpen(false);
    setProfileBusy(true);
    setProfileError(null);
    try {
      const result = await invoke<ProfileImportResult>("profile_import", {
        path: profilePreview.path,
        mode: profilePreview.mode,
      });
      onNotice(
        t("data.profile.imported", {
          settings: result.settings,
          bots: result.bots,
          prompts: result.prompts,
          templates: result.subagentTemplates,
          skills: result.skills,
          missions: result.missionTemplates,
          automations: result.automations,
        }),
      );
      setProfilePreview(null);
      await refreshDoctor();
    } catch (cause) {
      setProfileError(errorMessage(cause));
    } finally {
      setProfileBusy(false);
    }
  }

  const canRestore = Boolean(
    inspect && inspect.inspection.integrityOk && !inspect.inspection.newerSchema && !restoreBusy,
  );

  return (
    <>
      <h3>{t("settings.section.data")}</h3>
      <p className="settings-footnote">{t("data.intro")}</p>

      <div className="settings-subsection" data-testid="profile-portable">
        <h4>
          <Download size={15} strokeWidth={1.5} /> {t("data.profile.title")}
        </h4>
        <p className="settings-footnote">{t("data.profile.hint")}</p>
        <div className="setting-row">
          <div>
            <strong>{t("data.profile.export")}</strong>
            <p>{t("data.profile.exportHint")}</p>
          </div>
          <button
            type="button"
            className="cta-button"
            disabled={profileBusy}
            onClick={() => void exportProfile()}
          >
            {t("data.profile.export")}
          </button>
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("data.profile.import")}</strong>
            <p>{t("data.profile.importHint")}</p>
          </div>
          <button
            type="button"
            className="cta-button"
            disabled={profileBusy}
            onClick={() => void chooseProfile()}
          >
            {t("data.profile.import")}
          </button>
        </div>
        {profilePreview && (
          <div className="settings-subsection" data-testid="profile-preview">
            <h4>{t("data.profile.previewTitle")}</h4>
            <p className="settings-footnote">
              {t("data.profile.previewMeta", {
                version: profilePreview.preview.version,
                appVersion: profilePreview.preview.appVersion,
              })}
            </p>
            <p className="settings-footnote">
              {t("data.profile.counts", {
                settings: profilePreview.preview.settings,
                bots: profilePreview.preview.bots,
                prompts: profilePreview.preview.prompts,
                templates: profilePreview.preview.subagentTemplates,
                skills: profilePreview.preview.skills,
                missions: profilePreview.preview.missionTemplates,
                automations: profilePreview.preview.automations,
              })}
            </p>
            <div
              className="profile-editor-grid"
              role="radiogroup"
              aria-label={t("data.profile.mode")}
            >
              {(["merge", "replace"] as const).map((mode) => (
                <label className="profile-tool profile-tool--switch" key={mode}>
                  <input
                    type="radio"
                    name="profile-import-mode"
                    checked={profilePreview.mode === mode}
                    onChange={() =>
                      setProfilePreview((current) => (current ? { ...current, mode } : current))
                    }
                  />
                  <span>{t(`data.profile.mode.${mode}` as MessageKey)}</span>
                </label>
              ))}
            </div>
            <p className="settings-footnote">
              {t(`data.profile.mode.${profilePreview.mode}Hint` as MessageKey)}
            </p>
            <div className="modal-actions">
              <button
                type="button"
                className="cta-button"
                disabled={profileBusy}
                onClick={() => setProfilePreview(null)}
              >
                {t("data.profile.cancel")}
              </button>
              <button
                type="button"
                className="cta-button cta-primary"
                disabled={profileBusy}
                onClick={() => setProfileConfirmOpen(true)}
                data-testid="profile-import-confirm"
              >
                {t("data.profile.importAction")}
              </button>
            </div>
          </div>
        )}
        {profileError && (
          <p className="settings-warning" role="alert">
            {profileError}
          </p>
        )}
      </div>

      <div className="settings-subsection data-doctor" data-testid="data-doctor">
        <div className="data-subhead">
          <h4>
            <HardDrive size={15} strokeWidth={1.5} /> {t("data.doctor.title")}
          </h4>
          <button
            type="button"
            className="cta-button"
            onClick={() => void refreshDoctor()}
            disabled={loadingDoctor}
          >
            <RefreshCw size={13} strokeWidth={1.5} className={loadingDoctor ? "spin" : undefined} />
            {t("data.doctor.refresh")}
          </button>
        </div>
        {doctor ? (
          <>
            <div className="stats-grid">
              <div>
                <span>{t("data.doctor.integrity")}</span>
                <strong className={doctor.integrityOk ? "data-ok" : "data-error"}>
                  {doctor.integrityOk ? t("data.doctor.ok") : t("data.doctor.corrupted")}
                </strong>
              </div>
              <div>
                <span>{t("data.doctor.size")}</span>
                <strong>{formatBytes(doctor.databaseBytes)}</strong>
              </div>
              <div>
                <span>{t("data.doctor.schema")}</span>
                <strong>v{doctor.schemaVersion}</strong>
              </div>
              <div>
                <span>{t("data.doctor.lastBackup")}</span>
                <strong>{formatDate(doctor.lastBackup?.createdAt, locale)}</strong>
              </div>
              <div>
                <span>{t("data.doctor.bundle")}</span>
                <strong>
                  {doctor.lastBundleIntegrity === null
                    ? "—"
                    : doctor.lastBundleIntegrity
                      ? t("data.doctor.ok")
                      : t("data.doctor.corrupted")}
                </strong>
              </div>
              <div>
                <span>{t("data.doctor.encryption")}</span>
                <strong data-testid="doctor-bundle-encryption">
                  {doctor.lastBundleEncrypted == null
                    ? "—"
                    : doctor.lastBundleEncrypted
                      ? t("data.doctor.encryptedAge")
                      : t("data.doctor.unencrypted")}
                </strong>
              </div>
              <div>
                <span>{t("data.count.sessions")}</span>
                <strong data-testid="doctor-sessions">{doctor.counts.sessions}</strong>
              </div>
              <div>
                <span>{t("data.count.messages")}</span>
                <strong>{doctor.counts.messages}</strong>
              </div>
            </div>
            <p className="settings-mono data-path">{doctor.backupsDir}</p>
            {doctor.backups.length > 0 && (
              <ul className="data-backup-list">
                {doctor.backups.map((backup) => (
                  <li key={backup.name}>
                    <span>{backup.name}</span>
                    <span>
                      {formatDate(backup.createdAt, locale)} · {formatBytes(backup.bytes)}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </>
        ) : (
          <p className="settings-footnote">{t("data.doctor.loading")}</p>
        )}
      </div>

      <StorageCenter onNotice={onNotice} />

      <div className="settings-subsection" data-testid="maintenance-snapshots">
        <div className="data-subhead">
          <h4>
            <Archive size={15} strokeWidth={1.5} /> {t("data.snapshots.title")}
          </h4>
          <button
            type="button"
            className="cta-button"
            disabled={snapshotsLoading}
            onClick={() => void refreshSnapshots()}
            data-testid="snapshots-refresh"
          >
            <RefreshCw size={13} className={snapshotsLoading ? "spin" : undefined} />
            {t("data.snapshots.refresh")}
          </button>
        </div>
        <p className="settings-footnote">{t("data.snapshots.hint")}</p>
        <div className="setting-row">
          <div>
            <strong>{t("data.snapshots.keep")}</strong>
            <p>{t("data.snapshots.keepHint")}</p>
          </div>
          <input
            type="number"
            min={1}
            max={20}
            value={snapshotKeep}
            aria-label={t("data.snapshots.keep")}
            onChange={(event) => void saveSnapshotKeep(event.target.value)}
            data-testid="snapshots-keep"
          />
        </div>
        {snapshotsError && (
          <p className="settings-warning" role="alert">
            {snapshotsError}
          </p>
        )}
        {snapshots.length === 0 ? (
          <p className="settings-footnote">{t("data.snapshots.empty")}</p>
        ) : (
          <ul className="data-snapshot-list">
            {snapshots.map((snapshot) => (
              <li key={snapshot.name} data-testid={`snapshot-${snapshot.name}`}>
                <div>
                  <strong>{snapshot.name}</strong>
                  <span>
                    {t(`data.snapshots.kind.${snapshot.kind}` as MessageKey)} ·{" "}
                    {formatBytes(snapshot.bytes)} · {formatDate(snapshot.createdAt, locale)}
                  </span>
                </div>
                <div className="data-snapshot-actions">
                  <button
                    type="button"
                    className="icon-button"
                    aria-label={t("data.snapshots.inspect")}
                    title={t("data.snapshots.inspect")}
                    disabled={snapshotBusy === snapshot.name}
                    onClick={() => void inspectSnapshot(snapshot.name)}
                    data-testid={`snapshot-inspect-${snapshot.name}`}
                  >
                    <Eye size={13} />
                  </button>
                  <button
                    type="button"
                    className="icon-button"
                    aria-label={t("data.snapshots.export")}
                    title={t("data.snapshots.export")}
                    onClick={() => void exportSnapshot(snapshot.name)}
                    data-testid={`snapshot-export-${snapshot.name}`}
                  >
                    <FileDown size={13} />
                  </button>
                  <button
                    type="button"
                    className="icon-button"
                    aria-label={t("data.snapshots.restore")}
                    title={t("data.snapshots.restore")}
                    disabled={snapshotBusy === snapshot.name}
                    onClick={() => setPendingSnapshotRestore(snapshot.name)}
                    data-testid={`snapshot-restore-${snapshot.name}`}
                  >
                    <RotateCcw size={13} />
                  </button>
                  <button
                    type="button"
                    className="icon-button"
                    aria-label={t("data.snapshots.delete")}
                    title={t("data.snapshots.delete")}
                    disabled={snapshotBusy === snapshot.name}
                    onClick={() => setPendingSnapshotDelete(snapshot.name)}
                    data-testid={`snapshot-delete-${snapshot.name}`}
                  >
                    <Trash2 size={13} />
                  </button>
                </div>
              </li>
            ))}
          </ul>
        )}
        {snapshotInspect && (
          <div className="callout info" data-testid="snapshot-inspect-report">
            <strong>{snapshotInspect.info.name}</strong>
            <p>
              {t("data.snapshots.inspectReport", {
                integrity: snapshotInspect.inspection.integrityOk
                  ? t("data.doctor.ok")
                  : t("data.doctor.corrupted"),
                schema: snapshotInspect.inspection.schemaVersion,
                current: snapshotInspect.inspection.currentSchemaVersion,
                sessions: snapshotInspect.inspection.counts.sessions,
                messages: snapshotInspect.inspection.counts.messages,
                documents: snapshotInspect.inspection.counts.documents,
              })}
              {snapshotInspect.inspection.newerSchema
                ? ` · ${t("data.snapshots.newerSchema")}`
                : ""}
            </p>
            <button type="button" className="text-button" onClick={() => setSnapshotInspect(null)}>
              {t("common.close")}
            </button>
          </div>
        )}
      </div>

      <div className="settings-subsection" data-testid="data-compact">
        <h4>
          <Database size={15} strokeWidth={1.5} /> {t("data.compact.title")}
        </h4>
        <p className="settings-footnote">{t("data.compact.hint")}</p>
        <div className="setting-row">
          <div>
            <strong>{t("data.compact.sizeLabel")}</strong>
            <p>{doctor ? formatBytes(doctor.databaseBytes) : "—"}</p>
          </div>
          <button
            type="button"
            className="cta-button"
            disabled={compactBusy}
            onClick={() => void optimizeDatabase()}
            data-testid="data-compact-button"
          >
            <RefreshCw size={13} strokeWidth={1.5} className={compactBusy ? "spin" : undefined} />
            {compactBusy ? t("data.compact.running") : t("data.compact.action")}
          </button>
        </div>
        {compactResult && (
          <p className="settings-footnote" role="status" data-testid="data-compact-result">
            {t("data.compact.done", {
              before: formatBytes(compactResult.beforeBytes),
              after: formatBytes(compactResult.afterBytes),
              saved: formatBytes(compactResult.savedBytes),
            })}
            {!compactResult.integrityAfterOk && ` · ${t("data.compact.integrityFailed")}`}
          </p>
        )}
        {compactResult && (
          <p className="settings-footnote" data-testid="data-compact-details">
            {compactResult.backupPath &&
              t("data.compact.backup", {
                path: compactResult.backupPath,
                size: formatBytes(compactResult.backupBytes ?? 0),
              })}
            {compactResult.backupPath ? " · " : ""}
            {t("data.compact.duration", {
              duration: formatDurationMs(compactResult.durationMs ?? 0),
            })}
            {" · "}
            {t("data.compact.wal", {
              before: formatBytes(compactResult.walBeforeBytes ?? 0),
              after: formatBytes(compactResult.walAfterBytes ?? 0),
            })}
            {" · "}
            {compactResult.walCheckpointed
              ? t("data.compact.walCheckpointed")
              : t("data.compact.walPending")}
          </p>
        )}
        {compactError && (
          <p className="settings-warning" role="alert">
            {compactError}
          </p>
        )}
      </div>

      <div className="settings-subsection">
        <h4>
          <Download size={15} strokeWidth={1.5} /> {t("data.export.title")}
        </h4>
        <p className="settings-footnote">{t("data.export.hint")}</p>
        <div className="setting-toggle">
          <span>
            <strong>{t("data.export.includeSecrets")}</strong>
            <span>{t("data.export.includeSecretsHint")}</span>
          </span>
          <button
            type="button"
            className={`switch ${includeSecrets ? "is-on" : ""}`}
            role="switch"
            aria-checked={includeSecrets}
            onClick={() => setIncludeSecrets((value) => !value)}
          >
            <span />
          </button>
        </div>
        {includeSecrets && (
          <p className="settings-warning" role="note">
            <ShieldAlert size={14} strokeWidth={1.5} /> {t("data.export.secretsWarning")}
          </p>
        )}
        <label className="field">
          <span>{t("data.export.recipient")}</span>
          <input
            type="text"
            value={get("backup.recipient", "")}
            placeholder="age1…"
            onChange={(event) => update("backup.recipient", event.target.value)}
            data-testid="export-recipient"
          />
          <span className="field-hint">{t("data.export.recipientHint")}</span>
        </label>
        {get("backup.recipient", "").trim() ? (
          <p className="settings-footnote" role="note">
            {t("data.export.recipientActive")}
          </p>
        ) : (
          <div className="data-passphrase">
            <label className="field">
              <span>{t("data.export.passphrase")}</span>
              <input
                type="password"
                autoComplete="new-password"
                value={exportPassphrase}
                onChange={(event) => setExportPassphrase(event.target.value)}
                data-testid="export-passphrase"
              />
              <span className="field-hint">{t("data.export.passphraseHint")}</span>
            </label>
            <label className="field">
              <span>{t("data.export.passphraseConfirm")}</span>
              <input
                type="password"
                autoComplete="new-password"
                value={exportPassphraseConfirm}
                onChange={(event) => setExportPassphraseConfirm(event.target.value)}
                data-testid="export-passphrase-confirm"
              />
            </label>
          </div>
        )}
        <div className="setting-row">
          <div>
            <strong>{t("data.export.action")}</strong>
            <p>{t("data.export.actionHint")}</p>
          </div>
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={requestExport}
            disabled={exportBusy}
          >
            <Download size={13} />
            {exportBusy ? t("data.export.working") : t("data.export.action")}
          </button>
        </div>
        {exportError && (
          <p className="settings-warning" role="alert">
            {exportError}
          </p>
        )}
      </div>

      <div className="settings-subsection" data-testid="backup-auto">
        <h4>
          <HardDrive size={15} strokeWidth={1.5} /> {t("data.auto.title")}
        </h4>
        <p className="settings-footnote">{t("data.auto.hint")}</p>
        <div className="setting-toggle">
          <span>
            <strong>{t("data.auto.enabled")}</strong>
            <span>{t("data.auto.enabledHint")}</span>
          </span>
          <button
            type="button"
            className={`switch ${get("backup.autoEnabled", "false") === "true" ? "is-on" : ""}`}
            role="switch"
            aria-checked={get("backup.autoEnabled", "false") === "true"}
            onClick={() =>
              update(
                "backup.autoEnabled",
                get("backup.autoEnabled", "false") === "true" ? "false" : "true",
              )
            }
          >
            <span />
          </button>
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("data.auto.interval")}</strong>
            <p>{t("data.auto.intervalHint")}</p>
          </div>
          <input
            type="number"
            aria-label={t("data.auto.interval")}
            min={1}
            max={168}
            disabled={get("backup.autoEnabled", "false") !== "true"}
            value={get("backup.autoIntervalHours", "24")}
            onChange={(event) => update("backup.autoIntervalHours", event.target.value)}
          />
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("data.auto.keep")}</strong>
            <p>{t("data.auto.keepHint")}</p>
          </div>
          <input
            type="number"
            aria-label={t("data.auto.keep")}
            min={1}
            max={60}
            disabled={get("backup.autoEnabled", "false") !== "true"}
            value={get("backup.autoKeep", "7")}
            onChange={(event) => update("backup.autoKeep", event.target.value)}
          />
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("data.auto.directory")}</strong>
            <p>{t("data.auto.directoryHint")}</p>
          </div>
          <input
            type="text"
            aria-label={t("data.auto.directory")}
            disabled={get("backup.autoEnabled", "false") !== "true"}
            value={get("backup.autoDirectory", "")}
            placeholder="~/.local/share/glm-desktop/backups/auto"
            onChange={(event) => update("backup.autoDirectory", event.target.value)}
          />
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("data.auto.syncDirectory")}</strong>
            <p>{t("data.auto.syncDirectoryHint")}</p>
          </div>
          <input
            type="text"
            aria-label={t("data.auto.syncDirectory")}
            disabled={get("backup.autoEnabled", "false") !== "true"}
            value={get("backup.syncDirectory", "")}
            placeholder="~/Nextcloud/glm-desktop-sync"
            onChange={(event) => update("backup.syncDirectory", event.target.value)}
          />
        </div>
      </div>

      <div className="settings-subsection" data-testid="backup-sync">
        <div className="data-subhead">
          <h4>
            <Laptop size={15} strokeWidth={1.5} /> {t("data.sync.title")}
          </h4>
          <button
            type="button"
            className="cta-button"
            onClick={() => void refreshSync()}
            disabled={syncBusy}
          >
            <RefreshCw size={13} strokeWidth={1.5} />
            {t("data.sync.refresh")}
          </button>
        </div>
        <p className="settings-footnote">{t("data.sync.hint")}</p>
        <label className="field">
          <span>{t("data.sync.machineName")}</span>
          <input
            type="text"
            value={get("backup.syncMachineName", "")}
            placeholder={sync?.machineName ?? ""}
            onChange={(event) => update("backup.syncMachineName", event.target.value)}
            data-testid="sync-machine-name"
          />
          <span className="field-hint">{t("data.sync.machineNameHint")}</span>
        </label>
        {sync && (
          <p className="settings-footnote" data-testid="sync-state">
            <strong>{t("data.sync.statusLabel")} :</strong>{" "}
            {t(`data.sync.state.${sync.state}` as MessageKey)}
            {sync.configured && sync.directory ? (
              <>
                {" · "}
                <span className="settings-mono">{sync.directory}</span>
              </>
            ) : null}
          </p>
        )}
        {sync?.configured ? (
          <>
            <div className="setting-row">
              <div>
                <strong>{t("data.sync.publish")}</strong>
                <p>{t("data.sync.publishHint")}</p>
              </div>
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => void publishSync()}
                disabled={syncBusy}
                data-testid="sync-publish"
              >
                <Upload size={13} />
                {syncBusy ? t("data.sync.publishing") : t("data.sync.publish")}
              </button>
            </div>
            <label className="field">
              <span>{t("data.sync.passphrase")}</span>
              <input
                type="password"
                autoComplete="current-password"
                value={syncPassphrase}
                onChange={(event) => setSyncPassphrase(event.target.value)}
                data-testid="sync-passphrase"
              />
              <span className="field-hint">{t("data.sync.passphraseHint")}</span>
            </label>
            <h5>{t("data.sync.machines")}</h5>
            {sync.machines.length === 0 ? (
              <p className="settings-footnote">{t("data.sync.noMachines")}</p>
            ) : (
              <ul className="data-backup-list" data-testid="sync-machines">
                {sync.machines.map((machine) => (
                  <li key={machine.machineId}>
                    <span>
                      <strong>{machine.machineName || machine.machineId}</strong>{" "}
                      <span className="settings-mono">
                        {formatDate(machine.createdAt, locale)} · {formatBytes(machine.bytes)} ·{" "}
                        {machine.counts.sessions} {t("data.count.sessions").toLowerCase()}
                      </span>{" "}
                      {machine.isSelf && (
                        <span className="data-ok">{t("data.sync.badge.self")}</span>
                      )}{" "}
                      {machine.applied && (
                        <span className="data-ok">{t("data.sync.badge.applied")}</span>
                      )}{" "}
                      {!machine.available && (
                        <span className="data-error">{t("data.sync.badge.missing")}</span>
                      )}
                    </span>
                    {!machine.isSelf && machine.available && (
                      <span className="data-sync-actions">
                        <button
                          type="button"
                          className="cta-button"
                          disabled={syncBusy}
                          onClick={() => setSyncConfirm({ machine, mode: "merge" })}
                          data-testid={`sync-merge-${machine.machineId}`}
                        >
                          {t("data.sync.merge")}
                        </button>
                        <button
                          type="button"
                          className="cta-button"
                          disabled={syncBusy}
                          onClick={() => setSyncConfirm({ machine, mode: "overwrite" })}
                          data-testid={`sync-overwrite-${machine.machineId}`}
                        >
                          {t("data.sync.overwrite")}
                        </button>
                      </span>
                    )}
                  </li>
                ))}
              </ul>
            )}
            {syncBusy && <p className="settings-footnote">{t("data.sync.working")}</p>}
            {lastSyncApply && (
              <div className="data-restore-result" role="status">
                <p>
                  {t("data.sync.result", {
                    sessions: lastSyncApply.counts.sessions,
                    messages: lastSyncApply.counts.messages,
                  })}
                </p>
                <p className="settings-footnote">{t("data.sync.appliedNote")}</p>
                {lastSyncApply.preRestoreBackup && (
                  <p className="settings-mono">
                    {t("data.restore.preBackup", { path: lastSyncApply.preRestoreBackup })}
                  </p>
                )}
                {lastSyncApply.warnings.map((warning) => (
                  <p className="settings-warning" key={warning}>
                    {warning}
                  </p>
                ))}
              </div>
            )}
          </>
        ) : (
          <p className="settings-footnote">{t("data.sync.notConfigured")}</p>
        )}
        {syncError && (
          <p className="settings-warning" role="alert">
            {t("data.sync.errorLabel")} : {syncError}
          </p>
        )}
      </div>

      <div className="settings-subsection" data-testid="age-identity">
        <h4>
          <KeyRound size={15} strokeWidth={1.5} /> {t("data.age.title")}
        </h4>
        <p className="settings-footnote">{t("data.age.hint")}</p>
        {ageRecipient ? (
          <>
            <p className="settings-mono" data-testid="age-recipient">
              {ageRecipient}
            </p>
            <div className="setting-row">
              <div>
                <strong>{t("data.age.useOwn")}</strong>
                <p>{t("data.age.useOwnHint")}</p>
              </div>
              <button
                type="button"
                className="cta-button"
                onClick={() => update("backup.recipient", ageRecipient)}
              >
                {t("data.age.useOwnAction")}
              </button>
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("data.age.exportTitle")}</strong>
                <p>{t("data.age.exportHint")}</p>
              </div>
              <button type="button" className="cta-button" onClick={() => void revealIdentity()}>
                {ageSecret ? t("data.age.hideAction") : t("data.age.exportAction")}
              </button>
            </div>
            {ageSecret && (
              <div role="note">
                <p className="settings-warning">
                  <ShieldAlert size={14} strokeWidth={1.5} /> {t("data.age.secretWarning")}
                </p>
                <label className="field">
                  <span>{t("data.age.secretLabel")}</span>
                  <input
                    type="text"
                    readOnly
                    value={ageSecret}
                    onFocus={(event) => event.currentTarget.select()}
                    data-testid="age-secret"
                  />
                </label>
              </div>
            )}
          </>
        ) : (
          <div className="setting-row">
            <div>
              <strong>{t("data.age.none")}</strong>
              <p>{t("data.age.noneHint")}</p>
            </div>
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => void generateIdentity()}
              disabled={ageBusy}
            >
              <KeyRound size={13} />
              {t("data.age.generate")}
            </button>
          </div>
        )}
        <div className="setting-row">
          <div>
            <strong>{t("data.age.importTitle")}</strong>
            <p>{t("data.age.importHint")}</p>
          </div>
          <input
            type="password"
            aria-label={t("data.age.importTitle")}
            value={ageImport}
            placeholder="AGE-SECRET-KEY-1…"
            onChange={(event) => setAgeImport(event.target.value)}
          />
          <button
            type="button"
            className="cta-button"
            onClick={() => void importIdentity()}
            disabled={ageBusy || !ageImport.trim()}
          >
            {t("data.age.importAction")}
          </button>
        </div>
        {ageError && (
          <p className="settings-warning" role="alert">
            {ageError}
          </p>
        )}
      </div>

      <div className="settings-subsection" data-testid="vault-age">
        <h4>
          <Lock size={15} strokeWidth={1.5} /> {t("data.vault.title")}
        </h4>
        <p className="settings-footnote">{t("data.vault.hint")}</p>
        {vault && (
          <div className="setting-row">
            <div>
              <strong>{t("data.vault.localTitle")}</strong>
              <p className="settings-mono">{vault.path}</p>
              <p className="settings-footnote">
                {vault.exists
                  ? t("data.vault.localState", {
                      mode: t(`data.vault.mode.${vault.mode}` as MessageKey),
                      size: formatBytes(vault.bytes),
                      date: formatDate(vault.modifiedAt, locale),
                    })
                  : t("data.vault.empty")}
              </p>
            </div>
            <button
              type="button"
              className="cta-button"
              onClick={() => void refreshVault()}
              disabled={vaultBusy}
            >
              <RefreshCw size={13} strokeWidth={1.5} />
              {t("data.sync.refresh")}
            </button>
          </div>
        )}
        <label className="field">
          <span>{t("data.vault.passphrase")}</span>
          <input
            type="password"
            autoComplete="current-password"
            value={vaultPassphrase}
            onChange={(event) => setVaultPassphrase(event.target.value)}
            data-testid="vault-passphrase"
          />
          <span className="field-hint">
            {vaultRecipientValue()
              ? t("data.vault.passphraseRecipientHint")
              : t("data.vault.passphraseHint")}
          </span>
        </label>
        <div className="setting-row">
          <div>
            <strong>{t("data.vault.saveLocal")}</strong>
            <p>{t("data.vault.saveLocalHint")}</p>
          </div>
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => void runVaultLocalSave()}
            disabled={vaultBusy}
            data-testid="vault-save-local"
          >
            <Lock size={13} />
            {t("data.vault.saveLocal")}
          </button>
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("data.vault.exportAction")}</strong>
            <p>{t("data.vault.exportHint")}</p>
          </div>
          <button
            type="button"
            className="cta-button"
            onClick={() => void runVaultExport()}
            disabled={vaultBusy}
            data-testid="vault-export"
          >
            <Download size={13} />
            {t("data.vault.exportAction")}
          </button>
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("data.vault.importAction")}</strong>
            <p>{t("data.vault.importHint")}</p>
          </div>
          <button
            type="button"
            className="cta-button"
            onClick={() => void chooseVaultImport()}
            disabled={vaultBusy}
            data-testid="vault-choose-import"
          >
            <Upload size={13} />
            {t("data.vault.importAction")}
          </button>
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("data.vault.restoreLocal")}</strong>
            <p>{t("data.vault.restoreLocalHint")}</p>
          </div>
          <button
            type="button"
            className="cta-button"
            onClick={() => void runVaultLocalImport()}
            disabled={vaultBusy || !vault?.exists}
            data-testid="vault-restore-local"
          >
            <RotateCcw size={13} />
            {t("data.vault.restoreLocal")}
          </button>
        </div>
        {vaultPreview && (
          <div className="data-inspect" data-testid="vault-inspect">
            <div className="data-inspect-head">
              <strong>
                {t("data.vault.inspectTitle")} · {vaultPreview.format} v{vaultPreview.version}
              </strong>
              <span>{formatDate(vaultPreview.createdAt, locale)}</span>
            </div>
            <p className="settings-footnote">
              {formatBytes(vaultPreview.bytes)} ·{" "}
              {t(`data.vault.mode.${vaultPreview.mode}` as MessageKey)} ·{" "}
              {t("data.vault.accountsCount", { count: vaultPreview.accounts.length })}
            </p>
            {vaultPreview.accounts.length > 0 && (
              <p className="settings-mono">{vaultPreview.accounts.join(", ")}</p>
            )}
            <div className="setting-row">
              <div>
                <strong>{t("data.vault.importConfirm")}</strong>
                <p className="settings-footnote">{t("data.vault.importConfirmHint")}</p>
              </div>
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => void runVaultImport()}
                disabled={vaultBusy}
                data-testid="vault-import"
              >
                <Upload size={13} />
                {t("data.vault.importConfirm")}
              </button>
            </div>
          </div>
        )}
        {vaultError && (
          <p className="settings-warning" role="alert">
            {t("data.vault.errorLabel")} : {vaultError}
          </p>
        )}
      </div>

      <div className="settings-subsection" data-testid="age-rotate">
        <h4>
          <KeyRound size={15} strokeWidth={1.5} /> {t("data.rotate.title")}
        </h4>
        <p className="settings-footnote">{t("data.rotate.hint")}</p>
        <div className="data-passphrase">
          <label className="field">
            <span>{t("data.rotate.old")}</span>
            <input
              type="password"
              autoComplete="current-password"
              value={rotateOld}
              onChange={(event) => setRotateOld(event.target.value)}
              data-testid="rotate-old"
            />
          </label>
          <label className="field">
            <span>{t("data.rotate.new")}</span>
            <input
              type="password"
              autoComplete="new-password"
              value={rotateNew}
              onChange={(event) => setRotateNew(event.target.value)}
              data-testid="rotate-new"
            />
            <span className="field-hint">
              {vaultRecipientValue() ? t("data.rotate.recipientActive") : t("data.rotate.newHint")}
            </span>
          </label>
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("data.rotate.bundle")}</strong>
            <p>{t("data.rotate.bundleHint")}</p>
          </div>
          <button
            type="button"
            className="cta-button"
            onClick={() => void rotateBundle()}
            disabled={rotateBusy}
            data-testid="rotate-bundle"
          >
            <RefreshCw size={13} />
            {t("data.rotate.bundle")}
          </button>
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("data.rotate.vault")}</strong>
            <p>{t("data.rotate.vaultHint")}</p>
          </div>
          <button
            type="button"
            className="cta-button"
            onClick={() => void rotateLocalVault()}
            disabled={rotateBusy || !vault?.exists}
            data-testid="rotate-vault"
          >
            <RefreshCw size={13} />
            {t("data.rotate.vault")}
          </button>
        </div>
        {rotateError && (
          <p className="settings-warning" role="alert">
            {t("data.rotate.error")} : {rotateError}
          </p>
        )}
      </div>

      <div className="settings-subsection">
        <h4>
          <Upload size={15} strokeWidth={1.5} /> {t("data.restore.title")}
        </h4>
        <p className="settings-footnote">{t("data.restore.hint")}</p>
        <label className="field">
          <span>{t("data.restore.passphrase")}</span>
          <input
            type="password"
            autoComplete="current-password"
            value={restorePassphrase}
            onChange={(event) => setRestorePassphrase(event.target.value)}
            placeholder={t("data.restore.passphrasePlaceholder")}
            data-testid="restore-passphrase"
          />
          <span className="field-hint">{t("data.restore.passphraseHint")}</span>
        </label>
        <div className="setting-row">
          <div>
            <strong>{t("data.restore.choose")}</strong>
            <p>{restorePath ?? t("data.restore.noFile")}</p>
          </div>
          <button
            type="button"
            className="cta-button"
            onClick={() => void chooseRestoreBundle()}
            disabled={inspectBusy}
          >
            <Database size={13} />
            {inspectBusy ? t("data.restore.inspecting") : t("data.restore.chooseAction")}
          </button>
        </div>
        {restorePath && !inspect && (
          <div className="setting-row">
            <div>
              <strong>{t("data.restore.retryInspect")}</strong>
            </div>
            <button
              type="button"
              className="cta-button"
              onClick={() => void retryRestoreInspection()}
              disabled={inspectBusy}
            >
              <Database size={13} />
              {inspectBusy ? t("data.restore.inspecting") : t("data.restore.retryInspect")}
            </button>
          </div>
        )}

        {inspect && (
          <div className="data-inspect" data-testid="backup-inspect">
            <div className="data-inspect-head">
              <strong>
                {t("data.inspect.title")} · {inspect.manifest.appVersion}
              </strong>
              <span>
                {t("data.inspect.created", {
                  date: formatDate(inspect.manifest.createdAt, locale),
                })}
              </span>
            </div>
            <p className="settings-footnote">
              {t("data.inspect.schema", {
                schema: inspect.manifest.schemaVersion,
                current: inspect.inspection.currentSchemaVersion,
              })}{" "}
              · {formatBytes(inspect.bytes)} ·{" "}
              {inspect.encrypted ? t("data.inspect.encrypted") : t("data.inspect.unencrypted")}
            </p>
            {inspect.warnings.length > 0 && (
              <ul className="data-warnings">
                {inspect.warnings.map((warning) => (
                  <li key={warning}>{warning}</li>
                ))}
              </ul>
            )}
            <div className="data-counts">
              {countsRows(inspect.manifest.counts).map(([key, value]) => (
                <span key={key}>
                  {t(key)} : <strong>{value}</strong>
                </span>
              ))}
            </div>
            <p className="settings-footnote">
              {t("data.inspect.conflicts", {
                count: Object.values(inspect.inspection.conflicts).reduce(
                  (sum, value) => sum + value,
                  0,
                ),
              })}
            </p>
            <label className="field">
              <span>{t("data.restore.mode")}</span>
              <select value={mode} onChange={(event) => setMode(event.target.value as RestoreMode)}>
                {RESTORE_MODES.map((entry) => (
                  <option key={entry} value={entry}>
                    {t(`data.mode.${entry}` as MessageKey)}
                  </option>
                ))}
              </select>
              <span className="field-hint">{t(`data.mode.${mode}Hint` as MessageKey)}</span>
            </label>
            {inspect.manifest.includesSecrets && (
              <div className="setting-toggle">
                <span>
                  <strong>{t("data.restore.secrets")}</strong>
                  <span>{t("data.restore.secretsHint")}</span>
                </span>
                <button
                  type="button"
                  className={`switch ${restoreSecrets ? "is-on" : ""}`}
                  role="switch"
                  aria-checked={restoreSecrets}
                  onClick={() => setRestoreSecrets((value) => !value)}
                >
                  <span />
                </button>
              </div>
            )}
            <div className="setting-row">
              <div>
                <strong>{t("data.restore.action")}</strong>
                <p>{t("data.restore.actionHint")}</p>
              </div>
              <button
                type="button"
                className="cta-button cta-primary"
                disabled={!canRestore}
                onClick={() => setRestoreConfirmOpen(true)}
              >
                <Upload size={13} />
                {restoreBusy ? t("data.restore.working") : t("data.restore.action")}
              </button>
            </div>
          </div>
        )}

        {lastRestore && (
          <div className="data-restore-result" role="status">
            <p>
              {t("data.restore.result", {
                mode: t(`data.mode.${lastRestore.mode}` as MessageKey),
                sessions: lastRestore.counts.sessions,
                messages: lastRestore.counts.messages,
              })}
              {lastRestore.countsMatch === false
                ? ` · ${t("data.restore.countsMismatch")}`
                : lastRestore.countsMatch === true
                  ? ` · ${t("data.restore.countsMatch")}`
                  : ""}
            </p>
            {lastRestore.preRestoreBackup && (
              <p className="settings-mono">
                {t("data.restore.preBackup", { path: lastRestore.preRestoreBackup })}
              </p>
            )}
            {lastRestore.warnings.map((warning) => (
              <p className="settings-warning" key={warning}>
                {warning}
              </p>
            ))}
            {inTauri() && (
              <button
                type="button"
                className="cta-button"
                onClick={() => void invoke("restart_app")}
              >
                <RotateCcw size={13} />
                {t("data.restore.restart")}
              </button>
            )}
          </div>
        )}

        {restoreError && (
          <p className="settings-warning" role="alert">
            {restoreError}
          </p>
        )}
      </div>

      <ConfirmDialog
        open={exportConfirmOpen}
        title={t("data.export.secretsTitle")}
        message={t("data.export.secretsConfirm")}
        confirmLabel={t("data.export.includeSecretsConfirm")}
        onConfirm={() => void runExport(true)}
        onCancel={() => setExportConfirmOpen(false)}
      />
      <ConfirmDialog
        open={Boolean(syncConfirm)}
        title={t("data.sync.confirmTitle")}
        message={t(`data.sync.confirmMessage.${syncConfirm?.mode ?? "merge"}` as MessageKey, {
          name: syncConfirm?.machine.machineName || syncConfirm?.machine.machineId || "",
        })}
        confirmLabel={t(`data.sync.${syncConfirm?.mode ?? "merge"}` as MessageKey)}
        onConfirm={() => void runSyncApply()}
        onCancel={() => setSyncConfirm(null)}
      />
      <ConfirmDialog
        open={restoreConfirmOpen}
        title={t("data.restore.confirmTitle")}
        message={t(`data.restore.confirmMessage.${mode}` as MessageKey, {
          secrets: inspect?.manifest.includesSecrets ? 1 : 0,
        })}
        confirmLabel={t("data.restore.action")}
        onConfirm={() => void runRestore()}
        onCancel={() => setRestoreConfirmOpen(false)}
      />
      <ConfirmDialog
        open={pendingSnapshotRestore !== null}
        title={t("data.snapshots.restoreTitle")}
        message={t("data.snapshots.restoreConfirm", { name: pendingSnapshotRestore ?? "" })}
        confirmLabel={t("data.snapshots.restore")}
        onConfirm={() => {
          if (pendingSnapshotRestore) void restoreSnapshot(pendingSnapshotRestore);
        }}
        onCancel={() => setPendingSnapshotRestore(null)}
      />
      <ConfirmDialog
        open={pendingSnapshotDelete !== null}
        title={t("data.snapshots.deleteTitle")}
        message={t("data.snapshots.deleteConfirm", { name: pendingSnapshotDelete ?? "" })}
        confirmLabel={t("data.snapshots.delete")}
        onConfirm={() => {
          if (pendingSnapshotDelete) void deleteSnapshot(pendingSnapshotDelete);
        }}
        onCancel={() => setPendingSnapshotDelete(null)}
      />
      <ConfirmDialog
        open={profileConfirmOpen && profilePreview !== null}
        title={t(
          profilePreview?.mode === "replace"
            ? "data.profile.confirmReplaceTitle"
            : "data.profile.confirmMergeTitle",
        )}
        message={t(
          profilePreview?.mode === "replace"
            ? "data.profile.confirmReplaceMessage"
            : "data.profile.confirmMergeMessage",
        )}
        confirmLabel={t("data.profile.importAction")}
        onCancel={() => setProfileConfirmOpen(false)}
        onConfirm={() => void runProfileImport()}
      />
    </>
  );
}
