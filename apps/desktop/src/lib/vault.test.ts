import { beforeEach, describe, expect, it } from "vitest";
import {
  pickVaultExportPath,
  pickVaultImportPath,
  vaultExport,
  vaultImport,
  vaultInspect,
  vaultLocalImport,
  vaultLocalSave,
  vaultStatus,
} from "./vault";

describe("vault API", () => {
  beforeEach(() => {
    delete (window as unknown as { __glmE2E?: unknown }).__glmE2E;
  });

  it("retourne un statut vide sans Tauri", async () => {
    const status = await vaultStatus();
    expect(status.exists).toBe(false);
    expect(status.mode).toBe("none");
  });

  it("utilise les mocks E2E pour export, inspection, import et coffre local", async () => {
    const mock = {
      calls: [] as string[],
      exportPath: "/tmp/choisi.glmvault",
      importPath: "/tmp/import.glmvault",
    };
    (window as unknown as { __glmE2E?: unknown }).__glmE2E = { vault: mock };
    expect(await pickVaultExportPath("defaut.glmvault")).toBe("/tmp/choisi.glmvault");
    expect(await pickVaultImportPath()).toBe("/tmp/import.glmvault");
    const initial = await vaultStatus();
    expect(initial.exists).toBe(false);
    const saved = await vaultLocalSave("phrase-coffre", "");
    expect(saved.encrypted).toBe(true);
    expect(saved.mode).toBe("passphrase");
    const after = await vaultStatus();
    expect(after.exists).toBe(true);
    expect(after.mode).toBe("passphrase");
    const exported = await vaultExport("/tmp/v.glmvault", "", "age1destinataire");
    expect(exported.mode).toBe("recipient");
    const inspected = await vaultInspect("/tmp/v.glmvault", "phrase-coffre");
    expect(inspected.accounts).toContain("deepseek");
    const imported = await vaultImport("/tmp/v.glmvault", "phrase-coffre");
    expect(imported.imported).toBe(2);
    const localImported = await vaultLocalImport("phrase-coffre");
    expect(localImported.imported).toBe(2);
    expect(mock.calls).toEqual([
      "vault:pickExport",
      "vault:pickImport",
      "vault:status",
      "vault:localSave:passphrase",
      "vault:status",
      "vault:export:recipient",
      "vault:inspect",
      "vault:import",
      "vault:localImport",
    ]);
  });
});
