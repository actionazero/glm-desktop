import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  VaultExportResult,
  VaultImportResult,
  VaultInspectResult,
  VaultStatus,
} from "@glm/shared";
import { inTauri } from "./tauri";

export interface VaultE2EMock {
  status?: VaultStatus;
  exportResult?: VaultExportResult;
  inspectResult?: VaultInspectResult;
  importResult?: VaultImportResult;
  exportPath?: string | null;
  importPath?: string | null;
  calls?: string[];
}

function vaultMock(): VaultE2EMock | undefined {
  return (window as unknown as { __glmE2E?: { vault?: VaultE2EMock } }).__glmE2E?.vault;
}

function defaultVaultStatus(): VaultStatus {
  return {
    path: "~/.local/share/glm-desktop/vault.glmvault",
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

function defaultExport(path: string, accounts: number, mode: string): VaultExportResult {
  return {
    path,
    bytes: 512,
    accounts,
    encrypted: true,
    mode,
    sha256: "0".repeat(64),
  };
}

export async function vaultStatus(): Promise<VaultStatus> {
  if (!inTauri()) {
    const mock = vaultMock();
    mock?.calls?.push("vault:status");
    return mock?.status ?? defaultVaultStatus();
  }
  return invoke<VaultStatus>("vault_status");
}

export async function vaultExport(
  path: string,
  passphrase: string,
  recipient: string,
): Promise<VaultExportResult> {
  if (!inTauri()) {
    const mock = vaultMock();
    const mode = recipient.trim() ? "recipient" : "passphrase";
    mock?.calls?.push(`vault:export:${mode}`);
    const result = mock?.exportResult ?? defaultExport(path, 2, mode);
    if (mock?.status) {
      mock.status = {
        ...mock.status,
        exists: mock.status.exists || path.startsWith(mock.status.path),
        lastExportAt: Date.now(),
        lastPath: path,
      };
    }
    return result;
  }
  return invoke<VaultExportResult>("vault_export", {
    path,
    passphrase,
    recipient: recipient.trim() || null,
  });
}

export async function vaultInspect(path: string, passphrase: string): Promise<VaultInspectResult> {
  if (!inTauri()) {
    const mock = vaultMock();
    mock?.calls?.push("vault:inspect");
    return (
      mock?.inspectResult ?? {
        path,
        bytes: 512,
        encrypted: true,
        mode: "passphrase",
        format: "glm-desktop-vault",
        version: 1,
        appVersion: "2.30.0",
        createdAt: Date.now(),
        accounts: ["deepseek", "server-token"],
        sha256: "0".repeat(64),
      }
    );
  }
  return invoke<VaultInspectResult>("vault_inspect", { path, passphrase });
}

export async function vaultImport(path: string, passphrase: string): Promise<VaultImportResult> {
  if (!inTauri()) {
    const mock = vaultMock();
    mock?.calls?.push("vault:import");
    return (
      mock?.importResult ?? {
        path,
        imported: 2,
        skipped: [],
        accounts: ["deepseek", "server-token"],
      }
    );
  }
  return invoke<VaultImportResult>("vault_import", { path, passphrase });
}

export async function vaultLocalSave(
  passphrase: string,
  recipient: string,
): Promise<VaultExportResult> {
  if (!inTauri()) {
    const mock = vaultMock();
    const mode = recipient.trim() ? "recipient" : "passphrase";
    mock?.calls?.push(`vault:localSave:${mode}`);
    const status = mock?.status ?? defaultVaultStatus();
    const result = mock?.exportResult ?? defaultExport(status.path, 2, mode);
    if (mock) {
      mock.status = {
        ...status,
        exists: true,
        bytes: result.bytes,
        modifiedAt: Date.now(),
        encrypted: true,
        mode,
        lastExportAt: Date.now(),
        lastPath: status.path,
      };
    }
    return result;
  }
  return invoke<VaultExportResult>("vault_local_save", {
    passphrase,
    recipient: recipient.trim() || null,
  });
}

export async function vaultLocalImport(passphrase: string): Promise<VaultImportResult> {
  if (!inTauri()) {
    const mock = vaultMock();
    mock?.calls?.push("vault:localImport");
    return (
      mock?.importResult ?? {
        path: mock?.status?.path ?? "~/.local/share/glm-desktop/vault.glmvault",
        imported: 2,
        skipped: [],
        accounts: ["deepseek", "server-token"],
      }
    );
  }
  return invoke<VaultImportResult>("vault_local_import", { passphrase });
}

export async function pickVaultExportPath(defaultName: string): Promise<string | null> {
  if (!inTauri()) {
    const mock = vaultMock();
    mock?.calls?.push("vault:pickExport");
    return mock?.exportPath ?? defaultName;
  }
  const selected = await save({
    title: defaultName,
    defaultPath: defaultName,
    filters: [{ name: "Coffre GLM Desktop", extensions: ["glmvault"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickVaultImportPath(): Promise<string | null> {
  if (!inTauri()) {
    const mock = vaultMock();
    mock?.calls?.push("vault:pickImport");
    return mock?.importPath ?? "/tmp/glm-desktop-vault.glmvault";
  }
  const selected = await open({
    title: "Coffre GLM Desktop",
    multiple: false,
    directory: false,
    filters: [{ name: "Coffre GLM Desktop", extensions: ["glmvault"] }],
  });
  return typeof selected === "string" ? selected : null;
}
