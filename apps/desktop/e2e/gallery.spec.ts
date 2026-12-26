import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const TINY_PNG =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

interface GalleryCall {
  cmd: string;
  args: Record<string, unknown>;
}

async function installGalleryMock(page: Page) {
  await page.addInitScript(
    ({ tinyPng }) => {
      const calls: GalleryCall[] = [];
      const callbacks = new Map<number, (...args: unknown[]) => void>();
      const listeners = new Map<string, number[]>();
      let callbackId = 1;
      let listenerId = 1;
      let imageCounter = 1;
      let jobCounter = 1;
      const presetDims: Record<string, [number, number]> = {
        "instagram-post": [1080, 1080],
        "instagram-story": [1080, 1920],
        "youtube-banner": [2560, 1440],
        "youtube-thumbnail": [1280, 720],
        "x-post": [1600, 900],
      };
      const platformFor = (presetId: string) => {
        if (presetId.startsWith("instagram")) return "instagram";
        if (presetId.startsWith("youtube")) return "youtube";
        if (presetId.startsWith("x-")) return "x";
        return "generic";
      };
      const images: Array<Record<string, unknown>> = [
        {
          id: "img-source",
          path: "/home/e2e/un-renard.png",
          prompt: "Un renard dans la neige",
          provider: "openrouter",
          model: "google/gemini-nano-banana-3",
          width: 1080,
          height: 1080,
          bytes: 120_000,
          favorite: false,
          createdAt: Date.now() - 10_000,
          presetId: "instagram-post",
          platform: "instagram",
          promptUsed: null,
          sourceImageId: null,
          groupId: null,
        },
      ];
      let jobs: Array<Record<string, unknown>> = [];
      const imageSettings: Record<string, string> = {
        "images.provider": "openrouter",
        "images.providerId": "openrouter",
        "images.model": "google/gemini-nano-banana-3",
        "images.baseUrl": "",
        "images.cloudEnabled": "true",
      };

      const invoke = async (cmd: string, args: Record<string, unknown> = {}) => {
        calls.push({ cmd, args });
        if (cmd === "plugin:event|listen") {
          const id = listenerId++;
          const event = String(args.event);
          listeners.set(event, [...(listeners.get(event) ?? []), id]);
          return id;
        }
        if (cmd === "plugin:event|unlisten") return null;
        if (cmd === "plugin:dialog|save") {
          const options = (args.options ?? {}) as { defaultPath?: string };
          return `/home/e2e/${options.defaultPath ?? "export.bin"}`;
        }
        if (cmd === "get_settings") return imageSettings;
        if (cmd === "set_setting") {
          imageSettings[String(args.key)] = String(args.value);
          return null;
        }
        if (cmd === "list_providers") {
          return [
            {
              provider: {
                id: "openrouter",
                name: "OpenRouter",
                protocol: "openai",
                baseUrl: "https://openrouter.ai/api/v1",
                enabled: true,
                isBuiltin: true,
                createdAt: 1,
                updatedAt: 1,
              },
              hasKey: true,
              keyHint: "sk-…",
              local: false,
            },
          ];
        }
        if (cmd === "images_models") {
          const provider = String(args.provider ?? "openrouter");
          return {
            provider,
            models:
              provider === "openrouter"
                ? [
                    { id: "google/gemini-nano-banana-3", name: "Nano Banana 3" },
                    { id: "bytedance-seed/seedream-5-0-flash", name: "Seedream 5 Flash" },
                  ]
                : [{ id: "sd_xl_base_1.0.safetensors", name: "SDXL Base 1.0" }],
            error: null,
            defaultModel: "",
          };
        }
        if (cmd === "check_update") return { available: false };
        if (cmd === "ollama_models") return { available: false, models: [], error: null };
        if (cmd === "voice_status" || cmd === "voice_conversation_status") return null;
        if (cmd === "cost_report" || cmd === "hardware_info") return null;
        if (cmd === "images_list") return [...images];
        if (cmd === "images_providers") {
          return Array.from(new Set(images.map((image) => String(image.provider))));
        }
        if (cmd === "images_jobs_list") return jobs;
        if (cmd === "images_generate") {
          const presetId = (args.presetId as string | null) ?? null;
          const dims = presetId
            ? (presetDims[presetId] ?? [
                Number(args.customWidth ?? 1024),
                Number(args.customHeight ?? 1024),
              ])
            : [Number(args.size ?? 1024), Number(args.size ?? 1024)];
          const createdAt = Date.now();
          const index = imageCounter++;
          const image = {
            id: `img-gen-${index}`,
            path: `/home/e2e/gen-${index}.png`,
            prompt: String(args.prompt ?? ""),
            provider: "openrouter",
            model: "mock-image-model",
            width: dims[0],
            height: dims[1],
            bytes: 100_000,
            favorite: false,
            createdAt,
            presetId,
            platform: presetId ? platformFor(presetId) : null,
            promptUsed: String(args.promptUsed ?? args.prompt ?? ""),
            sourceImageId: null,
            groupId: null,
          };
          images.unshift(image);
          return image;
        }
        if (cmd === "images_enhance_prompt")
          return `${String(args.prompt ?? "")} — adapté au réseau`;
        if (cmd === "images_decline") {
          const id = `job-${jobCounter++}`;
          const createdAt = Date.now();
          const items = ((args.items ?? []) as Array<Record<string, string>>).map(
            (item, position) => {
              const presetId = String(item.presetId);
              const dims = presetDims[presetId] ?? [1080, 1080];
              const index = imageCounter++;
              const image = {
                id: `img-decline-${index}`,
                path: `/home/e2e/decline-${index}.png`,
                prompt: String(args.prompt ?? ""),
                provider: "openrouter",
                model: "mock-image-model",
                width: dims[0],
                height: dims[1],
                bytes: 100_000,
                favorite: false,
                createdAt: createdAt + position,
                presetId,
                platform: platformFor(presetId),
                promptUsed: String(args.prompt ?? ""),
                sourceImageId: (args.sourceImageId as string | null) ?? null,
                groupId: id,
              };
              images.unshift(image);
              return {
                id: `${id}-item-${position}`,
                jobId: id,
                presetId,
                platform: platformFor(presetId),
                strategy: String(item.strategy ?? "derive"),
                width: dims[0],
                height: dims[1],
                anchor: String(item.anchor ?? "center"),
                promptUsed: String(args.prompt ?? ""),
                status: "done",
                imageId: image.id,
                error: null,
                position,
                createdAt,
                updatedAt: createdAt,
                finishedAt: createdAt,
              };
            },
          );
          const job = {
            id,
            kind: "derivation",
            status: "done",
            sourceImageId: (args.sourceImageId as string | null) ?? null,
            prompt: String(args.prompt ?? ""),
            groupId: id,
            total: items.length,
            completed: items.length,
            error: null,
            chatProviderId: (args.chatProviderId as string | null) ?? null,
            chatModel: (args.chatModel as string | null) ?? null,
            createdAt,
            updatedAt: createdAt,
            finishedAt: createdAt,
          };
          jobs = [{ job, items }, ...jobs];
          return { job, items };
        }
        if (cmd === "images_job_cancel") return null;
        if (cmd === "images_export" || cmd === "images_export_zip") {
          return String(args.path ?? "");
        }
        if (cmd === "images_delete" || cmd === "images_favorite" || cmd === "images_open") {
          return null;
        }
        if (
          cmd.startsWith("list_") ||
          cmd.endsWith("_list") ||
          cmd === "detect_agents" ||
          cmd === "bot_stats_list" ||
          cmd === "tools_catalog" ||
          cmd === "prompts_list" ||
          cmd === "automations_list"
        ) {
          return [];
        }
        if (cmd === "get_working_dir" || cmd === "browser_current_url") return null;
        return null;
      };

      (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
        invoke,
        convertFileSrc: () => tinyPng,
        transformCallback: (callback: (...args: unknown[]) => void) => {
          const id = callbackId++;
          callbacks.set(id, callback);
          return id;
        },
        unregisterCallback: (id: number) => callbacks.delete(id),
        metadata: {
          currentWindow: { label: "main" },
          currentWebview: { label: "main" },
        },
      };
      (window as unknown as Record<string, unknown>).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
        unregisterListener: (_event: string, id: number) => {
          for (const [event, ids] of listeners) {
            listeners.set(
              event,
              ids.filter((entry) => entry !== id),
            );
          }
        },
      };
      (globalThis as unknown as Record<string, unknown>).isTauri = true;
      (window as unknown as Record<string, unknown>).__glmGalleryE2E = { calls };
    },
    { tinyPng: TINY_PNG },
  );
}

