import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
// @ts-expect-error les types Node ne sont pas inclus dans le tsconfig de l'UI
import { readFileSync } from "node:fs";
// @ts-expect-error types Node absents du tsconfig UI
import { fileURLToPath } from "node:url";
import { invoke } from "@tauri-apps/api/core";
import { Sidebar } from "./Sidebar";
import { SidePanel } from "./SidePanel";
import { Topbar } from "./Topbar";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useWorkspaceStore } from "../store/workspace";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => []),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

vi.mock("./ArtifactPanel", () => ({ ArtifactPanel: () => null }));
vi.mock("./MissionControl", () => ({ MissionControl: () => null }));
vi.mock("./BrowserPreview", () => ({ BrowserPreview: () => null }));

function read(path: string): string {
  return readFileSync(fileURLToPath(new URL(path, import.meta.url)), "utf8");
}

function setWidth(width: number) {
  Object.defineProperty(window, "innerWidth", {
    value: width,
    configurable: true,
    writable: true,
  });
  window.dispatchEvent(new Event("resize"));
}

const NAV_LABELS = [
  "Botothèque",
  "Mémoire",
  "Conversation",
  "MCP",
  "Compétences",
  "Connexions",
  "Studio",
  "Missions",
  "Flotte",
  "Automatisations",
  "Documents",
  "Galerie",
  "Coûts",
  "Doctor",
  "Réglages",
];

const SECTIONS = ["Assistant", "Outils", "Travail", "Données", "Système"];

