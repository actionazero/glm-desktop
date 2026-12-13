import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import type { Attachment, GalleryImage } from "@glm/shared";
import { GalleryView } from "./GalleryView";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

function galleryImage(overrides: Partial<GalleryImage> = {}): GalleryImage {
  return {
    id: "img-1",
    path: "/home/azero/.local/share/glm-desktop/images/2026-chat.png",
    prompt: "un renard dans la neige",
    provider: "comfyui",
    model: "sd_xl_base_1.0.safetensors",
    width: 1024,
    height: 1024,
    bytes: 1_500_000,
    favorite: false,
    createdAt: 1_700_000_000_000,
    ...overrides,
  };
}

const attachment: Attachment = {
  id: "att-1",
  sessionId: "session-1",
  name: "2026-chat.png",
  path: "/home/azero/.local/share/glm-desktop/images/2026-chat.png",
  kind: "image",
  size: 1_500_000,
  chars: 0,
  createdAt: 1_700_000_000_000,
};

let images: GalleryImage[];
let attachFile: ReturnType<typeof vi.fn>;

beforeEach(() => {
  useAppStore.setState({ locale: "fr", view: "images" });
  images = [
    galleryImage(),
    galleryImage({
      id: "img-2",
      path: "/home/azero/.local/share/glm-desktop/images/2026-nuage.png",
      prompt: "un nuage violet",
      provider: "openai",
      model: "gpt-image-1",
      favorite: true,
      createdAt: 1_700_000_100_000,
    }),
  ];
  attachFile = vi.fn(async () => attachment);
  useChatStore.setState({ attachFile: attachFile as never });

  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "images_list":
        return images;
      case "images_providers":
        return ["comfyui", "openai"];
      case "images_delete": {
        const input = args as { imageId: string };
        images = images.filter((entry) => entry.id !== input.imageId);
        return undefined;
      }
      case "images_favorite":
        return undefined;
      case "images_export":
        return "/home/azero/Images/export.png";
      default:
        return undefined;
    }
  });
  vi.mocked(listen).mockReset();
  vi.mocked(listen).mockImplementation(async () => () => undefined);
  vi.mocked(save).mockReset();
  vi.mocked(save).mockImplementation(async () => null);
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("Galerie", () => {
  it("liste les images et filtre par provider", async () => {
    render(<GalleryView />);
    expect(await screen.findByText("un renard dans la neige")).toBeTruthy();
    expect(screen.getByText("un nuage violet")).toBeTruthy();
    expect(
      screen.getByText("2", { selector: ".gallery-count-badge" }),
    ).toBeTruthy();

    fireEvent.change(screen.getByLabelText("Provider"), {
      target: { value: "openai" },
    });
    expect(screen.queryByText("un renard dans la neige")).toBeNull();
    expect(screen.getByText("un nuage violet")).toBeTruthy();
  });

  it("envoie une image dans le chat", async () => {
    render(<GalleryView />);
    await screen.findByText("un renard dans la neige");
    const card = screen
      .getByText("un renard dans la neige")
      .closest("article") as HTMLElement;
    fireEvent.click(
      within(card).getByRole("button", { name: "Envoyer dans le chat" }),
    );
    await waitFor(() =>
      expect(attachFile).toHaveBeenCalledWith(images[0].path),
    );
    await waitFor(() => expect(useAppStore.getState().view).toBe("chat"));
  });

  it("supprime une image après confirmation", async () => {
    render(<GalleryView />);
    await screen.findByText("un renard dans la neige");
    const card = screen
      .getByText("un renard dans la neige")
      .closest("article") as HTMLElement;
    fireEvent.click(within(card).getByRole("button", { name: "Supprimer" }));

    const dialog = await screen.findByRole("alertdialog");
    fireEvent.click(within(dialog).getByText("Supprimer"));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("images_delete", {
        imageId: "img-1",
      }),
    );
    await waitFor(() =>
      expect(screen.queryByText("un renard dans la neige")).toBeNull(),
    );
  });

  it("exporte un PNG via le dialogue de sauvegarde", async () => {
    vi.mocked(save).mockImplementation(async () => "/home/azero/Images/renard");
    render(<GalleryView />);
    await screen.findByText("un renard dans la neige");
    const card = screen
      .getByText("un renard dans la neige")
      .closest("article") as HTMLElement;
    fireEvent.click(within(card).getByRole("button", { name: "Exporter" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("images_export", {
        imageId: "img-1",
        path: "/home/azero/Images/renard",
      }),
    );
  });

  it("génère une image depuis la galerie", async () => {
    render(<GalleryView />);
    await screen.findByText("un renard dans la neige");
    fireEvent.change(screen.getByLabelText("Prompt de génération"), {
      target: { value: "un cerf au lever du jour" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Générer/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("images_generate", {
        prompt: "un cerf au lever du jour",
        size: 1024,
      }),
    );
  });
});