async function callsFor(page: Page, cmd: string): Promise<GalleryCall[]> {
  return page.evaluate((name) => {
    const hook = (window as unknown as { __glmGalleryE2E?: { calls: GalleryCall[] } })
      .__glmGalleryE2E;
    return (hook?.calls ?? []).filter((call) => call.cmd === name);
  }, cmd);
}

test("galerie — preset, génération mockée, déclinaison 2 presets et exports", async ({ page }) => {
  await installGalleryMock(page);
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  const galleryNav = page.locator(".sidebar-nav").getByRole("button", { name: "Galerie" });
  await galleryNav.scrollIntoViewIfNeeded();
  await galleryNav.click();
  const gallery = page.frameLocator("iframe.plugin-sandbox-frame");
  await expect(gallery.locator(".gallery-view")).toBeVisible();
  await expect(gallery.getByText("Un renard dans la neige")).toBeVisible();

  // Choix du provider et du modèle de génération directement dans la Galerie.
  const generationProvider = gallery.getByLabel("Provider de génération");
  const generationModel = gallery.getByLabel("Modèle / checkpoint");
  await expect(generationProvider).toHaveValue("openrouter");
  await expect(generationModel).toHaveValue("google/gemini-nano-banana-3");
  await expect(
    generationModel.locator('option[value="bytedance-seed/seedream-5-0-flash"]'),
  ).toHaveCount(1);
  await generationModel.selectOption("bytedance-seed/seedream-5-0-flash");
  await expect(generationModel).toHaveValue("bytedance-seed/seedream-5-0-flash");
  await expect
    .poll(async () =>
      (await callsFor(page, "set_setting")).some(
        (call) =>
          call.args.key === "images.model" &&
          call.args.value === "bytedance-seed/seedream-5-0-flash",
      ),
    )
    .toBe(true);

  // Sélection d'un preset réseau et génération avec provider mocké.
  await gallery.getByRole("button", { name: /Choisir un format/ }).click();
  await gallery.getByRole("button", { name: /Miniature/ }).click();
  await gallery.getByLabel("Prompt de génération").fill("Une affiche de randonnée");
  await gallery.getByRole("button", { name: /Générer/ }).click();
  await expect(gallery.getByText("Une affiche de randonnée")).toBeVisible();
  const generateCalls = await callsFor(page, "images_generate");
  expect(generateCalls).toHaveLength(1);
  expect(generateCalls[0].args).toMatchObject({
    prompt: "Une affiche de randonnée",
    presetId: "youtube-thumbnail",
    anchor: "center",
  });
  await expect(
    gallery.locator(".gallery-card").filter({ hasText: "Une affiche de randonnée" }),
  ).toContainText("1280 × 720");

  // Déclinaison sur 2 presets depuis l'image source.
  await gallery.getByRole("button", { name: "Décliner pour…" }).click();
  const dialog = gallery.getByRole("dialog", { name: "Décliner l'image sur plusieurs réseaux" });
  await expect(dialog).toBeVisible();
  await dialog.getByLabel("Image source").selectOption("img-source");
  await dialog.getByRole("checkbox", { name: /Post carré/ }).check();
  await dialog.getByRole("checkbox", { name: /Bannière/ }).check();
  await dialog.getByRole("button", { name: "Lancer la déclinaison" }).click();
  const jobSection = gallery.getByRole("region", { name: "Déclinaisons en cours" });
  await expect(jobSection).toBeVisible();
  await expect(jobSection.getByText("2/2 terminé(s)")).toBeVisible();
  const declineCalls = await callsFor(page, "images_decline");
  expect(declineCalls).toHaveLength(1);
  expect(declineCalls[0].args).toMatchObject({
    sourceImageId: "img-source",
    prompt: "Un renard dans la neige",
  });
  expect(declineCalls[0].args.items).toEqual([
    { presetId: "instagram-post", strategy: "derive", anchor: "center" },
    { presetId: "youtube-banner", strategy: "regenerate", anchor: "center" },
  ]);
  await expect(gallery.locator(".gallery-group-meta")).toHaveCount(2);

  // Export unitaire PNG via le dialogue de sauvegarde mocké.
  const generatedCard = gallery
    .locator(".gallery-card")
    .filter({ hasText: "Une affiche de randonnée" });
  await generatedCard.getByRole("button", { name: "Exporter" }).click();
  await expect.poll(async () => (await callsFor(page, "images_export")).length).toBeGreaterThan(0);
  const exportCalls = await callsFor(page, "images_export");
  expect(exportCalls[0].args).toMatchObject({
    format: "png",
    quality: 90,
    guides: false,
  });
  const saveCalls = await callsFor(page, "plugin:dialog|save");
  expect(
    saveCalls.some(
      (call) =>
        (call.args.options as { defaultPath?: string } | undefined)?.defaultPath ===
        "youtube-youtube-thumbnail-une-affiche-de-randonnee.png",
    ),
  ).toBe(true);

  // Export ZIP de toute la déclinaison.
  await jobSection.getByRole("button", { name: "Exporter la déclinaison (ZIP)" }).click();
  await expect
    .poll(async () => (await callsFor(page, "images_export_zip")).length)
    .toBeGreaterThan(0);
  const zipCalls = await callsFor(page, "images_export_zip");
  expect(zipCalls[0].args).toMatchObject({
    groupId: "job-1",
    format: "png",
    quality: 90,
    guides: false,
  });

  // Axe-core : 0 violation critique/sérieuse sur la galerie remplie et la modale.
  const auditGallery = async () => {
    const results = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
      .analyze();
    return results.violations
      .filter((violation) => violation.impact === "critical" || violation.impact === "serious")
      .map((violation) => ({
        id: violation.id,
        nodes: violation.nodes.map((node) => node.target.join(" ")),
      }));
  };
  expect(await auditGallery()).toEqual([]);
  // Réouverture de la modale après les exports (clic DOM direct : le cadre
  // sandboxé a défilé, Playwright peut viser hors du bouton dans l'iframe).
  await gallery
    .getByRole("button", { name: "Décliner pour…" })
    .evaluate((el) => (el as HTMLElement).click());
  await expect(dialog).toBeVisible();
  expect(await auditGallery()).toEqual([]);
});
