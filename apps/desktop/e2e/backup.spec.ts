//! Suite E2E de la sauvegarde/restauration : inspection dry-run, stratégies,
//! option secrets désactivée par défaut et confirmation, avec mocks locaux.

import { expect, test, type Page } from "@playwright/test";

const COUNTS = {
  sessions: 3,
  messages: 12,
  bots: 12,
  subagentTemplates: 10,
  customAgents: 1,
  documents: 4,
  documentChunks: 18,
  automations: 2,
  prompts: 5,
  settings: 17,
  connections: 11,
  providers: 5,
  images: 2,
  memories: 4,
  userMemories: 3,
  agentRuns: 1,
};

const EMPTY_CONFLICTS = {
  sessions: 0,
  bots: 0,
  subagentTemplates: 0,
  customAgents: 0,
  documents: 0,
  automations: 0,
  prompts: 0,
  settings: 0,
};

async function openDataSettings(page: Page) {
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(
    ({ counts, conflicts }) => {
      const e2e = (
        window as unknown as {
          __glmE2E?: {
            seed: () => void;
            backup?: Record<string, unknown>;
          };
        }
      ).__glmE2E;
      if (!e2e) throw new Error("Point d'entrée E2E absent");
      e2e.seed();
      e2e.backup = {
        calls: [] as string[],
        exportPath: "/tmp/e2e-export.glmbackup",
        restorePath: "/tmp/e2e-restore.glmbackup",
        doctor: {
          databaseBytes: 245_760,
          integrityOk: true,
          schemaVersion: 23,
          counts,
          dataDir: "/home/e2e/.local/share/glm-desktop",
          backupsDir: "/home/e2e/.local/share/glm-desktop/backups",
          backups: [
            {
              name: "glm-pre-migration-v21-1.db",
              path: "/home/e2e/.local/share/glm-desktop/backups/glm-pre-migration-v21-1.db",
              bytes: 120_000,
              createdAt: Date.now() - 3600_000,
              kind: "migration",
            },
          ],
          lastBackup: {
            name: "glm-pre-migration-v21-1.db",
            path: "/home/e2e/.local/share/glm-desktop/backups/glm-pre-migration-v21-1.db",
            bytes: 120_000,
            createdAt: Date.now() - 3600_000,
            kind: "migration",
          },
          lastExportAt: null,
          lastExportPath: null,
          lastBundleIntegrity: null,
          lastBundleEncrypted: null,
          lastRestoreAt: null,
        },
        exportResult: {
          path: "/tmp/e2e-export.glmbackup",
          bytes: 512_000,
          counts,
          includesSecrets: false,
          secretsExported: 0,
          encrypted: true,
        },
        inspect: {
          path: "/tmp/e2e-restore.glmbackup",
          bytes: 512_000,
          manifest: {
            format: "glm-desktop-backup",
            formatVersion: 2,
            appVersion: "2.8.0",
            schemaVersion: 23,
            createdAt: Date.now() - 86_400_000,
            includesSecrets: true,
            encrypted: true,
            counts,
            databaseSha256: "a".repeat(64),
            secretsAccounts: ["provider/demo"],
          },
          inspection: {
            schemaVersion: 23,
            currentSchemaVersion: 22,
            integrityOk: true,
            olderSchema: false,
            newerSchema: false,
            counts,
            conflicts: { ...conflicts, sessions: 1, prompts: 2 },
          },
          currentCounts: counts,
          warnings: [
            "3 identifiant(s) en conflit avec les données actuelles.",
            "Ce bundle contient des secrets chiffrés avec age : ne partagez ni le fichier ni sa phrase secrète, et confirmez leur restauration.",
          ],
          encrypted: true,
        },
        restoreResult: {
          path: "/tmp/e2e-restore.glmbackup",
          mode: "merge",
          schemaVersion: 22,
          counts,
          countsMatch: null,
          preRestoreBackup: "/home/e2e/.local/share/glm-desktop/backups/glm-pre-restore.db",
          secretsRestored: 0,
          warnings: ["Secrets présents dans le bundle mais non restaurés (option décochée)."],
        },
      };
    },
    { counts: COUNTS, conflicts: EMPTY_CONFLICTS },
  );

  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await expect(page.locator(".settings-view")).toBeVisible();
  await page.locator(".settings-nav").getByRole("button", { name: "Données", exact: true }).click();
  await expect(page.getByTestId("data-doctor")).toBeVisible();
}

