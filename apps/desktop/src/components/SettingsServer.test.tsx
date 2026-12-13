import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { SettingsServer } from "./SettingsServer";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
  convertFileSrc: (path: string) => path,
}));

let running: boolean;
let authRequired: boolean;
let catalog: { name: string; description: string; requiresApproval: boolean; allowed: boolean }[];
let allowlist: string[];

beforeEach(() => {
  running = false;
  authRequired = false;
  catalog = [
    {
      name: "read_file",
      description: "Lit un fichier texte.",
      requiresApproval: false,
      allowed: false,
    },
    {
      name: "list_files",
      description: "Liste récursivement les fichiers d'un dossier.",
      requiresApproval: false,
      allowed: false,
    },
  ];
  allowlist = [];
  useAppStore.setState({ locale: "fr" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "server_status":
        return {
          running,
          port: 8765,
          url: "http://127.0.0.1:8765",
          authRequired,
          tokenHint: authRequired ? "sk-…test" : null,
          version: "2.0.0",
        };
      case "server_start":
        running = true;
        return {
          running,
          port: 8765,
          url: "http://127.0.0.1:8765",
          authRequired,
          tokenHint: authRequired ? "sk-…test" : null,
          version: "2.0.0",
        };
      case "server_stop":
        running = false;
        return undefined;
      case "server_set_port":
        return undefined;
      case "server_generate_token":
        authRequired = true;
        return "sk-glm-jeton-de-test";
      case "server_clear_token":
        authRequired = false;
        return undefined;
      case "server_tools_catalog":
        return catalog.map((tool) => ({ ...tool, allowed: allowlist.includes(tool.name) }));
      case "server_tool_allowlist_get":
        return allowlist;
      case "server_tool_allowlist_set": {
        const requested = (args as { tools?: string[] } | undefined)?.tools ?? [];
        allowlist = requested;
        return allowlist;
      }
      default:
        return undefined;
    }
  });
});

afterEach(() => cleanup());

describe("Réglages — serveur local", () => {
  it("affiche l'état, démarre, arrête et notifie", async () => {
    const notice = vi.fn();
    render(<SettingsServer onNotice={notice} />);
    expect(await screen.findByText("Arrêté. Démarrez-le pour accepter des requêtes locales.")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /Démarrer/ }));
    await waitFor(() =>
      expect(notice).toHaveBeenCalledWith("Serveur démarré : http://127.0.0.1:8765"),
    );
    expect(await screen.findByText("En écoute sur http://127.0.0.1:8765")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /Arrêter/ }));
    await waitFor(() => expect(notice).toHaveBeenCalledWith("Serveur arrêté."));
  });

  it("enregistre le port et le verrouille quand le serveur tourne", async () => {
    render(<SettingsServer onNotice={vi.fn()} />);
    const input = await screen.findByDisplayValue("8765");
    fireEvent.change(input, { target: { value: "9000" } });
    fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("server_set_port", { port: 9000 }),
    );

    running = true;
    fireEvent.click(screen.getByRole("button", { name: /Actualiser/ }));
    await waitFor(() => expect(screen.getByRole("button", { name: /Arrêter/ })).toBeTruthy());
    expect((screen.getByDisplayValue("8765") as HTMLInputElement).disabled).toBe(true);
  });

  it("génère un jeton affiché une seule fois puis permet de le supprimer", async () => {
    render(<SettingsServer onNotice={vi.fn()} />);
    expect(
      await screen.findByText(
        "Aucun jeton : seules les connexions locales à 127.0.0.1 sont acceptées.",
      ),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Générer un jeton/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("server_generate_token"),
    );
    expect(await screen.findByText("sk-glm-jeton-de-test")).toBeTruthy();
    expect(screen.getByText(/ne sera affiché qu'une fois/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /Supprimer le jeton/ }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("server_clear_token"));
  });
});

describe("Réglages — outils exposés à l'API", () => {
  it("liste uniquement les outils éligibles et enregistre l'allowlist", async () => {
    const notice = vi.fn();
    render(<SettingsServer onNotice={notice} />);

    expect(await screen.findByText("Outils exposés à l'API")).toBeTruthy();
    expect(screen.getByText("read_file")).toBeTruthy();
    expect(screen.getByText("list_files")).toBeTruthy();
    expect(screen.queryByText("run_shell")).toBeNull();
    expect(screen.getByText(/liste noire est appliquée par le serveur/)).toBeTruthy();

    const listFiles = screen.getByRole("checkbox", { name: /list_files/ }) as HTMLInputElement;
    expect(listFiles.checked).toBe(false);
    fireEvent.click(listFiles);
    fireEvent.click(screen.getByRole("button", { name: "Enregistrer les outils" }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("server_tool_allowlist_set", {
        tools: ["list_files"],
      }),
    );
    await waitFor(() => expect(notice).toHaveBeenCalledWith("Liste d'outils enregistrée."));
    expect((screen.getByRole("checkbox", { name: /list_files/ }) as HTMLInputElement).checked).toBe(
      true,
    );
  });

  it("explique le refus par défaut et le redémarrage nécessaire", async () => {
    render(<SettingsServer onNotice={vi.fn()} />);
    expect(
      await screen.findByText(
        "Aucun outil autorisé : les requêtes contenant `tools` sont refusées (400 `tools_not_enabled`).",
      ),
    ).toBeTruthy();
    expect(screen.getByText(/Redémarrez le serveur pour appliquer cette liste/)).toBeTruthy();
    expect(screen.getByText("0 outil(s) autorisé(s)")).toBeTruthy();
    expect(
      (screen.getByRole("button", { name: "Enregistrer les outils" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);
  });

  it("préremplit les cases depuis l'allowlist persistée", async () => {
    allowlist = ["read_file"];
    render(<SettingsServer onNotice={vi.fn()} />);
    const readFile = (await screen.findByRole("checkbox", {
      name: /read_file/,
    })) as HTMLInputElement;
    expect(readFile.checked).toBe(true);
    expect(
      (screen.getByRole("checkbox", { name: /list_files/ }) as HTMLInputElement).checked,
    ).toBe(false);
    expect(screen.getByText("1 outil(s) autorisé(s)")).toBeTruthy();
  });
});
