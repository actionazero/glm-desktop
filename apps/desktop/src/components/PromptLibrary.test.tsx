import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { PromptLibrary } from "./PromptLibrary";
import { useAppStore } from "../store/app";
import { useAutomationsStore } from "../store/automations";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

const prompt = {
  id: "prompt-vars",
  title: "Email client",
  content: "Bonjour {{nom|client}}, voici le résumé : {{sujet}}.",
  tags: ["mail"],
  category: "writing",
  favorite: false,
  createdAt: 1,
  updatedAt: 2,
};

beforeEach(() => {
  useAppStore.setState({ locale: "fr", view: "automations" });
  useAutomationsStore.setState({ prompts: [], error: null, notice: null });
  window.localStorage.clear();
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "prompts_list") return [prompt];
    if (command === "prompt_save") return prompt;
    return [];
  });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("bibliothèque de prompts — variables", () => {
  it("ouvre le formulaire, affiche l'aperçu, mémorise et insère le prompt rendu", async () => {
    useAppStore.setState({ pendingComposerDraft: null });
    render(<PromptLibrary />);
    await waitFor(() => expect(screen.getByText("Email client")).toBeTruthy());

    fireEvent.click(screen.getByRole("button", { name: "Insérer" }));
    const dialog = await screen.findByTestId("prompt-variables-dialog");
    expect(dialog).toBeTruthy();
    expect((screen.getByTestId("prompt-variable-nom") as HTMLInputElement).value).toBe("client");
    expect((screen.getByTestId("prompt-variable-sujet") as HTMLInputElement).value).toBe("");

    fireEvent.change(screen.getByTestId("prompt-variable-nom"), { target: { value: "Alice" } });
    fireEvent.change(screen.getByTestId("prompt-variable-sujet"), {
      target: { value: "Facture" },
    });
    expect(screen.getByTestId("prompt-variable-preview").textContent).toBe(
      "Bonjour Alice, voici le résumé : Facture.",
    );
    fireEvent.click(screen.getByTestId("prompt-variables-insert"));
    expect(useAppStore.getState().pendingComposerDraft).toBe(
      "Bonjour Alice, voici le résumé : Facture.",
    );
    expect(
      JSON.parse(window.localStorage.getItem("glm.promptVariables.v1:prompt-vars") ?? "{}"),
    ).toEqual({ nom: "Alice", sujet: "Facture" });
  });

  it("insère directement un prompt sans variable", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) =>
      command === "prompts_list" ? [{ ...prompt, content: "Texte simple" }] : [],
    );
    useAppStore.setState({ pendingComposerDraft: null });
    render(<PromptLibrary />);
    await waitFor(() => expect(screen.getByText("Email client")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "Insérer" }));
    expect(screen.queryByTestId("prompt-variables-dialog")).toBeNull();
    expect(useAppStore.getState().pendingComposerDraft).toBe("Texte simple");
  });
});
