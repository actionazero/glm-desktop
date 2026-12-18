import { create } from "zustand";
import type { ImageJobPayload } from "@glm/shared";

export const ACTIVE_JOB_STATUSES = new Set(["queued", "running", "interrupted"]);

export function isActiveJob(payload: ImageJobPayload): boolean {
  return ACTIVE_JOB_STATUSES.has(payload.job.status);
}

function sortJobs(jobs: ImageJobPayload[]): ImageJobPayload[] {
  return [...jobs].sort(
    (left, right) =>
      right.job.createdAt - left.job.createdAt || right.job.id.localeCompare(left.job.id),
  );
}

function updateJobItems(
  payload: ImageJobPayload,
  shouldMark: (status: string) => boolean,
  nextStatus: ImageJobPayload["job"]["status"],
  clearError: boolean,
): ImageJobPayload {
  const markJob = shouldMark(payload.job.status) && nextStatus === "canceled";
  const job = markJob
    ? { ...payload.job, status: nextStatus, error: clearError ? null : payload.job.error }
    : payload.job;
  return {
    job,
    items: payload.items.map((item) =>
      shouldMark(item.status)
        ? { ...item, status: nextStatus, error: clearError ? null : item.error }
        : item,
    ),
  };
}

export interface ImageJobStore {
  jobs: ImageJobPayload[];
  setJobs: (jobs: ImageJobPayload[]) => void;
  upsertJob: (payload: ImageJobPayload) => void;
  cancelJob: (jobId: string) => void;
  markInterrupted: (jobId: string) => void;
  clearFinished: () => void;
}

export const useImageJobStore = create<ImageJobStore>()((set) => ({
  jobs: [],

  setJobs: (jobs) => set({ jobs: sortJobs(jobs) }),

  upsertJob: (payload) =>
    set((state) => ({
      jobs: sortJobs([payload, ...state.jobs.filter((entry) => entry.job.id !== payload.job.id)]),
    })),

  cancelJob: (jobId) =>
    set((state) => ({
      jobs: state.jobs.map((payload) =>
        payload.job.id !== jobId
          ? payload
          : updateJobItems(
              payload,
              (status) => status !== "done" && status !== "failed",
              "canceled",
              true,
            ),
      ),
    })),

  markInterrupted: (jobId) =>
    set((state) => ({
      jobs: state.jobs.map((payload) => {
        if (payload.job.id !== jobId) return payload;
        const activeStatus = (status: string) => status === "queued" || status === "running";
        return {
          job: activeStatus(payload.job.status)
            ? { ...payload.job, status: "interrupted" as const }
            : payload.job,
          items: payload.items.map((item) =>
            activeStatus(item.status) ? { ...item, status: "interrupted" as const } : item,
          ),
        };
      }),
    })),

  clearFinished: () =>
    set((state) => ({
      jobs: state.jobs.filter((payload) => ACTIVE_JOB_STATUSES.has(payload.job.status)),
    })),
}));
