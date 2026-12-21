import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { FirstMissionGuide } from "./FirstMissionGuide";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useWorkspaceStore } from "../store/workspace";

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    view: "missions",
    pendingComposerDraft: null,
    firstMissionGuideDismissed: false,
  });
  useChatStore.setState({
    selectedModel: "qwen3.5:9b",
    selectedProviderId: "ollama-local",
    models: [],
  });
  useWorkspaceStore.setState({ workingDir: "/home/azero/Work" });
});

afterEach(cleanup);

describe("FirstMissionGuide", () => {
  it("affiche le dossier de travail et le modèle sélectionné", () => {
    render(<FirstMissionGuide onDismiss={vi.fn()} />);
    expect(screen.getByText("Lance ta première mission interne")).toBeTruthy();
    expect(screen.getByText("/home/azero/Work")).toBeTruthy();
    expect(screen.getByText("qwen3.5:9b")).toBeTruthy();
  });

  it("prépare une mission dans le composeur et bascule sur le chat", () => {
    render(<FirstMissionGuide onDismiss={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: /Corriger un bug/ }));
    expect(useAppStore.getState().view).toBe("chat");
    expect(useAppStore.getState().pendingComposerDraft).toContain("run_mission");
  });

  it("appelle le masquage du guide", () => {
    const onDismiss = vi.fn();
    render(<FirstMissionGuide onDismiss={onDismiss} />);
    fireEvent.click(screen.getByRole("button", { name: /Masquer/ }));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it("signale un modèle local volumineux", () => {
    useChatStore.setState({
      selectedProviderId: "ollama-local",
      selectedModel: "qwen3.5-9b",
      models: [
        {
          name: "qwen3.5-9b",
          size: 4_000_000_000,
          parameterSize: "9.0B",
          quantization: "IQ3_XXS",
          family: "qwen35",
          tools: true,
        },
      ],
    });
    render(<FirstMissionGuide onDismiss={vi.fn()} />);
    expect(screen.getByRole("note").textContent).toContain("volumineux");
  });

  it("signale un modèle local trop petit pour planifier", () => {
    useChatStore.setState({
      selectedProviderId: "ollama-local",
      selectedModel: "qwen3.5-0.8b-bf16:latest",
      models: [
        {
          name: "qwen3.5-0.8b-bf16:latest",
          size: 1_500_000_000,
          parameterSize: "752.39M",
          quantization: "BF16",
          family: "qwen35",
          tools: true,
        },
      ],
    });
    render(<FirstMissionGuide onDismiss={vi.fn()} />);
    expect(screen.getByRole("note").textContent).toContain("trop petit");
  });
});
