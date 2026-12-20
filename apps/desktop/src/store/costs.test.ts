import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { CostReport, ProviderBudgetStatus } from "@glm/shared";
import { useCostStore } from "./costs";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

function budget(overrides: Partial<ProviderBudgetStatus> = {}): ProviderBudgetStatus {
  return {
    providerId: "prov-a",
    providerName: "Provider A",
    spentUsd: 8.5,
    budgetUsd: 10,
    ratio: 0.85,
    level: "warning",
    ...overrides,
  };
}

function report(
  monthByProvider: ProviderBudgetStatus[],
  generatedAt = 1_700_000_000_000,
): CostReport {
  return {
    generatedAt,
    windowDays: 30,
    windowStartMs: generatedAt - 30 * 86_400_000,
    total30dUsd: 8.5,
    totals: {
      chatUsd: 5,
      fleetUsd: 2.5,
      subagentsUsd: 1,
      orchestrationUsd: 0,
      totalUsd: 8.5,
    },
    byDay: [
      {
        date: "2026-06-15",
        chatUsd: 5,
        fleetUsd: 2.5,
        subagentsUsd: 1,
        orchestrationUsd: 0,
        totalUsd: 8.5,
      },
    ],
    byProvider: [
      {
        providerId: "prov-a",
        providerName: "Provider A",
        model: "glm-4.6",
        chatUsd: 5,
        fleetUsd: 2.5,
        subagentsUsd: 1,
        orchestrationUsd: 0,
        totalUsd: 8.5,
        tokensIn: 1000,
        tokensOut: 200,
      },
    ],
    monthTotalUsd: 8.5,
    monthByProvider,
  };
}

beforeEach(() => {
  useCostStore.setState({
    report: null,
    loading: false,
    error: null,
    toasts: [],
    notified: {},
  });
  vi.mocked(invoke).mockReset();
});

afterEach(() => {
  vi.clearAllMocks();
});

describe("useCostStore", () => {
  it("charge le rapport via la commande cost_report", async () => {
    const payload = report([budget()]);
    vi.mocked(invoke).mockResolvedValue(payload);
    await useCostStore.getState().refresh();
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("cost_report");
    expect(useCostStore.getState().report?.total30dUsd).toBe(8.5);
    expect(useCostStore.getState().loading).toBe(false);
  });

  it("charge aussi l'état du plafond quotidien", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "cost_report") return report([]);
      if (command === "daily_budget_status") {
        return {
          enabled: true,
          budgetUsd: 0,
          spentTodayUsd: 0,
          ratio: 1,
          level: "exceeded",
        };
      }
      return null;
    });
    await useCostStore.getState().refresh();
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("daily_budget_status");
    const daily = useCostStore.getState().dailyBudget;
    expect(daily?.level).toBe("exceeded");
    expect(daily?.budgetUsd).toBe(0);
  });

  it("émet un toast unique à >80 % puis le réinitialise sous le seuil", () => {
    const store = useCostStore.getState();
    store.applyReport(report([budget()], 100));
    expect(useCostStore.getState().toasts).toHaveLength(1);
    expect(useCostStore.getState().toasts[0].level).toBe("warning");
    expect(useCostStore.getState().toasts[0].percent).toBe(85);

    // Même rapport / même niveau : pas de nouveau toast.
    useCostStore.getState().applyReport(report([budget()], 200));
    expect(useCostStore.getState().toasts).toHaveLength(1);

    // Retour sous le seuil : notification réarmée.
    useCostStore
      .getState()
      .applyReport(report([budget({ spentUsd: 3, ratio: 0.3, level: "ok" })], 300));
    useCostStore.getState().dismissToast(useCostStore.getState().toasts[0].id);
    expect(useCostStore.getState().toasts).toHaveLength(0);
    useCostStore.getState().applyReport(report([budget()], 400));
    expect(useCostStore.getState().toasts).toHaveLength(1);
  });

  it("émet un toast au dépassement et ignore les providers sans budget", () => {
    useCostStore.getState().applyReport(
      report(
        [
          budget({
            providerId: "prov-b",
            providerName: "Provider B",
            spentUsd: 12,
            budgetUsd: 10,
            ratio: 1.2,
            level: "exceeded",
          }),
          budget({
            providerId: "prov-c",
            providerName: "Provider C",
            spentUsd: 4,
            budgetUsd: null,
            ratio: 0,
            level: "ok",
          }),
        ],
        500,
      ),
    );
    const state = useCostStore.getState();
    expect(state.toasts).toHaveLength(1);
    expect(state.toasts[0]).toMatchObject({
      providerId: "prov-b",
      level: "exceeded",
      percent: 120,
    });
    expect(state.notified["prov-c"]).toBeUndefined();
  });

  it("remonte l'erreur de la commande", async () => {
    vi.mocked(invoke).mockRejectedValue(new Error("db indisponible"));
    await useCostStore.getState().refresh();
    expect(useCostStore.getState().error).toContain("db indisponible");
    expect(useCostStore.getState().loading).toBe(false);
  });
});
