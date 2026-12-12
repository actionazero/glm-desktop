import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { TerminalPanel } from "./TerminalPanel";
import { useAppStore } from "../store/app";
import { useTerminalStore } from "../store/terminal";
import { useWorkspaceStore } from "../store/workspace";

if (!("ResizeObserver" in globalThis)) {
  class ResizeObserverStub {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  Object.defineProperty(globalThis, "ResizeObserver", {
    value: ResizeObserverStub,
  });
}


const terminals: Array<{
  write: ReturnType<typeof vi.fn>;
  clear: ReturnType<typeof vi.fn>;
  focus: ReturnType<typeof vi.fn>;
  dispose: ReturnType<typeof vi.fn>;
  data?: (value: string) => void;
  cols: number;
  rows: number;
}> = [];

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@xterm/xterm", () => ({
  Terminal: class {
    cols = 100;
    rows = 30;
    write = vi.fn();
    clear = vi.fn();
    focus = vi.fn();
    dispose = vi.fn();
    open = vi.fn();
    loadAddon = vi.fn();
    data?: (value: string) => void;
    constructor() {
      terminals.push(this);
    }
    onData(callback: (value: string) => void) {
      this.data = callback;
      return { dispose: vi.fn() };
    }
  },
}));

vi.mock("@xterm/addon-fit", () => ({
  FitAddon: class {
    fit = vi.fn();
  },
}));

type Handler = (event: { payload: unknown }) => void;
const listeners = new Map<string, Handler[]>();

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (event: string, handler: Handler) => {
    listeners.set(event, [...(listeners.get(event) ?? []), handler]);
    return () => undefined;
  }),
}));

function emit(event: string, payload: unknown) {
  for (const handler of listeners.get(event) ?? []) handler({ payload });
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useWorkspaceStore.setState({ workingDir: "/home/me/projet" });
  useTerminalStore.setState({
    open: false,
    collapsed: false,
    height: 260,
    tabs: [],
    activeId: null,
  });
  terminals.length = 0;
  listeners.clear();
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    if (command === "terminal_create") {
      return { id: "t1", shell: "zsh", cwd: "/home/me/projet" };
    }
    if (command === "terminal_write") return undefined;
    if (command === "terminal_resize") return undefined;
    if (command === "terminal_close") return undefined;
    return args;
  });
});

afterEach(() => {
  cleanup();
});

describe("TerminalPanel", () => {
  it("crée un onglet, envoie une commande et reçoit la sortie", async () => {
    useTerminalStore.getState().setOpen(true);
    render(<TerminalPanel />);

    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith(
        "terminal_create",
        expect.objectContaining({ cwd: "/home/me/projet" }),
      ),
    );
    expect(await screen.findByText(/zsh — ~\/projet/)).toBeTruthy();
    expect(screen.getByText("en cours")).toBeTruthy();

    await waitFor(() => expect(terminals.length).toBe(1));
    terminals[0].data?.("ls\r");
    expect(invoke).toHaveBeenCalledWith("terminal_write", {
      id: "t1",
      data: "ls\r",
    });

    const output = btoa("README.md\r\n");
    emit("terminal://output", { id: "t1", data: output });
    expect(terminals[0].write).toHaveBeenCalled();
  });

  it("affiche le code de sortie et ferme l'onglet", async () => {
    useTerminalStore.getState().setOpen(true);
    render(<TerminalPanel />);
    await waitFor(() => expect(terminals.length).toBe(1));

    emit("terminal://exit", { id: "t1", exitCode: 2 });
    await waitFor(() => expect(screen.getByText(/terminé · code 2/)).toBeTruthy());

    fireEvent.click(screen.getByLabelText("Fermer l'onglet"));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("terminal_close", {
        id: "t1",
      }),
    );
    await waitFor(() => expect(useTerminalStore.getState().tabs).toHaveLength(0));
  });

  it("crée plusieurs onglets et garde l'onglet actif", async () => {
    useTerminalStore.getState().setOpen(true);
    render(<TerminalPanel />);
    await waitFor(() => expect(useTerminalStore.getState().tabs).toHaveLength(1));

    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "terminal_create") {
        return { id: "t2", shell: "bash", cwd: "/tmp" };
      }
      return undefined;
    });
    fireEvent.click(screen.getByLabelText("Nouvel onglet"));
    await waitFor(() => expect(useTerminalStore.getState().tabs).toHaveLength(2));
    expect(useTerminalStore.getState().activeId).toBe("t2");
  });
});
