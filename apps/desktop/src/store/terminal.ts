import { create } from "zustand";

export interface TerminalTab {
  id: string;
  title: string;
  cwd: string;
  status: "running" | "exited";
  exitCode: number | null;
}

interface TerminalState {
  open: boolean;
  collapsed: boolean;
  height: number;
  tabs: TerminalTab[];
  activeId: string | null;
  setOpen: (open: boolean) => void;
  toggle: () => void;
  setCollapsed: (collapsed: boolean) => void;
  setHeight: (height: number) => void;
  addTab: (tab: TerminalTab) => void;
  removeTab: (id: string) => void;
  setActive: (id: string) => void;
  setStatus: (id: string, status: "running" | "exited", exitCode: number | null) => void;
  setTitle: (id: string, title: string) => void;
}

export const TERMINAL_MIN_HEIGHT = 160;
export const TERMINAL_MAX_HEIGHT = 620;
export const TERMINAL_DEFAULT_HEIGHT = 260;

export const useTerminalStore = create<TerminalState>()((set) => ({
  open: false,
  collapsed: false,
  height: TERMINAL_DEFAULT_HEIGHT,
  tabs: [],
  activeId: null,

  setOpen: (open) => set({ open }),
  toggle: () => set((state) => ({ open: !state.open })),
  setCollapsed: (collapsed) => set({ collapsed }),
  setHeight: (height) =>
    set({
      height: Math.min(
        TERMINAL_MAX_HEIGHT,
        Math.max(TERMINAL_MIN_HEIGHT, Math.round(height)),
      ),
    }),
  addTab: (tab) =>
    set((state) => ({
      tabs: [...state.tabs, tab],
      activeId: tab.id,
      open: true,
      collapsed: false,
    })),
  removeTab: (id) =>
    set((state) => {
      const tabs = state.tabs.filter((tab) => tab.id !== id);
      const activeId =
        state.activeId === id
          ? (tabs[tabs.length - 1]?.id ?? null)
          : state.activeId;
      return { tabs, activeId };
    }),
  setActive: (id) => set({ activeId: id }),
  setStatus: (id, status, exitCode) =>
    set((state) => ({
      tabs: state.tabs.map((tab) =>
        tab.id === id ? { ...tab, status, exitCode } : tab,
      ),
    })),
  setTitle: (id, title) =>
    set((state) => ({
      tabs: state.tabs.map((tab) => (tab.id === id ? { ...tab, title } : tab)),
    })),
}));