test("exporte un bundle, secrets exclus par défaut et confirmés si activés", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 900 });
  await openDataSettings(page);

  await expect(page.getByTestId("data-doctor")).toContainText("OK");
  await expect(page.getByTestId("data-doctor")).toContainText("246 ko");
  await expect(page.getByTestId("data-doctor")).toContainText("glm-pre-migration-v21-1.db");

  // Phrase secrète obligatoire pour le chiffrement age.
  await page.getByRole("button", { name: "Exporter le bundle" }).click();
  await expect(page.getByRole("alert")).toContainText("au moins 8 caractères");
  const passphrase = page.getByTestId("export-passphrase");
  const passphraseConfirm = page.getByTestId("export-passphrase-confirm");
  await passphrase.fill("phrase-e2e-solide");
  await passphraseConfirm.fill("autre-phrase-e2e");
  await page.getByRole("button", { name: "Exporter le bundle" }).click();
  await expect(page.getByRole("alert")).toContainText("ne correspondent pas");
  await passphraseConfirm.fill("phrase-e2e-solide");

  // Export par défaut : includeSecrets=false, aucune confirmation supplémentaire.
  await page.getByRole("button", { name: "Exporter le bundle" }).click();
  await expect(page.getByRole("status")).toContainText("Bundle chiffré exporté");
  let calls = await page.evaluate(
    () =>
      (window as unknown as { __glmE2E: { backup: { calls: string[] } } }).__glmE2E.backup.calls,
  );
  expect(calls).toContain("export:false");

  // Activation des secrets : avertissement + confirmation explicite.
  const secretSwitch = page.getByRole("switch").first();
  await expect(secretSwitch).toHaveAttribute("aria-checked", "false");
  await secretSwitch.click();
  await expect(secretSwitch).toHaveAttribute("aria-checked", "true");
  await expect(
    page.getByText(/restent lisibles par toute personne connaissant la phrase secrète/),
  ).toBeVisible();
  await passphrase.fill("phrase-e2e-solide");
  await passphraseConfirm.fill("phrase-e2e-solide");
  await page.getByRole("button", { name: "Exporter le bundle" }).click();
  const confirm = page.locator(".modal");
  await expect(confirm).toContainText("Inclure les secrets dans le bundle ?");
  // Annuler ne doit rien exporter.
  await confirm.getByRole("button", { name: "Annuler" }).click();
  calls = await page.evaluate(
    () =>
      (window as unknown as { __glmE2E: { backup: { calls: string[] } } }).__glmE2E.backup.calls,
  );
  expect(calls).not.toContain("export:true");
  await page.getByRole("button", { name: "Exporter le bundle" }).click();
  await page.locator(".modal").getByRole("button", { name: "Exporter avec secrets" }).click();
  await expect
    .poll(async () =>
      page.evaluate(
        () =>
          (window as unknown as { __glmE2E: { backup: { calls: string[] } } }).__glmE2E.backup
            .calls,
      ),
    )
    .toContain("export:true");
});

