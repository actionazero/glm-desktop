import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MissionsView } from "./MissionsView";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useMissionsStore } from "../store/missions";
import { useWorkspaceStore } from "../store/workspace";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (command: string) => (command === "missions_list" ? [] : null)),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    view: "missions",
    pendingComposerDraft: null,
    firstMissionGuideDismissed: false,
  });
  useChatStore.setState({ selectedModel: "qwen3.5:9b" });
  useWorkspaceStore.setState({ workingDir: "/home/azero/Work" });
  useMissionsStore.setState({
    missions: [],
    selectedId: null,
    detail: null,
    loading: false,
    detailLoading: false,
    error: null,
  });
});

afterEach(cleanup);

describe("MissionsView", () => {
  it("affiche l'onboarding quand aucune mission n'existe", async () => {
    render(<MissionsView />);
    await waitFor(() => expect(screen.getByText("Lance ta première mission interne")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: /Corriger un bug/ }));
    expect(useAppStore.getState().view).toBe("chat");
    expect(useAppStore.getState().pendingComposerDraft).toContain("run_mission");
  });

  it("masque le guide et retombe sur le message vide", async () => {
    render(<MissionsView />);
    await waitFor(() => expect(screen.getByText("Lance ta première mission interne")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: /Masquer/ }));
    expect(screen.queryByText("Lance ta première mission interne")).toBeNull();
    expect(
      screen.getByText(
        "Aucune mission interne pour l'instant. Demande une mission complexe à l'agent ou utilise `run_mission`.",
      ),
    ).toBeTruthy();
  });
});
