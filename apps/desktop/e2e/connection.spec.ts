//! Suite E2E des connexions : cartes, états, filtres et validation OAuth avec
//! un jeu de données local (aucun service externe).

import { expect, test, type Page } from "@playwright/test";

function connection(overrides: Record<string, unknown>) {
  return {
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
    lastSync: Date.now() - 5000,
    lastSyncItems: 3,
    lastTest: Date.now() - 4000,
    logs: [],
    syncLogs: [],
    conversations: [],
    ...overrides,
  };
}

const CONNECTIONS = [
  connection({}),
  connection({
    id: "gmail",
    label: "Gmail",
    icon: "mail",
    category: "email-calendar",
    auth: "oauth2",
    oauthSupported: true,
    status: "error",
    errorCode: "network",
    message: "délai dépassé",
    identity: null,
    capabilities: ["read_messages", "send_message"],
    hasSecret: true,
  }),
  connection({
    id: "github",
    label: "GitHub",
    icon: "github",
    category: "productivity",
    status: "needs-auth",
    identity: null,
    hasSecret: false,
    capabilities: ["list_repos", "read_issues", "create_issue"],
  }),
];

async function openWithConnections(page: Page) {
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate((list) => {
    const e2e = (
      window as unknown as {
        __glmE2E?: { seed: () => void; connections?: unknown; connectionEvents?: unknown[] };
      }
    ).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.seed();
    e2e.connections = list;
    e2e.connectionEvents = [];
  }, CONNECTIONS);
  await page.locator(".sidebar-nav").getByRole("button", { name: "Connexions" }).click();
  await expect(page.locator(".connections-view")).toBeVisible();
  await expect(page.locator(".connection-card")).toHaveCount(3);
}

test("les cartes de connexion affichent états, filtres et erreurs guidées", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openWithConnections(page);

  await expect(page.locator(".connections-count")).toHaveText("1 / 3");
  await expect(page.locator(".connection-card").nth(1)).toContainText(
    "Service injoignable (réseau)",
  );
  await expect(page.locator(".connection-card").nth(2)).toContainText("Connexion requise");

  await page.getByRole("tab", { name: /Productivité/ }).click();
  await expect(page.locator(".connection-card")).toHaveCount(1);
  await expect(page.locator(".connection-card")).toContainText("GitHub");

  await page.getByRole("tab", { name: /Tout/ }).click();
  await page.getByPlaceholder("Rechercher une connexion…").fill("gmail");
  await expect(page.locator(".connection-card")).toHaveCount(1);
  await expect(page.locator(".connection-card")).toContainText("Gmail");

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);
});

test("OAuth affiche un message explicite si Client ID et secret manquent", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openWithConnections(page);
  await page.getByPlaceholder("Rechercher une connexion…").fill("gmail");
  await page.locator(".connection-card").getByRole("button").first().click();
  const dialog = page.locator('[role="dialog"]');
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: /Connecter avec OAuth/ }).click();
  await expect(dialog.locator(".connection-oauth-error")).toContainText(
    "Client ID et Client secret OAuth requis",
  );
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
});


test("cycle de vie connecté → 401 → réessayer → déconnecté avec journal visible", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openWithConnections(page);
  await page.evaluate(() => {
    const e2e = (
      window as unknown as {
        __glmE2E?: {
          connectionTestSequence?: Array<"401" | "connected">;
          connectionCalls?: string[];
        };
      }
    ).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.connectionTestSequence = ["401", "connected"];
    e2e.connectionCalls = [];
  });
  const telegram = page.locator(".connection-card").nth(0);
  await expect(telegram).toContainText("Connecté");

  // 401 sur le test de connexion : la carte passe en erreur guidée.
  await telegram.getByRole("button", { name: "Tester" }).click();
  await expect(telegram).toContainText("Erreur");
  await expect(telegram).toContainText("Jeton expiré ou révoqué");

  // Réessayer : retour à l'état connecté.
  await telegram.getByRole("button", { name: "Réessayer" }).click();
  await expect(telegram).toContainText("Connecté");
  await expect(telegram).not.toContainText("Jeton expiré ou révoqué");

  // Journal visible dans la configuration du connecteur.
  await telegram.getByRole("button", { name: "Configurer" }).click();
  const dialog = page.locator('[role="dialog"]');
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".connection-logs")).toContainText(
    "HTTP 401 Unauthorized (mock)",
  );
  await expect(dialog.locator(".connection-logs")).toContainText(
    "Connexion rétablie (mock)",
  );

  // Déconnexion avec confirmation, secret supprimé et événement dans le flux.
  await dialog.getByRole("button", { name: "Déconnecter" }).click();
  const confirm = page.locator('[role="alertdialog"]');
  await expect(confirm).toContainText("Déconnecter ce service ?");
  await confirm.getByRole("button", { name: "Déconnecter" }).click();
  await expect(confirm).toHaveCount(0);
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(telegram).toContainText("Connexion requise");
  await page.getByRole("tab", { name: "Flux" }).click();
  await expect(page.locator(".connection-feed")).toContainText("Déconnexion");
  await expect(page.locator(".connection-feed")).toContainText(
    "Secret supprimé du trousseau (mock)",
  );
  const calls = await page.evaluate(
    () =>
      (
        window as unknown as {
          __glmE2E?: { connectionCalls?: string[] };
        }
      ).__glmE2E?.connectionCalls ?? [],
  );
  expect(calls).toContain("test:telegram:401");
  expect(calls).toContain("test:telegram:connected");
  expect(calls).toContain("disconnect:telegram");
});
