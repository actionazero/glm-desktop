//! Audit d'accessibilité axe-core sur les vues réelles (accueil, chat,
//! connexions, réglages et les 9 vues secondaires) : aucune violation
//! critique ou bloquante.

import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const CONNECTIONS = [
  {
    id: "telegram",
    label: "Telegram",
    icon: "send",
    category: "messaging",
    auth: "token",
    capabilities: ["read_messages", "send_message", "list_channels"],
    defaultBaseUrl: "https://api.telegram.org",
    oauthSupported: false,
    enabled: true,
    sendAllowed: false,
    status: "connected",
    message: null,
    errorCode: null,
    retryCount: 0,
    nextRetryAt: null,
    identity: "@GLMDeskBot",
    config: { baseUrl: "", clientId: "", username: "", extra: {} },
    hasSecret: true,
    lastSync: null,
    lastSyncItems: 0,
    lastTest: null,
    logs: [],
    syncLogs: [],
    conversations: [],
  },
];

async function openSeeded(page: Page) {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate((connections) => {
    const e2e = (window as unknown as { __glmE2E?: { seed: () => void; connections?: unknown } })
      .__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.seed();
    e2e.connections = connections;
  }, CONNECTIONS);
}

function violationsSummary(counts: Record<string, number>): string {
  const keys = Object.keys(counts).sort();
  return keys.length === 0 ? "0 violation" : keys.map((key) => `${key}=${counts[key]}`).join(", ");
}

async function audit(page: Page, label: string) {
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
    .analyze();
  const blocking = results.violations.filter(
    (violation) => violation.impact === "critical" || violation.impact === "serious",
  );
  const counts = results.violations.reduce<Record<string, number>>((summary, violation) => {
    const impact = violation.impact ?? "unknown";
    summary[impact] = (summary[impact] ?? 0) + violation.nodes.length;
    return summary;
  }, {});
  console.log(`[axe] ${label}: ${violationsSummary(counts)}`);
  expect(
    blocking.map((violation) => ({
      id: violation.id,
      impact: violation.impact,
      nodes: violation.nodes.map((node) => node.target.join(" ")),
    })),
    `violations axe sur ${label}`,
  ).toEqual([]);
}

test("axe — accueil (chat vide)", async ({ page }) => {
  await openSeeded(page);
  await audit(page, "accueil");
});

test("axe — chat avec messages", async ({ page }) => {
  await openSeeded(page);
  await page.evaluate(() => {
    const e2e = (
      window as unknown as { __glmE2E?: { chat: { setState: (state: unknown) => void } } }
    ).__glmE2E;
    e2e!.chat.setState({
      status: "idle",
      stream: null,
      messages: [
        {
          id: "axe-1",
          sessionId: "e2e-session-0",
          role: "user",
          content: "Bonjour",
          reasoning: null,
          model: null,
          tokensIn: null,
          tokensOut: null,
          createdAt: Date.now() - 1000,
          seq: 1,
        },
        {
          id: "axe-2",
          sessionId: "e2e-session-0",
          role: "assistant",
          content: "Bonjour, comment puis-je aider ?",
          reasoning: null,
          model: "deepseek-ai/deepseek-v4.1-flash-1017",
          tokensIn: 4,
          tokensOut: 8,
          createdAt: Date.now(),
          seq: 2,
        },
      ],
    });
  });
  await expect(page.locator(".message--assistant")).toContainText("comment puis-je aider");
  await audit(page, "chat");
});

test("axe — connexions", async ({ page }) => {
  await openSeeded(page);
  await page.locator(".sidebar-nav").getByRole("button", { name: "Connexions" }).click();
  await expect(page.locator(".connection-card")).toHaveCount(1);
  await audit(page, "connexions");
});

test("axe — réglages", async ({ page }) => {
  await openSeeded(page);
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await expect(page.locator(".settings-view")).toBeVisible();
  await expect(page.locator(".settings-content h3")).toBeVisible();
  await audit(page, "réglages");
});

const SECONDARY_VIEWS = [
  { label: "Botothèque", selector: ".bots-view" },
  { label: "MCP", selector: ".mcp-view" },
  { label: "Compétences", selector: ".skills-view" },
  { label: "Missions", selector: ".missions-view" },
  { label: "Flotte", selector: ".fleet-view" },
  { label: "Documents", selector: ".documents-view" },
  { label: "Galerie", selector: "iframe.plugin-sandbox-view" },
  { label: "Coûts", selector: ".costs-view" },
  { label: "Studio", selector: ".studio-view" },
  { label: "Automatisations", selector: ".automations-view" },
  { label: "Conversation", selector: ".conversation-view" },
] as const;

for (const view of SECONDARY_VIEWS) {
  test(`axe — ${view.label}`, async ({ page }) => {
    await openSeeded(page);
    const item = page.locator(".sidebar-nav").getByRole("button", { name: view.label });
    await item.scrollIntoViewIfNeeded();
    await item.click();
    await expect(page.locator(view.selector)).toBeVisible();
    await audit(page, view.label);
  });
}

test("clavier — les modales se ferment avec Échap et gardent un focus utile", async ({ page }) => {
  await openSeeded(page);
  const doctor = page.locator(".sidebar-nav").getByRole("button", { name: "Doctor" });
  await doctor.focus();
  await page.keyboard.press("Enter");
  const dialog = page.locator('[role="dialog"]');
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Fermer" })).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  expect(
    await page.evaluate(() => Boolean(document.activeElement?.closest('[role="dialog"]'))),
  ).toBe(true);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(doctor).toBeVisible();
  await expect(doctor).toBeFocused();

  // Confirmation d'export avec secrets : Échap annule sans écrire.
  await page.evaluate(() => {
    const e2e = (
      window as unknown as {
        __glmE2E?: { backup?: { calls?: string[]; exportPath?: string } };
      }
    ).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.backup = { calls: [], exportPath: "/tmp/axe-export.glmbackup" };
  });
  await page.locator(".sidebar-nav").getByRole("button", { name: "Réglages" }).click();
  await page.locator(".settings-nav").getByRole("button", { name: "Données", exact: true }).click();
  await page.getByRole("switch").first().click();
  await page.getByTestId("export-passphrase").fill("phrase-e2e-solide");
  await page.getByTestId("export-passphrase-confirm").fill("phrase-e2e-solide");
  await page.getByRole("button", { name: "Exporter le bundle" }).click();
  const confirm = page.locator('[role="alertdialog"]');
  await expect(confirm).toBeVisible();
  await expect(confirm.getByRole("button", { name: "Annuler" })).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  expect(
    await page.evaluate(() => Boolean(document.activeElement?.closest('[role="alertdialog"]'))),
  ).toBe(true);
  await page.keyboard.press("Escape");
  await expect(confirm).toHaveCount(0);
  const calls = await page.evaluate(
    () =>
      (window as unknown as { __glmE2E: { backup: { calls: string[] } } }).__glmE2E.backup.calls,
  );
  expect(calls.filter((call) => call.startsWith("export:"))).toEqual([]);
});

test("clavier — la palette garde le focus et le rend à la fermeture", async ({ page }) => {
  await openSeeded(page);
  const trigger = page.locator(".sidebar-actions").getByRole("button").first();
  await trigger.focus();
  await page.keyboard.press("Control+k");
  const palette = page.locator(".palette");
  await expect(palette).toBeVisible();
  await expect(page.locator("#palette-input")).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  expect(await page.evaluate(() => Boolean(document.activeElement?.closest(".palette")))).toBe(
    true,
  );
  await page.keyboard.press("Escape");
  await expect(palette).toHaveCount(0);
  await expect(trigger).toBeFocused();
});
