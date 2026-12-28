import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { StudioSearchReplaceDialog } from "./StudioSearchReplaceDialog";
import { useAppStore } from "../store/app";
import { useStudioStore } from "../store/studio";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

const matches = [
  {
    path: "src/main.rs",
    line: 3,
    column: 5,
    preview: "let foo = 1;",
    matched: "foo",
  },
  {
    path: "src/lib.rs",
    line: 8,
    column: 1,
    preview: "foo();",
    matched: "foo",
  },
];

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useStudioStore.setState({
    root: "/repo",
    setTab: vi.fn(),
    selectFile: vi.fn(async () => undefined),
    refreshGit: vi.fn(async () => undefined),
    loadRoot: vi.fn(async () => undefined),
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "studio_search_content") {
      return {
        query: "foo",
        matches,
        filesScanned: 4,
        filesMatched: 2,
        truncated: false,
      };
    }
    if (command === "studio_replace_content") {
      return { files: ["src/main.rs", "src/lib.rs"], replacements: 2 };
    }
    return undefined;
  });
});

afterEach(() => cleanup());

describe("Studio — recherche et remplacement global", () => {
  it("recherche, affiche les résultats et remplace après confirmation", async () => {
    const onClose = vi.fn();
    render(<StudioSearchReplaceDialog open onClose={onClose} />);
    fireEvent.change(screen.getByTestId("studio-replace-query"), { target: { value: "foo" } });
    fireEvent.change(screen.getByTestId("studio-replace-value"), { target: { value: "bar" } });
    fireEvent.click(screen.getByTestId("studio-replace-search"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("studio_search_content", {
        query: "foo",
        caseSensitive: false,
        regex: false,
      }),
    );
    const results = await screen.findByTestId("studio-replace-results");
    expect(results.textContent).toContain("src/main.rs");
    expect(screen.getByTestId("studio-replace-summary").textContent).toContain("2 résultat");
    fireEvent.click(screen.getByTestId("studio-replace-all"));
    const confirm = await screen.findAllByRole("button", { name: "Remplacer tout" });
    fireEvent.click(confirm[confirm.length - 1]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("studio_replace_content", {
        query: "foo",
        replacement: "bar",
        caseSensitive: false,
        regex: false,
        paths: ["src/main.rs", "src/lib.rs"],
        approved: true,
      }),
    );
    expect((await screen.findByRole("status")).textContent).toContain("remplacement(s)");
  });

  it("ouvre le fichier et la ligne au clic sur un résultat", async () => {
    const onClose = vi.fn();
    render(<StudioSearchReplaceDialog open onClose={onClose} />);
    fireEvent.change(screen.getByTestId("studio-replace-query"), { target: { value: "foo" } });
    fireEvent.click(screen.getByTestId("studio-replace-search"));
    const hit = await screen.findByText("let foo = 1;");
    fireEvent.click(hit.closest("button")!);
    expect(useStudioStore.getState().selectFile).toHaveBeenCalledWith("src/main.rs", 3);
    expect(onClose).toHaveBeenCalled();
  });
});
