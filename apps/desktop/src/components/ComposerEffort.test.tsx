import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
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

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    runtime: "tauri",
    enterToSend: true,
    effort: "medium",
  });
  useChatStore.setState({
    status: "idle",
    selectedModel: "qwen4:latest",
    models: [],
    modelsError: null,
    attachments: [],
    bots: [],
    voice: null,
    budget: null,
    checkpoint: null,
  });
  useWorkspaceStore.setState({ workingDir: "/home/azero/Work" });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("Composer et effort", () => {
  it("n'affiche plus la grande barre Effort et garde une mention discrète", () => {
    const { container } = render(<Composer />);
    expect(container.querySelector(".composer-effort")).toBeNull();
    expect(screen.queryByRole("slider", { name: "Effort" })).toBeNull();
    expect(container.querySelector(".composer-effort-mention")?.textContent).toContain(
      "Moyen",
    );
  });

  it("reflète le niveau Effort global dans le pied du composer", () => {
    useAppStore.setState({ effort: "max" });
    const { container } = render(<Composer />);
    expect(container.querySelector(".composer-effort-mention")?.textContent).toContain(
      "Max",
    );
  });
});
