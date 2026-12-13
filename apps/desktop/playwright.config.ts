import { defineConfig } from "@playwright/test";
import { existsSync } from "node:fs";

const systemChrome =
  process.env.PLAYWRIGHT_CHROME ??
  ["/usr/bin/google-chrome-stable", "/usr/bin/chromium", "/usr/bin/chromium-browser"].find(
    (path) => existsSync(path),
  );

export default defineConfig({
  testDir: "./e2e",
  timeout: 90_000,
  expect: { timeout: 10_000 },
  fullyParallel: false,
  workers: 1,
  reporter: [["list"]],
  outputDir: "e2e-artifacts",
  use: {
    baseURL: "http://127.0.0.1:4173",
    headless: true,
    viewport: { width: 1024, height: 680 },
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
    launchOptions: systemChrome ? { executablePath: systemChrome } : {},
  },
  webServer: {
    command:
      "pnpm exec vite --host 127.0.0.1 --port 4173 --strictPort",
    url: "http://127.0.0.1:4173",
    reuseExistingServer: false,
    timeout: 120_000,
  },
});
