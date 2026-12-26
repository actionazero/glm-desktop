//! Suite E2E du coffre age local : statut, enregistrement local, export,
//! inspection et import dans le Secret Service (mocks locaux).

import { expect, test, type Page } from "@playwright/test";

const STATUS = {
  path: "/home/e2e/.local/share/glm-desktop/vault.glmvault",
  exists: false,
  bytes: 0,
  modifiedAt: null,
  encrypted: false,
  mode: "none",
  lastExportAt: null,
  lastImportAt: null,
  lastPath: null,
};

const INSPECT = {
  path: "/home/e2e/import.glmvault",
  bytes: 640,
  encrypted: true,
  mode: "passphrase",
  format: "glm-desktop-vault",
  version: 1,
  appVersion: "2.30.0",
  createdAt: Date.now() - 60_000,
  accounts: ["deepseek", "server-token"],
  sha256: "b".repeat(64),
};

const IMPORT = {
  path: "/home/e2e/import.glmvault",
  imported: 2,
  skipped: [],
  accounts: ["deepseek", "server-token"],
};

async function openVaultSettings(page: Page) {
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(
    ({ status, inspect, imported }) => {
      const e2e = (
        window as unknown as {
          __glmE2E?: { seed: () => void; vault?: Record<string, unknown> };
        }
      ).__glmE2E;
      if (!e2e) throw new Error("Point d'entrée E2E absent");
      e2e.seed();
      e2e.vault = {
        calls: [] as string[],
        status,
        inspectResult: inspect,
        importResult: imported,
        exportPath: "/home/e2e/export.glmvault",
        importPath: "/home/e2e/import.glmvault",
      };
    },
    { status: STATUS, inspect: INSPECT, imported: IMPORT },
  );
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Données", exact: true }).click();
  await expect(page.getByTestId("vault-age")).toBeVisible();
}

async function vaultCalls(page: Page): Promise<string[]> {
  return page.evaluate(
    () => (window as unknown as { __glmE2E: { vault: { calls: string[] } } }).__glmE2E.vault.calls,
  );
}

test("coffre age local — statut vide, enregistrement local, export, inspection et import", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1024, height: 900 });
  await openVaultSettings(page);
  const section = page.getByTestId("vault-age");
  await expect(section).toContainText("Aucun coffre local enregistré.");
  await expect(section).toContainText("vault.glmvault");

  await page.getByTestId("vault-passphrase").fill("phrase-e2e-coffre");
  await page.getByTestId("vault-save-local").click();
  await expect(page.locator(".settings-notice")).toContainText("Coffre local enregistré");
  await expect(section).toContainText("Phrase secrète (scrypt)");

  await page.getByTestId("vault-export").click();
  await expect(page.locator(".settings-notice")).toContainText("exporté");
  await expect(section.getByTestId("vault-restore-local")).toBeEnabled();

  await page.getByTestId("vault-choose-import").click();
  const preview = page.getByTestId("vault-inspect");
  await expect(preview).toBeVisible();
  await expect(preview).toContainText("glm-desktop-vault v1");
  await expect(preview).toContainText("deepseek, server-token");
  await preview.getByTestId("vault-import").click();
  await expect(page.locator(".settings-notice")).toContainText("2 secret(s) importé(s)");
  await expect(page.getByTestId("vault-inspect")).toHaveCount(0);

  await page.getByTestId("vault-restore-local").click();
  await expect(page.locator(".settings-notice")).toContainText("2 secret(s) importé(s)");

  const calls = await vaultCalls(page);
  expect(calls).toContain("vault:status");
  expect(calls).toContain("vault:localSave:passphrase");
  expect(calls).toContain("vault:export:passphrase");
  expect(calls).toContain("vault:inspect");
  expect(calls).toContain("vault:import");
  expect(calls).toContain("vault:localImport");
});
