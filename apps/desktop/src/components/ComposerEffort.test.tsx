import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { Composer } from "./Composer";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useWorkspaceStore } from "../store/workspace";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

const mockedInvoke = vi.mocked(invoke);

beforeEach(() => {
  useAppStore.setState({ locale: "fr", runtime: "tauri", enterToSend: true });
  useChatStore.setState({
    status: "idle",
    selectedModel: "modele-test",
    models: [],
    modelsError: null,
    attachments: [],
    bots: [],
    voice: null,
    budget: null,
    checkpoint: null,
  });
  useWorkspaceStore.setState({ workingDir: "/home/azero/Work" });
  mockedInvoke.mockImplementation(async (command: string) => {
    if (command === "get_settings") return { "agent.effort": "low" };
    if (command === "list_skills") return [];
    return undefined;
  });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("Curseur Effort", () => {
  it("affiche le niveau persistant et enregistre le changement", async () => {
    render(<Composer />);

    await waitFor(() =>
      expect(screen.getByText("Effort Faible")).toBeTruthy(),
    );
    const slider = screen.getByRole("slider", { name: "Effort" }) as HTMLInputElement;
    expect(slider.value).toBe("0");

    fireEvent.change(slider, { target: { value: "2" } });

    expect(screen.getByText("Effort Max")).toBeTruthy();
    expect(mockedInvoke).toHaveBeenCalledWith("set_setting", {
      key: "agent.effort",
      value: "max",
    });
  });

  it("revient à Effort Moyen par défaut si le réglage est absent", async () => {
    mockedInvoke.mockImplementation(async (command: string) => {
      if (command === "get_settings") return {};
      if (command === "list_skills") return [];
      return undefined;
    });
    render(<Composer />);
    await waitFor(() => expect(screen.getByText("Effort Moyen")).toBeTruthy());
    const slider = screen.getByRole("slider", { name: "Effort" }) as HTMLInputElement;
    expect(slider.value).toBe("1");
  });
});
