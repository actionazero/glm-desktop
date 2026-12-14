import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Topbar } from "./Topbar";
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

function setWidth(width: number) {
  Object.defineProperty(window, "innerWidth", {
    value: width,
    configurable: true,
    writable: true,
  });
  window.dispatchEvent(new Event("resize"));
}

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    view: "chat",
    panelOpen: false,
    modelPickerOpen: false,
  });
  useChatStore.setState({
    sessions: [
      {
        id: "s1",
        title: "Conversation test",
        model: "modele-test",
        botId: "glm",
        createdAt: 1,
        updatedAt: 1,
      },
    ],
    activeSessionId: "s1",
    selectedModel: "modele-test",
    selectedProviderId: "unsloth-local",
    providers: [
      {
        provider: {
          id: "unsloth-local",
          name: "Unsloth Studio",
          protocol: "unsloth",
          baseUrl: "http://127.0.0.1:8888/v1",
          enabled: true,
          isBuiltin: true,
          createdAt: 1,
          updatedAt: 1,
        },
        hasKey: false,
        keyHint: null,
        local: true,
      },
    ],
    exportSession: vi.fn(async () => null),
  });
  useWorkspaceStore.setState({ workingDir: "/home/azero/Work", recentDirs: [] });
  setWidth(1600);
});

afterEach(() => cleanup());

describe("Topbar — groupes responsive", () => {
  it("affiche tous les groupes avec séparateurs en mode large", async () => {
    const { container } = render(<Topbar />);
    const header = container.querySelector(".topbar") as HTMLElement;
    await waitFor(() => expect(header.dataset.mode).toBe("full"));
    expect(container.querySelectorAll(".topbar-group")).toHaveLength(6);
    expect(screen.getByLabelText("Exporter")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Exporter"));
    expect(screen.getByText("Exporter en Markdown")).toBeTruthy();
    expect(screen.queryByLabelText("Plus d'actions")).toBeNull();
  });

  it("replie l'apparence et la langue dans le menu ⋯ en mode compact", async () => {
    setWidth(650);
    const { container } = render(<Topbar />);
    const header = container.querySelector(".topbar") as HTMLElement;
    await waitFor(() => expect(header.dataset.mode).toBe("compact"));
    expect(screen.getByLabelText("Exporter")).toBeTruthy();
    const more = screen.getByLabelText("Plus d'actions");
    fireEvent.click(more);
    expect(screen.getByText("Changer de langue")).toBeTruthy();
    expect(screen.getByText("Recherche web")).toBeTruthy();
    expect(screen.queryByLabelText("Thème · Sombre")).toBeNull();
  });

  it("ne garde que le modèle iconique et le menu ⋯ en mode étroit", async () => {
    setWidth(500);
    const { container } = render(<Topbar />);
    const header = container.querySelector(".topbar") as HTMLElement;
    await waitFor(() => expect(header.dataset.mode).toBe("narrow"));
    expect(screen.queryByText("modele-test")).toBeNull();
    expect(screen.queryByLabelText("Exporter")).toBeNull();
    fireEvent.click(screen.getByLabelText("Plus d'actions"));
    expect(screen.getByText("Exporter en HTML")).toBeTruthy();
    expect(screen.getByText("Panneau latéral")).toBeTruthy();
  });
});

describe("Topbar — état Unsloth", () => {
  const unslothModel = {
    name: "unsloth/LFM2.5-VL-3B-GGUF",
    size: 0,
    parameterSize: "",
    quantization: "UD-Q4_K_XL",
    family: "",
    contextLength: 128000,
    vision: true,
    tools: true,
    loaded: true,
  };

  it("affiche un point vert et le tooltip quand le modèle est chargé", async () => {
    useChatStore.setState({
      selectedProviderId: "unsloth-local",
      selectedModel: unslothModel.name,
      providers: [
        {
          provider: {
            id: "unsloth-local",
            name: "Unsloth Studio (local)",
            protocol: "unsloth",
            baseUrl: "http://127.0.0.1:8888/v1",
            enabled: true,
            isBuiltin: false,
            createdAt: 1,
            updatedAt: 1,
          },
          hasKey: true,
          keyHint: "sk-…1234",
          local: true,
        },
      ],
      modelGroups: [
        {
          providerId: "unsloth-local",
          providerName: "Unsloth Studio (local)",
          protocol: "unsloth",
          local: true,
          error: null,
          models: [unslothModel],
        },
      ],
    });
    const { container } = render(<Topbar />);
    const dot = await waitFor(() => {
      const found = container.querySelector(".pill-state.is-loaded");
      expect(found).not.toBeNull();
      return found as HTMLElement;
    });
    expect(dot.getAttribute("title")).toBe("Unsloth · modèle chargé en mémoire");
  });

  it("signale un studio injoignable sur la pill", async () => {
    useChatStore.setState({
      selectedProviderId: "unsloth-local",
      selectedModel: unslothModel.name,
      modelGroups: [
        {
          providerId: "unsloth-local",
          providerName: "Unsloth Studio (local)",
          protocol: "unsloth",
          local: true,
          error: "Unsloth Studio injoignable",
          models: [],
        },
      ],
    });
    const { container } = render(<Topbar />);
    const dot = await waitFor(() => {
      const found = container.querySelector(".pill-state.is-error");
      expect(found).not.toBeNull();
      return found as HTMLElement;
    });
    expect(dot.getAttribute("title")).toBe(
      "Unsloth Studio injoignable ou clé refusée",
    );
  });
});
