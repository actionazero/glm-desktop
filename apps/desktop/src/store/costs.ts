import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type { CostReport, ProviderBudgetStatus } from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";

export interface CostToast {
  id: string;
  providerId: string;
  providerName: string;
  spentUsd: number;
  budgetUsd: number;
  level: "warning" | "exceeded";
  percent: number;
}

interface CostsState {
  report: CostReport | null;
  loading: boolean;
  error: string | null;
  toasts: CostToast[];
  /** Dernier niveau notifié par provider (évite les toasts répétés). */
  notified: Record<string, string>;
  refresh: () => Promise<void>;
  applyReport: (report: CostReport) => void;
  dismissToast: (id: string) => void;
}

function isAlert(entry: ProviderBudgetStatus): entry is ProviderBudgetStatus & {
  level: "warning" | "exceeded";
  budgetUsd: number;
} {
  return (entry.level === "warning" || entry.level === "exceeded") && entry.budgetUsd != null;
}

export const useCostStore = create<CostsState>()((set, get) => ({
  report: null,
  loading: false,
  error: null,
  toasts: [],
  notified: {},

  refresh: async () => {
    if (!inTauri()) return;
    set({ loading: true });
    try {
      const report = await invoke<CostReport>("cost_report");
      if (!report) {
        set({ loading: false });
        return;
      }
      get().applyReport(report);
    } catch (error) {
      set({ loading: false, error: errorMessage(error) });
    }
  },

  applyReport: (report) =>
    set((state) => {
      const okProviders = new Set(
        report.monthByProvider
          .filter((entry) => entry.level === "ok")
          .map((entry) => entry.providerId),
      );
      const notified = Object.fromEntries(
        Object.entries(state.notified).filter(([providerId]) => !okProviders.has(providerId)),
      );
      const toasts = [...state.toasts];
      const alerts = report.monthByProvider.filter(isAlert);
      for (const alert of alerts) {
        if (notified[alert.providerId] === alert.level) continue;
        notified[alert.providerId] = alert.level;
        const toast: CostToast = {
          id: `${alert.providerId}-${alert.level}-${report.generatedAt}`,
          providerId: alert.providerId,
          providerName: alert.providerName,
          spentUsd: alert.spentUsd,
          budgetUsd: alert.budgetUsd,
          level: alert.level,
          percent: Math.round(alert.ratio * 100),
        };
        if (!toasts.some((item) => item.id === toast.id)) toasts.push(toast);
      }
      return { report, loading: false, error: null, notified, toasts };
    }),

  dismissToast: (id) =>
    set((state) => ({ toasts: state.toasts.filter((toast) => toast.id !== id) })),
}));
