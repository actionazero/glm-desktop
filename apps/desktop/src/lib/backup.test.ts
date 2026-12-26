import { beforeEach, describe, expect, it } from "vitest";
import type { SyncStatus } from "@glm/shared";
import { emptyCounts, syncApply, syncPublish, syncStatus } from "./backup";

function syncFixture(): SyncStatus {
  return {
    configured: true,
    directory: "/tmp/glm-sync",
    machineId: "machine-a",
    machineName: "Portable A",
    state: "remote_ahead",
    localFingerprint: "fp-a",
    lastPublishedAt: 10,
    lastAppliedAt: null,
    lastAppliedMachine: null,
    machines: [
      {
        machineId: "machine-b",
        machineName: "Fixe B",
        file: "glm-sync-machine-b.glmbackup",
        path: "/tmp/glm-sync/glm-sync-machine-b.glmbackup",
        sha256: "abc",
        bytes: 128,
        createdAt: 20,
        appVersion: "2.29.0",
        schemaVersion: 38,
        fingerprint: "fp-b",
        counts: emptyCounts(),
        isSelf: false,
        available: true,
        applied: false,
      },
    ],
  };
}

describe("backup sync API", () => {
  beforeEach(() => {
    delete (window as unknown as { __glmE2E?: unknown }).__glmE2E;
  });

  it("retourne le statut de démonstration sans Tauri", async () => {
    const status = await syncStatus();
    expect(status.configured).toBe(false);
    expect(status.state).toBe("disabled");
    expect(status.machines).toEqual([]);
  });

  it("utilise les mocks E2E pour statut, publication et application", async () => {
    const mock = { calls: [] as string[], syncStatus: syncFixture() };
    (window as unknown as { __glmE2E?: unknown }).__glmE2E = { backup: mock };
    expect((await syncStatus()).state).toBe("remote_ahead");
    const published = await syncPublish();
    expect(published.encrypted).toBe(true);
    expect(mock.syncStatus.state).toBe("up_to_date");
    expect(mock.syncStatus.lastPublishedAt).toBeTypeOf("number");
    const applied = await syncApply("machine-b", "merge", "phrase-test");
    expect(applied.mode).toBe("merge");
    expect(mock.calls).toEqual(["sync:status", "sync:publish", "sync:apply:machine-b:merge"]);
  });
});
