import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import type { Attachment, GalleryImage, ImageJobPayload } from "@glm/shared";
import { dictionaries } from "../i18n";
import { useAppStore } from "../store/app";
import { GalleryView } from "../../../../plugins-ui/gallery/src/components/GalleryView";
import { applyPluginHost } from "../../../../plugins-ui/gallery/src/host";
import { useGalleryStore } from "../../../../plugins-ui/gallery/src/store/gallery";
import { useImageJobStore } from "../../../../plugins-ui/gallery/src/store/imageJobs";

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
    presetId: null,
    platform: null,
    promptUsed: null,
    sourceImageId: null,
    groupId: null,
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
let jobPayloads: ImageJobPayload[];
let imageSettings: Record<string, string>;
let attachFile: ReturnType<typeof vi.fn>;

beforeEach(() => {
  localStorage.clear();
  useGalleryStore.setState({
    selectedPresetId: "square-1024",
    recentPresetIds: [],
    customWidth: 1024,
    customHeight: 1024,
    anchor: "center",
    enrichPrompt: false,
    showGuides: false,
    exportFormat: "png",
    exportQuality: 90,
    declinePresetIds: [],
    declineStrategies: {},
  });
  useImageJobStore.setState({ jobs: [] });
  jobPayloads = [];
  imageSettings = {
    "images.provider": "openrouter",
    "images.providerId": "openrouter",
    "images.model": "google/gemini-nano-banana-3",
    "images.baseUrl": "",
    "images.cloudEnabled": "true",
  };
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
  applyPluginHost({
    locale: "fr",
    messages: dictionaries,
    setView: (view: string) => useAppStore.getState().setView(view as never),
    attachFile: attachFile as never,
    selectedProviderId: "ollama-local",
    selectedModel: "test-model",
  });

  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "images_list":
        return images;
      case "images_providers":
        return ["comfyui", "openai"];
      case "get_settings":
        return imageSettings;
      case "set_setting": {
        const input = args as { key: string; value: string };
        imageSettings = { ...imageSettings, [input.key]: input.value };
        return undefined;
      }
      case "list_providers":
        return [
          {
            provider: {
              id: "openrouter",
              name: "OpenRouter",
              protocol: "openai",
              baseUrl: "https://openrouter.ai/api/v1",
              enabled: true,
              isBuiltin: true,
              createdAt: 0,
              updatedAt: 0,
            },
            hasKey: true,
            keyHint: "sk-…",
            local: false,
          },
        ];
      case "images_models": {
        const input = args as { provider?: string };
        return {
          provider: input.provider ?? "",
          models:
            input.provider === "comfyui"
              ? [
                  {
                    id: "sd_xl_base_1.0.safetensors",
                    name: "SDXL Base 1.0",
                  },
                ]
              : [
                  { id: "google/gemini-nano-banana-3", name: "Nano Banana 3" },
                  { id: "bytedance-seed/seedream-5-0-flash", name: "Seedream 5 Flash" },
                ],
          error: null,
          defaultModel: "",
        };
      }
      case "images_delete": {
        const input = args as { imageId: string };
        images = images.filter((entry) => entry.id !== input.imageId);
        return undefined;
      }
      case "images_favorite":
        return undefined;
      case "images_export":
        return "/home/azero/Images/export.png";
      case "images_generate":
        return images[0];
      case "images_enhance_prompt":
        return "Un cerf majestueux au lever du jour, composition centrée";
      case "images_jobs_list":
        return jobPayloads;
      case "images_job_cancel":
        return undefined;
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
    expect(screen.getByText("2", { selector: ".gallery-count-badge" })).toBeTruthy();

    fireEvent.change(screen.getByLabelText("Filtrer par provider"), {
      target: { value: "openai" },
    });
    expect(screen.queryByText("un renard dans la neige")).toBeNull();
    expect(screen.getByText("un nuage violet")).toBeTruthy();
  });

  it("liste tous les providers génératifs dans le filtre, même sans image", async () => {
    images = [];
    const baseImplementation = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "images_providers") return [];
      if (baseImplementation) return baseImplementation(command, args as never);
      return undefined;
    });
    render(<GalleryView />);
    const select = (await screen.findByLabelText("Filtrer par provider")) as HTMLSelectElement;
    await waitFor(() =>
      expect(Array.from(select.options).map((option) => option.value)).toEqual([
        "all",
        "comfyui",
        "a1111",
        "openai",
        "gemini",
        "openrouter",
      ]),
    );
  });

  it("permet de choisir le provider et le modèle de génération depuis la Galerie", async () => {
    render(<GalleryView />);
    await screen.findByText("un renard dans la neige");
    const modelSelect = (await screen.findByLabelText("Modèle / checkpoint")) as HTMLSelectElement;
    await waitFor(() =>
      expect(within(modelSelect).getByRole("option", { name: /Seedream 5 Flash/ })).toBeTruthy(),
    );
    fireEvent.change(modelSelect, {
      target: { value: "bytedance-seed/seedream-5-0-flash" },
    });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "images.model",
        value: "bytedance-seed/seedream-5-0-flash",
      }),
    );
    expect(modelSelect.value).toBe("bytedance-seed/seedream-5-0-flash");

    const providerSelect = screen.getByLabelText("Provider de génération") as HTMLSelectElement;
    fireEvent.change(providerSelect, { target: { value: "comfyui" } });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "images.provider",
        value: "comfyui",
      }),
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("images_models", {
        provider: "comfyui",
        baseUrl: "",
        providerId: "",
      }),
    );
    await waitFor(() => expect(modelSelect.value).toBe("sd_xl_base_1.0.safetensors"));
    expect(modelSelect.value).toBe("sd_xl_base_1.0.safetensors");
  });

  it("envoie une image dans le chat", async () => {
    render(<GalleryView />);
    await screen.findByText("un renard dans la neige");
    const card = screen.getByText("un renard dans la neige").closest("article") as HTMLElement;
    fireEvent.click(within(card).getByRole("button", { name: "Envoyer dans le chat" }));
    await waitFor(() => expect(attachFile).toHaveBeenCalledWith(images[0].path));
    await waitFor(() => expect(useAppStore.getState().view).toBe("chat"));
  });

  it("supprime une image après confirmation", async () => {
    render(<GalleryView />);
    await screen.findByText("un renard dans la neige");
    const card = screen.getByText("un renard dans la neige").closest("article") as HTMLElement;
    fireEvent.click(within(card).getByRole("button", { name: "Supprimer" }));

    const dialog = await screen.findByRole("alertdialog");
    fireEvent.click(within(dialog).getByText("Supprimer"));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("images_delete", {
        imageId: "img-1",
      }),
    );
    await waitFor(() => expect(screen.queryByText("un renard dans la neige")).toBeNull());
  });

  it("exporte un PNG via le dialogue de sauvegarde", async () => {
    vi.mocked(save).mockImplementation(async () => "/home/azero/Images/renard");
    render(<GalleryView />);
    await screen.findByText("un renard dans la neige");
    const card = screen.getByText("un renard dans la neige").closest("article") as HTMLElement;
    fireEvent.click(within(card).getByRole("button", { name: "Exporter" }));
    await waitFor(() =>
      expect(save).toHaveBeenCalledWith(
        expect.objectContaining({
          defaultPath: "generic-generic-un-renard-dans-la-neige.png",
        }),
      ),
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("images_export", {
        imageId: "img-1",
        path: "/home/azero/Images/renard",
        format: "png",
        quality: 90,
        guides: false,
      }),
    );
  });

  it("affiche les guides de zone sûre et exporte en JPEG avec guides", async () => {
    images = [
      galleryImage({
        presetId: "instagram-story",
        platform: "instagram",
        width: 1080,
        height: 1920,
        prompt: "Un Renard dans la neige !",
      }),
    ];
    render(<GalleryView />);
    await screen.findByText("Un Renard dans la neige !");
    fireEvent.click(screen.getByRole("button", { name: /Choisir un format/ }));
    fireEvent.click(screen.getByRole("button", { name: /Story \/ Reel/ }));
    const guidesCheckbox = screen.getByLabelText("Afficher les guides");
    fireEvent.click(guidesCheckbox);
    expect(document.querySelector(".gallery-safe-guide--preview")).not.toBeNull();
    fireEvent.change(screen.getByLabelText("Format d'export"), {
      target: { value: "jpeg" },
    });
    fireEvent.change(screen.getByLabelText("Qualité JPEG"), {
      target: { value: "75" },
    });
    vi.mocked(save).mockImplementation(async () => "/home/azero/Images/renard");
    const card = screen.getByText("Un Renard dans la neige !").closest("article") as HTMLElement;
    fireEvent.click(within(card).getByRole("button", { name: "Exporter" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("images_export", {
        imageId: "img-1",
        path: "/home/azero/Images/renard",
        format: "jpeg",
        quality: 75,
        guides: false,
      }),
    );
    fireEvent.click(within(card).getByRole("button", { name: "Ouvrir" }));
    const detail = await screen.findByRole("dialog", { name: "Détail de l'image" });
    expect((within(detail).getByLabelText("Afficher les guides") as HTMLInputElement).checked).toBe(
      true,
    );
    expect(document.querySelector(".gallery-safe-guide--detail")).not.toBeNull();
    vi.mocked(save).mockImplementationOnce(async () => "/home/azero/Images/guides");
    fireEvent.click(within(detail).getByRole("button", { name: "Exporter avec guides" }));
    await waitFor(() =>
      expect(save).toHaveBeenCalledWith(
        expect.objectContaining({
          defaultPath: "instagram-instagram-story-un-renard-dans-la-neige-guides.jpg",
        }),
      ),
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("images_export", {
        imageId: "img-1",
        path: "/home/azero/Images/guides",
        format: "jpeg",
        quality: 75,
        guides: true,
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
        promptUsed: "un cerf au lever du jour",
        presetId: "square-1024",
        customWidth: 1024,
        customHeight: 1024,
        anchor: "center",
        size: 1024,
      }),
    );
  });

  it("adapte le prompt au réseau quand l'option est activée", async () => {
    render(<GalleryView />);
    await screen.findByText("un renard dans la neige");
    fireEvent.click(screen.getByLabelText("Adapter au réseau"));
    fireEvent.change(screen.getByLabelText("Prompt de génération"), {
      target: { value: "un cerf" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Générer/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("images_enhance_prompt", {
        prompt: "un cerf",
        presetId: "square-1024",
        customWidth: 1024,
        customHeight: 1024,
        providerId: "ollama-local",
        model: "test-model",
      }),
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        "images_generate",
        expect.objectContaining({
          prompt: "un cerf",
          promptUsed: "Un cerf majestueux au lever du jour, composition centrée",
        }),
      ),
    );
  });

  it("affiche les métadonnées sociales dans le détail d'image", async () => {
    images = [
      galleryImage({
        presetId: "instagram-story",
        platform: "instagram",
        promptUsed: "Prompt enrichi pour story",
      }),
    ];
    render(<GalleryView />);
    await screen.findByText("un renard dans la neige");
    const card = screen.getByText("un renard dans la neige").closest("article") as HTMLElement;
    fireEvent.click(within(card).getByRole("button", { name: "Ouvrir" }));
    const dialog = await screen.findByRole("dialog", { name: "Détail de l'image" });
    expect(within(dialog).getByText("Instagram")).toBeTruthy();
    expect(within(dialog).getByText("Story / Reel")).toBeTruthy();
    expect(within(dialog).getByText("Prompt utilisé")).toBeTruthy();
    expect(within(dialog).getByText("Prompt enrichi pour story")).toBeTruthy();
  });

  function installVirtualResizeObserver(): () => void {
    const original = globalThis.ResizeObserver;
    const widthDescriptor = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientWidth");
    const heightDescriptor = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientHeight");
    const offsetHeightDescriptor = Object.getOwnPropertyDescriptor(
      HTMLElement.prototype,
      "offsetHeight",
    );
    class VirtualResizeObserver {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
    Object.defineProperty(globalThis, "ResizeObserver", {
      configurable: true,
      value: VirtualResizeObserver,
    });
    Object.defineProperty(HTMLElement.prototype, "clientWidth", {
      configurable: true,
      get: () => 1000,
    });
    Object.defineProperty(HTMLElement.prototype, "clientHeight", {
      configurable: true,
      get: () => 720,
    });
    Object.defineProperty(HTMLElement.prototype, "offsetHeight", {
      configurable: true,
      get(this: HTMLElement) {
        if (this.classList.contains("document-row")) return 70;
        if (this.classList.contains("gallery-row")) return 330;
        if (this.classList.contains("connection-feed-row")) return 96;
        return 0;
      },
    });
    return () => {
      if (original) {
        Object.defineProperty(globalThis, "ResizeObserver", {
          configurable: true,
          value: original,
        });
      } else {
        delete (globalThis as { ResizeObserver?: unknown }).ResizeObserver;
      }
      if (widthDescriptor) {
        Object.defineProperty(HTMLElement.prototype, "clientWidth", widthDescriptor);
      } else {
        delete (HTMLElement.prototype as { clientWidth?: unknown }).clientWidth;
      }
      if (heightDescriptor) {
        Object.defineProperty(HTMLElement.prototype, "clientHeight", heightDescriptor);
      } else {
        delete (HTMLElement.prototype as { clientHeight?: unknown }).clientHeight;
      }
      if (offsetHeightDescriptor) {
        Object.defineProperty(HTMLElement.prototype, "offsetHeight", offsetHeightDescriptor);
      } else {
        delete (HTMLElement.prototype as { offsetHeight?: unknown }).offsetHeight;
      }
    };
  }

  it("virtualise une galerie de plus de 100 images", async () => {
    const restore = installVirtualResizeObserver();
    try {
      images = Array.from({ length: 150 }, (_, index) =>
        galleryImage({
          id: `img-${index}`,
          path: `/tmp/img-${index}.png`,
          prompt: `image virtuelle ${index}`,
        }),
      );
      const { container } = render(<GalleryView />);
      expect(await screen.findByText("image virtuelle 0")).toBeTruthy();
      const cards = container.querySelectorAll(".gallery-card");
      expect(cards.length).toBeGreaterThan(0);
      expect(cards.length).toBeLessThan(150);
    } finally {
      restore();
    }
  });

  it("décline une image existante sur plusieurs formats, affiche la progression et annule", async () => {
    const payload: ImageJobPayload = {
      job: {
        id: "job-1",
        kind: "derivation",
        status: "running",
        sourceImageId: "img-1",
        prompt: "un renard dans la neige",
        groupId: "job-1",
        total: 2,
        completed: 0,
        error: null,
        chatProviderId: "ollama-local",
        chatModel: "test-model",
        createdAt: 1_700_000_200_000,
        updatedAt: 1_700_000_200_000,
        finishedAt: null,
      },
      items: [
        {
          id: "item-1",
          jobId: "job-1",
          presetId: "instagram-post",
          platform: "instagram",
          strategy: "derive",
          width: 1080,
          height: 1080,
          anchor: "center",
          promptUsed: null,
          status: "queued",
          imageId: null,
          error: null,
          position: 0,
          createdAt: 1_700_000_200_000,
          updatedAt: 1_700_000_200_000,
          finishedAt: null,
        },
        {
          id: "item-2",
          jobId: "job-1",
          presetId: "youtube-banner",
          platform: "youtube",
          strategy: "regenerate",
          width: 2560,
          height: 1440,
          anchor: "center",
          promptUsed: null,
          status: "queued",
          imageId: null,
          error: null,
          position: 1,
          createdAt: 1_700_000_200_000,
          updatedAt: 1_700_000_200_000,
          finishedAt: null,
        },
      ],
    };
    const baseImplementation = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "images_decline") {
        jobPayloads = [payload];
        return payload;
      }
      if (baseImplementation) return baseImplementation(command, args as never);
      return undefined;
    });
    render(<GalleryView />);
    await screen.findByText("un renard dans la neige");
    const card = screen.getByText("un renard dans la neige").closest("article") as HTMLElement;
    fireEvent.click(within(card).getByRole("button", { name: "Ouvrir" }));
    const detail = await screen.findByRole("dialog", { name: "Détail de l'image" });
    fireEvent.click(within(detail).getByRole("button", { name: "Décliner pour…" }));
    const dialog = await screen.findByRole("dialog", {
      name: "Décliner l'image sur plusieurs réseaux",
    });
    fireEvent.click(within(dialog).getByRole("checkbox", { name: /Post carré/ }));
    fireEvent.click(within(dialog).getByRole("checkbox", { name: /Bannière/ }));
    expect(
      (within(dialog).getByLabelText("Stratégie Instagram Post carré") as HTMLSelectElement).value,
    ).toBe("derive");
    expect(
      (within(dialog).getByLabelText("Stratégie YouTube Bannière") as HTMLSelectElement).value,
    ).toBe("regenerate");
    fireEvent.click(within(dialog).getByRole("button", { name: "Lancer la déclinaison" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("images_decline", {
        sourceImageId: "img-1",
        prompt: "un renard dans la neige",
        items: [
          { presetId: "instagram-post", strategy: "derive", anchor: "center" },
          { presetId: "youtube-banner", strategy: "regenerate", anchor: "center" },
        ],
        chatProviderId: "ollama-local",
        chatModel: "test-model",
      }),
    );
    const jobsSection = await screen.findByRole("region", { name: "Déclinaisons en cours" });
    expect(within(jobsSection).getByText("0/2 terminé(s)")).toBeTruthy();
    expect(within(jobsSection).getByText(/Instagram · Post carré · 1080×1080/)).toBeTruthy();
    fireEvent.click(within(jobsSection).getByRole("button", { name: "Annuler la déclinaison" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("images_job_cancel", { jobId: "job-1" }),
    );
  });
});