beforeEach(() => {
  window.localStorage.clear();
  useAppStore.setState({
    locale: "fr",
    view: "chat",
    panelOpen: true,
    panelTab: "artifacts",
    modelPickerOpen: false,
    doctorOpen: false,
    memoryOpen: false,
    sidebarCollapsed: false,
    interfaceMode: "advanced",
    galleryEnabled: true,
  });
  useChatStore.setState({
    sessions: [
      {
        id: "s1",
        title: "Conversation test",
        model: "deepseek-ai/deepseek-v4.1-flash-1017",
        botId: "glm",
        createdAt: Date.now(),
        updatedAt: Date.now(),
      },
    ],
    activeSessionId: "s1",
    sessionsError: null,
    selectedModel: "deepseek-ai/deepseek-v4.1-flash-1017",
    selectedProviderId: "ollama-local",
    providers: [
      {
        provider: {
          id: "ollama-local",
          name: "Ollama local",
          protocol: "ollama",
          baseUrl: "http://127.0.0.1:11434",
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
  setWidth(1024);
});

afterEach(() => cleanup());

describe("Intégrité du shell — 1024×680 et 1920×1080", () => {
  it("garde les sessions et les 15 vues dans des zones distinctes", () => {
    const { container } = render(
      <>
        <Sidebar />
        <Topbar />
        <SidePanel />
      </>,
    );

    // Sessions : toujours présentes, groupées, jamais écrasées par la nav.
    const sessionsZone = container.querySelector(".sidebar-sessions") as HTMLElement;
    expect(sessionsZone).toBeTruthy();
    expect(within(sessionsZone).getByText("Conversation test")).toBeTruthy();
    expect(within(sessionsZone).getByText("Aujourd'hui")).toBeTruthy();

    // Nav : 5 sections et 15 vues, dans un conteneur défilant dédié.
    const nav = container.querySelector(".sidebar-nav");
    expect(nav).toBeTruthy();
    const navElement = nav as HTMLElement;
    const navButtons = navElement.querySelectorAll(".sidebar-nav-item");
    expect(navButtons).toHaveLength(15);
    for (const label of NAV_LABELS) {
      expect(within(navElement).getByRole("button", { name: label })).toBeTruthy();
    }
    for (const section of SECTIONS) {
      expect(screen.getByText(section)).toBeTruthy();
    }
    const footer = container.querySelector(".sidebar-footer");
    expect(footer?.querySelectorAll(".sidebar-nav-item").length ?? 0).toBe(0);

    // Panneau : onglets présents et atteignables dans son en-tête.
    expect(screen.getByRole("tab", { name: "Artifacts" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "Flotte" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "Tâches" })).toBeTruthy();
    expect(screen.getByRole("tab", { name: "Aperçu" })).toBeTruthy();

    // Pill modèle : nom complet disponible (texte ou infobulle).
    const pill = container.querySelector(".model-pill") as HTMLElement;
    expect(pill.getAttribute("title")).toContain("deepseek-ai/deepseek-v4.1-flash-1017");
  });

  it("affiche une erreur explicite si les conversations ne chargent pas", () => {
    useChatStore.setState({ sessions: [], sessionsError: "base verrouillée" });
    render(<Sidebar />);
    expect(screen.getByRole("alert")).toBeTruthy();
    expect(screen.getByText(/base verrouillée/)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Ouvrir Doctor" })).toBeTruthy();
  });

  it("garantit par contrat CSS une zone sessions et une nav défilante", () => {
    const css = read("../styles/app.css");
    const sessionsRule = css.match(/\.sidebar-sessions\s*\{[^}]*\}/)?.[0] ?? "";
    expect(sessionsRule).toContain("flex: 1");
    expect(sessionsRule).toMatch(/min-height:\s*120px;/);

    const navRule = css.match(/\.sidebar-nav\s*\{[^}]*\}/)?.[0] ?? "";
    expect(navRule).toContain("overflow-y: auto");
    expect(navRule).toContain("min-height: 0");
    expect(navRule).not.toMatch(/max-height:\s*40%/);

    const pillRule = css.match(/\.model-pill\s*\{[^}]*\}/)?.[0] ?? "";
    const maxWidth = Number(pillRule.match(/max-width:\s*(\d+)px/)?.[1] ?? 0);
    expect(maxWidth).toBeGreaterThanOrEqual(320);

    expect(css).not.toMatch(
      /@container \(max-width: 360px\)\s*\{[\s\S]*?\.panel-tab-label\s*\{\s*display:\s*none/,
    );
  });

  it("masque la Galerie tant que le plugin optionnel gallery n'est pas activé", () => {
    useAppStore.setState({ galleryEnabled: false });
    const { container } = render(<Sidebar />);
    const nav = container.querySelector(".sidebar-nav") as HTMLElement;
    expect(within(nav).queryByRole("button", { name: "Galerie" })).toBeNull();
    expect(within(nav).getByRole("button", { name: "Documents" })).toBeTruthy();
  });

  it("masque les modules étendus en mode Essentiel", () => {
    useAppStore.setState({ interfaceMode: "essential" });
    const { container } = render(<Sidebar />);
    const nav = container.querySelector(".sidebar-nav") as HTMLElement;
    expect(nav.querySelectorAll(".sidebar-nav-item")).toHaveLength(10);
    for (const label of [
      "Botothèque",
      "Conversation",
      "Connexions",
      "Automatisations",
      "Galerie",
    ]) {
      expect(within(nav).queryByRole("button", { name: label })).toBeNull();
    }
    for (const label of [
      "Mémoire",
      "MCP",
      "Compétences",
      "Studio",
      "Missions",
      "Flotte",
      "Documents",
      "Coûts",
      "Doctor",
      "Réglages",
    ]) {
      expect(within(nav).getByRole("button", { name: label })).toBeTruthy();
    }
  });

  it("persiste les filtres de recherche et ouvre la recherche via Ctrl+Shift+S", () => {
    window.localStorage.setItem("glm.sidebar.searchRange", "7d");
    window.localStorage.setItem("glm.sidebar.searchCurrentSession", "true");
    render(<Sidebar />);
    fireEvent.click(screen.getByRole("button", { name: "Rechercher" }));
    const select = screen.getByLabelText("Période de recherche") as HTMLSelectElement;
    expect(select.value).toBe("7d");
    const checkbox = screen.getByLabelText("Session active uniquement") as HTMLInputElement;
    expect(checkbox.checked).toBe(true);
    fireEvent.change(select, { target: { value: "30d" } });
    fireEvent.click(checkbox);
    expect(window.localStorage.getItem("glm.sidebar.searchRange")).toBe("30d");
    expect(window.localStorage.getItem("glm.sidebar.searchCurrentSession")).toBe("false");
    fireEvent.click(screen.getByRole("button", { name: "Effacer les filtres" }));
    expect((screen.getByLabelText("Période de recherche") as HTMLSelectElement).value).toBe("all");
    expect(window.localStorage.getItem("glm.sidebar.searchRange")).toBe("all");

    // Ferme puis rouvre via l'événement global (raccourci Ctrl+Shift+S).
    fireEvent.click(screen.getByRole("button", { name: "Rechercher" }));
    expect(screen.queryByLabelText("Période de recherche")).toBeNull();
    act(() => {
      window.dispatchEvent(new Event("glm:focus-search"));
    });
    expect(screen.getByLabelText("Période de recherche")).toBeTruthy();
  });

  it("navigue entre les résultats de recherche au clavier et ouvre le message ciblé", async () => {
    const message = (id: string, content: string, seq: number) => ({
      id,
      sessionId: "s2",
      role: "assistant",
      content,
      reasoning: null,
      model: null,
      tokensIn: null,
      tokensOut: null,
      providerId: null,
      costUsd: null,
      createdAt: seq,
      seq,
      skills: [],
    });
    const results = [
      message("m1", "premier résultat clé", 1),
      message("m2", "second résultat clé", 2),
    ];
    useChatStore.setState({
      sessions: [
        {
          id: "s2",
          title: "Session deux",
          model: "deepseek-ai/deepseek-v4.1-flash-1017",
          botId: "glm",
          createdAt: Date.now(),
          updatedAt: Date.now(),
        },
      ],
      activeSessionId: "s1",
    });
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "search_messages_hybrid") return results;
      if (command === "list_messages") return results;
      if (command === "session_injected_memories") return [];
      if (command === "message_rag_sources") return [];
      return [];
    });
    render(<Sidebar />);
    fireEvent.click(screen.getByRole("button", { name: "Rechercher" }));
    const input = screen.getByLabelText("Rechercher messages et conversations…");
    fireEvent.change(input, { target: { value: "clé" } });
    await waitFor(() =>
      expect(screen.getByTestId("sidebar-search-count").textContent).toContain("2 résultat"),
    );
    const hits = document.querySelectorAll(".session-hit");
    expect(hits).toHaveLength(2);
    expect(hits[0].className).toContain("is-active");
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(document.querySelectorAll(".session-hit")[1].className).toContain("is-active");
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("list_messages", { sessionId: "s2" }),
    );
    expect(useChatStore.getState().activeSessionId).toBe("s2");
    vi.mocked(invoke).mockImplementation(async () => []);
  });
});
