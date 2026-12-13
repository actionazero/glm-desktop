import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { Skill, SkillDraft } from "@glm/shared";
import { SkillsView } from "./SkillsView";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

function skill(overrides: Partial<Skill> = {}): Skill {
  return {
    id: "revue-code",
    name: "Revue de code",
    description: "Relit un diff et signale les bugs",
    content: "# Revue de code\n\n1. Vérifier la correction.",
    path: "/tmp/skills/revue-code/SKILL.md",
    keywords: ["revue", "code review"],
    category: "development",
    version: "1.0",
    requires: ["tools"],
    builtin: true,
    ...overrides,
  };
}

let catalogue: Skill[] = [];

beforeEach(() => {
  useAppStore.setState({ locale: "fr", view: "skills" });
  catalogue = [
    skill(),
    skill({
      id: "redaction-pro",
      name: "Rédaction professionnelle",
      description: "Écrit des emails et rapports",
      category: "writing",
      keywords: ["email", "rapport"],
      requires: [],
    }),
    skill({
      id: "audit-ui",
      name: "Audit d'interface",
      description: "Analyse une capture d'écran",
      category: "system",
      keywords: ["interface", "contraste"],
      requires: ["vision"],
    }),
  ];
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "list_skills":
        return catalogue;
      case "restore_builtin_skills":
        return 2;
      case "create_skill": {
        const input = args as Record<string, string>;
        const created = skill({
          id: "nouvelle",
          name: input.name,
          description: input.description,
          content: input.content,
          keywords: input.keywords.split(",").map((entry) => entry.trim()),
          category: (input.category as Skill["category"]) ?? "development",
          requires: input.requires
            ? (input.requires.split(",") as Skill["requires"])
            : [],
          builtin: false,
        });
        catalogue = [...catalogue, created];
        return created;
      }
      case "duplicate_skill":
        return skill({ id: "copie", name: "Revue de code (copie)", builtin: false });
      case "delete_skill":
        return undefined;
      case "preview_skill_url":
        return {
          sourceUrl: "https://exemple.test/SKILL.md",
          id: "importee",
          name: "Compétence importée",
          description: "Téléchargée par URL",
          content: "# Méthode\n\n1. Faire.",
          keywords: ["import"],
          category: "development",
          version: "1.0",
          requires: [],
          manifest: false,
        } satisfies SkillDraft;
      case "import_skill_draft":
        return skill({
          id: "importee",
          name: "Compétence importée",
          description: "Téléchargée par URL",
          builtin: false,
        });
      default:
        throw new Error(`commande inattendue : ${command}`);
    }
  });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("SkillsView", () => {
  it("groupe par catégorie, filtre et recherche", async () => {
    render(<SkillsView />);
    await waitFor(() =>
      expect(screen.getByText("Revue de code")).toBeTruthy(),
    );
    expect(screen.getAllByText("Développement").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Rédaction").length).toBeGreaterThan(0);

    fireEvent.click(screen.getByRole("tab", { name: /Rédaction/ }));
    await waitFor(() =>
      expect(screen.getByText("Rédaction professionnelle")).toBeTruthy(),
    );
    expect(screen.queryByText("Revue de code")).toBeNull();

    fireEvent.click(screen.getByRole("tab", { name: /Tout/ }));
    fireEvent.change(screen.getByPlaceholderText("Rechercher une compétence…"), {
      target: { value: "contraste" },
    });
    await waitFor(() =>
      expect(screen.getByText("Audit d'interface")).toBeTruthy(),
    );
    expect(screen.queryByText("Rédaction professionnelle")).toBeNull();
  });

  it("ouvre le détail et pré-remplit le composer", async () => {
    const drafts: string[] = [];
    const onDraft = (event: Event) =>
      drafts.push((event as CustomEvent<string>).detail);
    window.addEventListener("glm:composer-draft", onDraft);
    render(<SkillsView />);
    await waitFor(() =>
      expect(screen.getByText("Revue de code")).toBeTruthy(),
    );

    fireEvent.click(screen.getByText("Revue de code"));
    await waitFor(() =>
      expect(screen.getByText("Code review", { exact: false })).toBeTruthy(),
    );
    expect(screen.getByText(/Vérifier la correction/)).toBeTruthy();

    fireEvent.click(screen.getAllByRole("button", { name: "Utiliser" })[0]);
    await waitFor(() => expect(drafts.length).toBe(1));
    expect(drafts[0]).toContain("Revue de code");
    expect(useAppStore.getState().view).toBe("chat");
    window.removeEventListener("glm:composer-draft", onDraft);
  });

  it("restaure les compétences intégrées", async () => {
    render(<SkillsView />);
    await waitFor(() =>
      expect(screen.getByText("Revue de code")).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: /Restaurer/ }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("restore_builtin_skills"),
    );
    await waitFor(() =>
      expect(screen.getByText("2 compétence(s) intégrée(s) restaurée(s).")).toBeTruthy(),
    );
  });

  it("crée une compétence avec catégorie, mots-clés et ressources", async () => {
    render(<SkillsView />);
    await waitFor(() =>
      expect(screen.getByText("Revue de code")).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: /Nouvelle compétence/ }));
    fireEvent.change(screen.getByLabelText("Nom"), {
      target: { value: "Ma compétence" },
    });
    fireEvent.change(
      screen.getByLabelText("Mots-clés (séparés par des virgules)"),
      { target: { value: "test, demo" } },
    );
    fireEvent.change(screen.getByLabelText(/Contenu \(méthode/), {
      target: { value: "# Méthode\n\n1. Faire." },
    });
    fireEvent.click(screen.getByRole("button", { name: "Créer la compétence" }));

    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith(
        "create_skill",
        expect.objectContaining({
          name: "Ma compétence",
          keywords: "test, demo",
          category: "development",
        }),
      ),
    );
  });

  it("importe une compétence par URL après aperçu et confirmation", async () => {
    render(<SkillsView />);
    await waitFor(() =>
      expect(screen.getByText("Revue de code")).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: /Importer par URL/ }));
    fireEvent.change(screen.getByLabelText("URL de la compétence"), {
      target: { value: "https://exemple.test/SKILL.md" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Prévisualiser" }));
    await waitFor(() =>
      expect(screen.getByText("Compétence importée")).toBeTruthy(),
    );
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("preview_skill_url", {
      url: "https://exemple.test/SKILL.md",
    });

    fireEvent.click(
      screen.getByRole("button", { name: "Importer la compétence" }),
    );
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith(
        "import_skill_draft",
        expect.objectContaining({
          draft: expect.objectContaining({ name: "Compétence importée" }),
        }),
      ),
    );
    await waitFor(() =>
      expect(
        screen.getByText("Compétence importée : Compétence importée"),
      ).toBeTruthy(),
    );
  });
});
