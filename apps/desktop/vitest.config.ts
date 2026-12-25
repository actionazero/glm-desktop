import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}"],
    reporters: ["default"],
    // Les composants React/jsdom sont coûteux à instancier : un pool dédié
    // réduit la pression mémoire et les dépassements de délai sous charge.
    pool: "vmThreads",
    testTimeout: 30_000,
    hookTimeout: 30_000,
  },
});