test("restaure après dry-run, conflits et confirmation", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 900 });
  await openDataSettings(page);

  await page.getByTestId("restore-passphrase").fill("phrase-e2e-solide");
  await page.getByRole("button", { name: "Choisir un bundle" }).click();
  const inspect = page.getByTestId("backup-inspect");
  await expect(inspect).toBeVisible();
  await expect(inspect).toContainText("Aperçu du bundle · 2.8.0");
  await expect(inspect).toContainText("Chiffré avec age (phrase secrète)");
  await expect(inspect).toContainText("Sessions : 3");
  await expect(inspect).toContainText("Prompts : 5");
  await expect(inspect).toContainText("3 conflit(s) d’identifiants");
  await expect(inspect).toContainText("secrets chiffrés avec age");
  const calls = await page.evaluate(
    () =>
      (window as unknown as { __glmE2E: { backup: { calls: string[] } } }).__glmE2E.backup.calls,
  );
  expect(calls).toContain("inspect:/tmp/e2e-restore.glmbackup");
  expect(calls.some((call) => call.startsWith("restore:"))).toBe(false);

  // Stratégie + option secrets désactivée par défaut.
  await inspect.locator("select").selectOption("merge");
  await expect(inspect).toContainText(/ajoute uniquement les éléments absents/);
  const restoreSecretSwitch = inspect.getByRole("switch");
  await expect(restoreSecretSwitch).toHaveAttribute("aria-checked", "false");

  await inspect.getByRole("button", { name: "Restaurer", exact: true }).click();
  const confirm = page.locator(".modal");
  await expect(confirm).toContainText("Confirmer la restauration");
  await expect(confirm).toContainText("sans écraser l’existant");
  await confirm.getByRole("button", { name: "Restaurer", exact: true }).click();

  await expect
    .poll(async () =>
      page.evaluate(
        () =>
          (window as unknown as { __glmE2E: { backup: { calls: string[] } } }).__glmE2E.backup
            .calls,
      ),
    )
    .toContain("restore:merge:false");
  await expect(page.locator(".data-restore-result")).toContainText("Restauré (Fusionner)");
  await expect(page.locator(".data-restore-result")).toContainText("3 session(s), 12 message(s)");
  await expect(page.locator(".data-restore-result")).toContainText("glm-pre-restore.db");
  await expect(page.locator(".data-restore-result")).toContainText("option décochée");
});

test("round-trip stateful : export, dry-run, restauration et compteurs vérifiés", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1024, height: 900 });
  await openDataSettings(page);
  await page.evaluate((counts) => {
    const mock = (
      window as unknown as {
        __glmE2E: {
          backup: {
            doctor: { counts: unknown };
            restoreResult: { mode: string; countsMatch: boolean; counts: unknown };
          };
        };
      }
    ).__glmE2E.backup;
    // État initial avant export/restauration : aucune donnée restaurée.
    mock.doctor.counts = {
      ...(counts as Record<string, number>),
      sessions: 0,
      messages: 0,
    };
    mock.restoreResult.mode = "overwrite";
    mock.restoreResult.countsMatch = true;
    mock.restoreResult.counts = counts;
  }, COUNTS);

  // Export : l'état du Doctor reflète immédiatement le bundle exporté.
  await page.getByTestId("export-passphrase").fill("phrase-e2e-solide");
  await page.getByTestId("export-passphrase-confirm").fill("phrase-e2e-solide");
  await page.getByRole("button", { name: "Exporter le bundle" }).click();
  await page
    .getByTestId("data-doctor")
    .getByRole("button", { name: /Actualiser/ })
    .click();
  await expect(page.getByTestId("doctor-sessions")).toHaveText("3");

  // Dry-run puis restauration en écrasement avec compteurs vérifiés.
  await page.getByTestId("restore-passphrase").fill("phrase-e2e-solide");
  await page.getByRole("button", { name: "Choisir un bundle" }).click();
  const inspect = page.getByTestId("backup-inspect");
  await expect(inspect).toBeVisible();
  await inspect.locator("select").selectOption("overwrite");
  await inspect.getByRole("button", { name: "Restaurer", exact: true }).click();
  await page.locator(".modal").getByRole("button", { name: "Restaurer", exact: true }).click();
  await expect(page.locator(".data-restore-result")).toContainText("Restauré (Écraser)");
  await expect(page.locator(".data-restore-result")).toContainText("compteurs vérifiés");
  await expect(page.getByTestId("doctor-sessions")).toHaveText("3");
});
