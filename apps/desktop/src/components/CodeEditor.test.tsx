import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { createEditor } from "../lib/codemirror";
import { CodeEditor } from "./CodeEditor";
import { useAppStore } from "../store/app";
import type { EditorBuffer } from "../store/studio";

vi.mock("../lib/codemirror", () => ({
  createEditor: vi.fn(() => ({
    getContent: () => "",
    focus: () => undefined,
    destroy: () => undefined,
  })),
}));

const buffer: EditorBuffer = {
  path: "src/main.ts",
  name: "main.ts",
  content: "const a = 1;\n",
  original: "const a = 1;\n",
  language: "ts",
  mtime: 10,
  fromChat: false,
  readOnly: false,
};

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  vi.mocked(createEditor).mockClear();
});

afterEach(() => {
  cleanup();
});

describe("CodeEditor", () => {
  it("crée l'éditeur avec la coloration du langage", async () => {
    render(
      <CodeEditor
        buffer={buffer}
        saving={false}
        savedAt={null}
        onChange={() => undefined}
        onSavePath={() => undefined}
        onSave={() => undefined}
      />,
    );
    await waitFor(() => expect(createEditor).toHaveBeenCalled());
    const [, options] = vi.mocked(createEditor).mock.calls[0];
    expect(options.doc).toBe("const a = 1;\n");
    expect(options.readOnly).toBe(false);
    expect(options.language).toBeTruthy();
    expect(screen.getByText("TypeScript")).toBeTruthy();
    expect(screen.getByText("src/main.ts")).toBeTruthy();
  });

  it("signale les modifications et déclenche la sauvegarde", async () => {
    const onChange = vi.fn();
    const onSave = vi.fn();
    const { rerender } = render(
      <CodeEditor
        buffer={buffer}
        saving={false}
        savedAt={null}
        onChange={onChange}
        onSavePath={() => undefined}
        onSave={onSave}
      />,
    );
    await waitFor(() => expect(createEditor).toHaveBeenCalled());

    act(() => {
      vi.mocked(createEditor).mock.calls[0][1].onChange?.("const a = 2;\n");
    });
    expect(onChange).toHaveBeenCalledWith("const a = 2;\n");

    // Tant que le parent n'a pas propagé le contenu, le bouton reste inactif.
    expect(
      screen.getByRole("button", { name: /Enregistrer/ }).hasAttribute("disabled"),
    ).toBe(true);

    rerender(
      <CodeEditor
        buffer={{ ...buffer, content: "const a = 2;\n" }}
        saving={false}
        savedAt={null}
        onChange={onChange}
        onSavePath={() => undefined}
        onSave={onSave}
      />,
    );
    expect(screen.getByText("Modifié")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Enregistrer/ }));
    expect(onSave).toHaveBeenCalledTimes(1);

    // Ctrl+S déclenche aussi la sauvegarde.
    fireEvent.keyDown(screen.getByText("Modifié").closest(".studio-editor")!, {
      key: "s",
      ctrlKey: true,
    });
    expect(onSave).toHaveBeenCalledTimes(2);
  });

  it("affiche « Enregistré » après une sauvegarde", async () => {
    render(
      <CodeEditor
        buffer={buffer}
        saving={false}
        savedAt={Date.now()}
        onChange={() => undefined}
        onSavePath={() => undefined}
        onSave={() => undefined}
      />,
    );
    await waitFor(() => expect(createEditor).toHaveBeenCalled());
    expect(screen.getByText("Enregistré")).toBeTruthy();
  });

  it("permet de nommer un extrait du chat", async () => {
    const onSavePath = vi.fn();
    render(
      <CodeEditor
        buffer={{
          ...buffer,
          path: null,
          name: "extrait.ts",
          fromChat: true,
        }}
        saving={false}
        savedAt={null}
        onChange={() => undefined}
        onSavePath={onSavePath}
        onSave={() => undefined}
      />,
    );
    await waitFor(() => expect(createEditor).toHaveBeenCalled());
    const input = screen.getByLabelText("Chemin du fichier");
    fireEvent.change(input, { target: { value: "src/extrait.ts" } });
    expect(onSavePath).toHaveBeenCalledWith("src/extrait.ts");
    expect(screen.getByText(/Extrait du chat/)).toBeTruthy();
  });
});
