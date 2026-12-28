import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { DoctorDialog } from "./DoctorDialog";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => "/home/azero/support.md"),
}));

vi.mock("../lib/backup", () => ({
  dataDoctor: vi.fn(async () => ({
    databaseBytes: 3_000_000,
    integrityOk: true,
    schemaVersion: 48,
    counts: {
      sessions: 1,
      messages: 2,
      bots: 1,
      subagentTemplates: 0,
      customAgents: 0,
      documents: 1,
      documentChunks: 2,
      automations: 0,
      prompts: 0,
      settings: 0,
      connections: 0,
      providers: 1,
      images: 0,
      memories: 0,
      userMemories: 0,
      agentRuns: 0,
    },
    dataDir: "/tmp/glm",
    backupsDir: "/tmp/glm/backups",
    backups: [],
    lastBackup: null,
    lastExportAt: null,
    lastExportPath: null,
    lastBundleIntegrity: null,
    lastBundleEncrypted: null,
    lastRestoreAt: null,
  })),
}));

const report = {
  generatedAt: 1_700_000_000_000,
  version: "2.40.0",
  checks: [
    { id: "app", label: "Application", status: "ok", detail: "GLM Desktop 2.40.0" },
    { id: "ollama", label: "Ollama", status: "warning", detail: "Ollama accessible" },
  ],
  markdown: "# Rapport de support GLM Desktop\n\nRapport expurgé.",
  json: "{}",
};

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    doctorOpen: true,
    appInfo: {
      name: "GLM Desktop",
      version: "2.40.0",
      tauriVersion: "2",
      dataDir: "/tmp/glm",
      platform: "linux",
      arch: "x86_64",
      debug: false,
    },
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "support_report") return report;
    if (command === "perf_last_turn")
      return {
        totalMs: 2400,
        prepMs: 12,
        keyringMs: 0,
        approvalMs: 350,
        firstTokenMs: 480,
        llmMs: 1500,
        toolsMs: 420,
        llmCalls: 3,
        contextTokens: 12000,
        promptTokens: 15400,
        evalTokens: 2100,
        cachedTokens: 9200,
        cacheCreationTokens: 1800,
        iterations: 2,
      };
    if (command === "documents_reindex") return { documents: [{ id: "d1" }], failed: [] };
    if (command === "save_text_file") return "/home/azero/support.md";
    return undefined;
  });
});

afterEach(() => cleanup());

describe("Doctor — rapport de support", () => {
  it("affiche les contrôles et copie le rapport expurgé", async () => {
    const writeText = vi.fn(async () => undefined);
    Object.assign(navigator, { clipboard: { writeText } });
    render(<DoctorDialog />);
    expect(await screen.findByTestId("doctor-checks")).toBeTruthy();
    expect(screen.getByText("GLM Desktop 2.40.0")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Copier le rapport/ }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(report.markdown));
    expect(await screen.findByText(/Rapport de support copié/)).toBeTruthy();
  });

  it("affiche les métriques de performance du dernier tour", async () => {
    render(<DoctorDialog />);
    const performance = await screen.findByTestId("doctor-performance");
    expect(screen.getByText("Performance du dernier tour")).toBeTruthy();
    expect(performance.textContent).toContain("Premier token");
    expect(performance.textContent).toContain("480 ms");
    expect(performance.textContent).toContain("9200");
    expect(performance.textContent).toContain("350 ms");
  });

  it("exporte le rapport et relance la réindexation des documents", async () => {
    render(<DoctorDialog />);
    await screen.findByTestId("doctor-checks");
    fireEvent.click(screen.getByRole("button", { name: "Exporter" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("save_text_file", {
        path: "/home/azero/support.md",
        content: report.markdown,
      }),
    );
    fireEvent.click(screen.getByRole("button", { name: /Réindexer les documents/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("documents_reindex", {
        documentId: null,
        documentIds: null,
      }),
    );
    expect(await screen.findByText(/document\(s\) réindexé/)).toBeTruthy();
  });
});
