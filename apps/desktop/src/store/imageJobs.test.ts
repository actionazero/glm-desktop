import { beforeEach, describe, expect, it } from "vitest";
import type { ImageJobItem, ImageJobPayload } from "@glm/shared";
import { isActiveJob, useImageJobStore } from "../../../../plugins-ui/gallery/src/store/imageJobs";

function jobPayload(
  id: string,
  createdAt: number,
  overrides: Partial<ImageJobPayload["job"]> = {},
  itemOverrides: Partial<ImageJobItem>[] = [],
): ImageJobPayload {
  const items: ImageJobItem[] = [0, 1].map((position) => ({
    id: `${id}-item-${position}`,
    jobId: id,
    presetId: position === 0 ? "instagram-post" : "youtube-banner",
    platform: position === 0 ? "instagram" : "youtube",
    strategy: position === 0 ? "derive" : "regenerate",
    width: position === 0 ? 1080 : 2560,
    height: position === 0 ? 1080 : 1440,
    anchor: "center",
    promptUsed: null,
    status: "queued",
    imageId: null,
    error: null,
    position,
    createdAt,
    updatedAt: createdAt,
    finishedAt: null,
    ...itemOverrides[position],
  }));
  return {
    job: {
      id,
      kind: "derivation",
      status: "queued",
      sourceImageId: "source",
      prompt: "un renard",
      groupId: id,
      total: 2,
      completed: 0,
      error: null,
      chatProviderId: null,
      chatModel: null,
      createdAt,
      updatedAt: createdAt,
      finishedAt: null,
      ...overrides,
    },
    items,
  };
}

beforeEach(() => {
  useImageJobStore.setState({ jobs: [] });
});

describe("useImageJobStore", () => {
  it("trie les jobs du plus récent au plus ancien et conserve l'ordre des éléments", () => {
    const store = useImageJobStore.getState();
    store.setJobs([jobPayload("ancien", 100), jobPayload("recent", 300), jobPayload("moyen", 200)]);
    expect(useImageJobStore.getState().jobs.map((entry) => entry.job.id)).toEqual([
      "recent",
      "moyen",
      "ancien",
    ]);
    expect(useImageJobStore.getState().jobs[0].items.map((item) => item.presetId)).toEqual([
      "instagram-post",
      "youtube-banner",
    ]);
    store.upsertJob(jobPayload("recent", 300, { status: "running", completed: 1 }));
    expect(useImageJobStore.getState().jobs).toHaveLength(3);
    expect(useImageJobStore.getState().jobs[0].job.status).toBe("running");
    expect(isActiveJob(useImageJobStore.getState().jobs[0])).toBe(true);
  });

  it("annule globalement un job sans toucher aux éléments déjà terminés", () => {
    const store = useImageJobStore.getState();
    store.setJobs([
      jobPayload("job", 100, { status: "running", completed: 1 }, [
        { status: "done", imageId: "img-1" },
        { status: "running" },
      ]),
    ]);
    store.cancelJob("job");
    const [payload] = useImageJobStore.getState().jobs;
    expect(payload.job.status).toBe("canceled");
    expect(payload.items[0].status).toBe("done");
    expect(payload.items[0].imageId).toBe("img-1");
    expect(payload.items[1].status).toBe("canceled");
    expect(isActiveJob(payload)).toBe(false);
  });

  it("marque les éléments actifs comme interrompus et ne garde que les jobs actifs", () => {
    const store = useImageJobStore.getState();
    store.setJobs([
      jobPayload("actif", 200, { status: "running" }, [
        { status: "done", imageId: "img-1" },
        { status: "running" },
      ]),
      jobPayload("termine", 100, { status: "done", completed: 2 }, [
        { status: "done", imageId: "img-2" },
        { status: "done", imageId: "img-3" },
      ]),
    ]);
    store.markInterrupted("actif");
    const active = useImageJobStore.getState().jobs.find((entry) => entry.job.id === "actif");
    expect(active?.job.status).toBe("interrupted");
    expect(active?.items[0].status).toBe("done");
    expect(active?.items[1].status).toBe("interrupted");
    expect(isActiveJob(active!)).toBe(true);
    store.clearFinished();
    expect(useImageJobStore.getState().jobs.map((entry) => entry.job.id)).toEqual(["actif"]);
  });
});
