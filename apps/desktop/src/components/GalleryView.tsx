import "../styles/gallery.css";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { FormEvent } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Ban,
  Download,
  Image as ImageIcon,
  Layers,
  MessageSquare,
  RefreshCw,
  Sparkles,
  Star,
  Trash2,
  X,
} from "lucide-react";
import type { GalleryImage, ImageJobPayload } from "@glm/shared";
import { IPC_EVENTS } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { errorMessage, inTauri } from "../lib/tauri";
import { VIRTUALIZE_THRESHOLD, useScrollMargin } from "../lib/virtualList";
import {
  IMAGE_PROVIDERS,
  exportFileName,
  exportSlug,
  filterGallery,
  formatImageBytes,
  formatImageDate,
} from "../lib/images";
import { useImageGenerationConfig } from "../hooks/useImageGenerationConfig";
import { requireSocialPreset, resolvePresetDimensions } from "../lib/socialPresets";
import { useGalleryStore } from "../store/gallery";
import { isActiveJob, useImageJobStore } from "../store/imageJobs";
import { SocialPresetPicker } from "./SocialPresetPicker";
import { DeclineDialog } from "./DeclineDialog";
import { socialPresetById } from "../lib/socialPresets";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

const PROVIDER_FILTERS = [
  "all",
  "comfyui",
  "a1111",
  "openai",
  "gemini",
  "openrouter",
  "imported",
] as const;

export function GalleryView() {
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const attachFile = useChatStore((state) => state.attachFile);
  const t = useCallback(
    (key: MessageKey, vars?: Record<string, string | number>) => translate(locale, key, vars),
    [locale],
  );

  const [images, setImages] = useState<GalleryImage[]>([]);
  const [providers, setProviders] = useState<string[]>([]);
  const [filter, setFilter] = useState<string>("all");
  const [loading, setLoading] = useState(true);
  const [generating, setGenerating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [prompt, setPrompt] = useState("");
  const selectedPresetId = useGalleryStore((state) => state.selectedPresetId);
  const customWidth = useGalleryStore((state) => state.customWidth);
  const customHeight = useGalleryStore((state) => state.customHeight);
  const anchor = useGalleryStore((state) => state.anchor);
  const enrichPrompt = useGalleryStore((state) => state.enrichPrompt);
  const setAnchor = useGalleryStore((state) => state.setAnchor);
  const setEnrichPrompt = useGalleryStore((state) => state.setEnrichPrompt);
  const showGuides = useGalleryStore((state) => state.showGuides);
  const exportFormat = useGalleryStore((state) => state.exportFormat);
  const exportQuality = useGalleryStore((state) => state.exportQuality);
  const setShowGuides = useGalleryStore((state) => state.setShowGuides);
  const setExportFormat = useGalleryStore((state) => state.setExportFormat);
  const setExportQuality = useGalleryStore((state) => state.setExportQuality);
  const clearDecline = useGalleryStore((state) => state.clearDecline);
  const jobs = useImageJobStore((state) => state.jobs);
  const setJobs = useImageJobStore((state) => state.setJobs);
  const upsertJob = useImageJobStore((state) => state.upsertJob);
  const cancelJob = useImageJobStore((state) => state.cancelJob);
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const {
    config: imageConfig,
    loaded: imageConfigLoaded,
    models: imageModels,
    modelsLoading: imageModelsLoading,
    modelsError: imageModelsError,
    configError: imageConfigError,
    cloudProviders,
    providerInfo: imageProviderInfo,
    changeProvider,
    changeModel,
    changeCloudProvider,
    setCloudEnabled,
    refreshModels,
    waitForWrites,
  } = useImageGenerationConfig();
  const selectedPreset = requireSocialPreset(selectedPresetId);
  const presetDimensions = resolvePresetDimensions(selectedPresetId, customWidth, customHeight);
  const [pendingDelete, setPendingDelete] = useState<GalleryImage | null>(null);
  const [detailImage, setDetailImage] = useState<GalleryImage | null>(null);
  const [declineOpen, setDeclineOpen] = useState(false);
  const [declineSource, setDeclineSource] = useState<GalleryImage | null>(null);
  const [brokenImages, setBrokenImages] = useState<Record<string, boolean>>({});

  const refresh = useCallback(async () => {
    if (!inTauri()) {
      setLoading(false);
      return;
    }
    try {
      const [list, providerList, jobList] = await Promise.all([
        invoke<GalleryImage[]>("images_list", { provider: null }),
        invoke<string[]>("images_providers"),
        invoke<ImageJobPayload[]>("images_jobs_list").catch(() => []),
      ]);
      setImages(list);
      setProviders(providerList);
      if (Array.isArray(jobList)) setJobs(jobList);
      setError(null);
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setLoading(false);
    }
  }, [setJobs]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 5000);
    return () => window.clearTimeout(timer);
  }, [notice]);

  useEffect(() => {
    if (!inTauri()) return;
    const listener = listen<GalleryImage>(IPC_EVENTS.imagesGenerated, () => {
      void refresh();
    });
    const jobListener = listen<ImageJobPayload>(IPC_EVENTS.imagesJob, (event) => {
      if (event.payload?.job) upsertJob(event.payload);
      if (event.payload?.items?.some((item) => item.status === "done")) {
        void refresh();
      }
    });
    return () => {
      void listener.then((unlisten) => unlisten());
      void jobListener.then((unlisten) => unlisten());
    };
  }, [refresh, upsertJob]);

  const visible = useMemo(() => filterGallery(images, filter), [images, filter]);
  const filterProviders = useMemo(() => {
    const known = PROVIDER_FILTERS.filter((entry) => entry !== "all").filter(
      (entry) => entry !== "imported" || providers.includes("imported"),
    );
    const extras = providers.filter((entry) => !(known as readonly string[]).includes(entry));
    return ["all", ...known, ...extras];
  }, [providers]);
  const galleryModelOptions = useMemo(() => {
    const options = imageModels.map((model) => ({
      id: model.id,
      label: model.name && model.name !== model.id ? `${model.name} — ${model.id}` : model.id,
    }));
    if (imageConfig.model && !options.some((option) => option.id === imageConfig.model)) {
      options.unshift({ id: imageConfig.model, label: imageConfig.model });
    }
    return options;
  }, [imageModels, imageConfig.model]);
  const cloudProviderOptions = useMemo(() => {
    const options = cloudProviders.map((entry) => ({
      id: entry.provider.id,
      label: `${entry.provider.name}${entry.hasKey ? "" : " (clé absente)"}`,
    }));
    if (imageConfig.providerId && !options.some((option) => option.id === imageConfig.providerId)) {
      options.unshift({ id: imageConfig.providerId, label: imageConfig.providerId });
    }
    return options;
  }, [cloudProviders, imageConfig.providerId]);
  const displayError = error ?? imageConfigError;

  // Si le dernier provider filtré disparaît, on revient à « Tous ».
  useEffect(() => {
    if (filter !== "all" && !providers.includes(filter)) setFilter("all");
  }, [filter, providers]);

  async function generate(event: FormEvent) {
    event.preventDefault();
    if (!prompt.trim() || generating) return;
    setGenerating(true);
    setError(null);
    setNotice(t("images.generating"));
    try {
      if (!(await waitForWrites())) return;
      let promptUsed = prompt.trim();
      if (enrichPrompt) {
        promptUsed = await invoke<string>("images_enhance_prompt", {
          prompt: promptUsed,
          presetId: selectedPresetId,
          customWidth,
          customHeight,
          providerId: selectedProviderId ?? "ollama-local",
          model: selectedModel ?? "",
        });
      }
      const image = await invoke<GalleryImage>("images_generate", {
        prompt: prompt.trim(),
        promptUsed,
        presetId: selectedPresetId,
        customWidth,
        customHeight,
        anchor,
        size: presetDimensions.width,
      });
      setNotice(t("images.generated", { path: image.path }));
      setPrompt("");
      await refresh();
    } catch (generateError) {
      setError(errorMessage(generateError));
      setNotice(null);
    } finally {
      setGenerating(false);
    }
  }

  async function sendToChat(image: GalleryImage) {
    try {
      const attachment = await attachFile(image.path);
      if (!attachment) return;
      setNotice(t("images.sentToChat"));
      setView("chat");
    } catch (attachError) {
      setError(errorMessage(attachError));
    }
  }

  async function exportImage(image: GalleryImage, guides = false) {
    try {
      const fileName = exportFileName(image, exportFormat, guides);
      const extension = exportFormat === "jpeg" ? "jpg" : "png";
      const target = await save({
        title: guides ? t("images.exportWithGuides") : t("images.exportDialog"),
        defaultPath: fileName,
        filters: [
          {
            name: exportFormat === "jpeg" ? "JPEG" : "PNG",
            extensions: [extension],
          },
        ],
      });
      if (!target) return;
      const path = await invoke<string>("images_export", {
        imageId: image.id,
        path: target,
        format: exportFormat,
        quality: exportQuality,
        guides,
      });
      setNotice(t("images.exported", { path }));
    } catch (exportError) {
      setError(errorMessage(exportError));
    }
  }

  async function exportDeclineZip(groupId: string, prompt: string) {
    try {
      const target = await save({
        title: t("images.exportZipDialog"),
        defaultPath: `declinaison-${exportSlug(prompt)}.zip`,
        filters: [{ name: "ZIP", extensions: ["zip"] }],
      });
      if (!target) return;
      const path = await invoke<string>("images_export_zip", {
        groupId,
        path: target,
        format: exportFormat,
        quality: exportQuality,
        guides: false,
      });
      setNotice(t("images.exportedZip", { path }));
    } catch (zipError) {
      setError(errorMessage(zipError));
    }
  }

  async function toggleFavorite(image: GalleryImage) {
    try {
      await invoke("images_favorite", {
        imageId: image.id,
        favorite: !image.favorite,
      });
      setImages((current) =>
        current.map((entry) =>
          entry.id === image.id ? { ...entry, favorite: !entry.favorite } : entry,
        ),
      );
    } catch (favoriteError) {
      setError(errorMessage(favoriteError));
    }
  }

  async function remove(image: GalleryImage) {
    try {
      await invoke("images_delete", { imageId: image.id });
      setNotice(t("images.deleted"));
      setImages((current) => current.filter((entry) => entry.id !== image.id));
      await refresh();
    } catch (deleteError) {
      setError(errorMessage(deleteError));
    }
  }

  async function openImage(image: GalleryImage) {
    setDetailImage(image);
  }

  function openDecline(source: GalleryImage | null) {
    setDeclineSource(source);
    setDetailImage(null);
    setDeclineOpen(true);
  }

  async function cancelDeclineJob(jobId: string) {
    try {
      cancelJob(jobId);
      await invoke("images_job_cancel", { jobId });
    } catch (cancelError) {
      setError(errorMessage(cancelError));
    }
  }

  async function openExternal(image: GalleryImage) {
    try {
      await invoke("images_open", { imageId: image.id });
    } catch (openError) {
      setError(errorMessage(openError));
    }
  }

  function shortSource(value: string): string {
    const trimmed = value.trim();
    return trimmed.length > 32 ? `${trimmed.slice(0, 29)}…` : trimmed;
  }

  function platformLabelFor(platform: string): string {
    return t(`social.platform.${platform}` as MessageKey) ?? platform;
  }

  function presetLabelFor(presetId: string): string | null {
    const preset = socialPresetById(presetId);
    return preset ? t(preset.label_key as MessageKey) : null;
  }

  function providerLabel(provider: string): string {
    const known = ["comfyui", "a1111", "openai", "gemini", "openrouter", "imported"];
    return known.includes(provider) ? t(`images.provider.${provider}` as MessageKey) : provider;
  }

  const scrollRef = useRef<HTMLDivElement>(null);
  const gridRef = useRef<HTMLElement>(null);
  const [columns, setColumns] = useState(3);
  const virtualizeImages = visible.length > VIRTUALIZE_THRESHOLD;

  useEffect(() => {
    if (!virtualizeImages) return;
    function updateColumns() {
      const node = gridRef.current;
      if (!node) return;
      const width = node.clientWidth || 960;
      setColumns(Math.max(1, Math.floor((width + 16) / (240 + 16))));
    }
    updateColumns();
    const observer =
      typeof ResizeObserver !== "undefined" ? new ResizeObserver(updateColumns) : null;
    if (gridRef.current) observer?.observe(gridRef.current);
    window.addEventListener("resize", updateColumns);
    return () => {
      observer?.disconnect();
      window.removeEventListener("resize", updateColumns);
    };
  }, [virtualizeImages]);

  const virtualRows = useMemo(() => {
    const rows: GalleryImage[][] = [];
    for (let index = 0; index < visible.length; index += columns) {
      rows.push(visible.slice(index, index + columns));
    }
    return rows;
  }, [visible, columns]);

  const scrollMargin = useScrollMargin(
    scrollRef,
    gridRef,
    virtualizeImages,
    `${visible.length}:${columns}`,
  );
  const gridVirtualizer = useVirtualizer({
    enabled: virtualizeImages,
    count: virtualRows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 330,
    overscan: 4,
    scrollMargin,
    getItemKey: (index) => virtualRows[index]?.map((entry) => entry.id).join("|") ?? index,
    initialRect: { width: 1200, height: 720 },
  });

  function renderGalleryCard(image: GalleryImage) {
    return (
      <article className="gallery-card" key={image.id}>
        <div className="gallery-thumb">
          {brokenImages[image.id] ? (
            <span className="gallery-thumb-missing" aria-hidden="true">
              <ImageIcon size={24} strokeWidth={1.3} />
            </span>
          ) : (
            <img
              src={convertFileSrc(image.path)}
              alt={image.prompt || t("images.noPrompt")}
              loading="lazy"
              onError={() =>
                setBrokenImages((current) => ({
                  ...current,
                  [image.id]: true,
                }))
              }
            />
          )}
          {image.favorite && (
            <span className="gallery-favorite-badge" aria-hidden="true">
              <Star size={12} strokeWidth={2} />
            </span>
          )}
        </div>
        <div className="gallery-card-body">
          <p className="gallery-prompt" title={image.prompt}>
            {image.prompt || t("images.noPrompt")}
          </p>
          <div className="gallery-meta">
            <span className={`gallery-provider is-${image.provider}`}>
              {providerLabel(image.provider)}
            </span>
            <span>{t("images.dimensions", { width: image.width, height: image.height })}</span>
            <span>{formatImageBytes(image.bytes)}</span>
            <span>{formatImageDate(image.createdAt, locale)}</span>
          </div>
          {image.platform && (
            <div className="gallery-social-meta">
              <span className={`gallery-provider is-${image.platform}`}>
                {platformLabelFor(image.platform)}
              </span>
              {image.presetId && (
                <span className="gallery-model">
                  {presetLabelFor(image.presetId) ?? image.presetId}
                </span>
              )}
            </div>
          )}
          {image.groupId && (
            <div className="gallery-group-meta">
              <Layers size={11} strokeWidth={1.6} aria-hidden="true" />
              <span>{t("images.declineGroup")}</span>
              {(() => {
                const source = image.sourceImageId
                  ? images.find((entry) => entry.id === image.sourceImageId)
                  : null;
                if (!source) return null;
                const label = shortSource(source.prompt || t("images.noPrompt"));
                return (
                  <span className="gallery-group-source" title={source.prompt}>
                    {t("images.declineSourceCommon", { prompt: label })}
                  </span>
                );
              })()}
            </div>
          )}
          {image.model && (
            <span className="gallery-model" title={image.model}>
              {t("images.model", { model: image.model })}
            </span>
          )}
        </div>
        <div className="gallery-actions">
          <button
            type="button"
            className="icon-button"
            onClick={() => void sendToChat(image)}
            title={t("images.sendToChat")}
            aria-label={t("images.sendToChat")}
          >
            <MessageSquare size={15} strokeWidth={1.5} />
          </button>
          <button
            type="button"
            className="icon-button"
            onClick={() => void exportImage(image)}
            title={t("images.export")}
            aria-label={t("images.export")}
          >
            <Download size={15} strokeWidth={1.5} />
          </button>
          <button
            type="button"
            className={`icon-button ${image.favorite ? "is-favorite" : ""}`}
            onClick={() => void toggleFavorite(image)}
            title={t(image.favorite ? "images.unfavorite" : "images.favorite")}
            aria-label={t(image.favorite ? "images.unfavorite" : "images.favorite")}
          >
            <Star size={15} strokeWidth={1.5} />
          </button>
          <button
            type="button"
            className="icon-button"
            onClick={() => void openImage(image)}
            title={t("images.open")}
            aria-label={t("images.open")}
          >
            <ImageIcon size={15} strokeWidth={1.5} />
          </button>
          <button
            type="button"
            className="icon-button gallery-delete"
            onClick={() => setPendingDelete(image)}
            title={t("images.delete")}
            aria-label={t("images.delete")}
          >
            <Trash2 size={15} strokeWidth={1.5} />
          </button>
        </div>
      </article>
    );
  }

  return (
    <div className="gallery-view" ref={scrollRef}>
      <div className="gallery-column">
        <header className="gallery-header">
          <div>
            <h2 className="gallery-title">
              <span className="gallery-title-icon" aria-hidden="true">
                <ImageIcon size={19} strokeWidth={1.6} />
              </span>
              {t("images.title")}
              <span className="gallery-count-badge">{images.length}</span>
            </h2>
            <p className="gallery-subtitle">{t("images.subtitle")}</p>
          </div>
          <div className="gallery-header-actions">
            <label className="gallery-filter">
              <span>{t("images.filterProvider")}</span>
              <select
                value={filter}
                onChange={(event) => setFilter(event.target.value)}
                aria-label={t("images.filterProvider")}
              >
                {filterProviders.map((entry) => (
                  <option key={entry} value={entry}>
                    {entry === "all" ? t("images.filter.all") : providerLabel(entry)}
                  </option>
                ))}
              </select>
            </label>
            <button
              type="button"
              className="cta-button cta-ghost gallery-refresh-button"
              onClick={() => void refresh()}
              disabled={loading}
            >
              <RefreshCw
                size={14}
                strokeWidth={1.7}
                className={loading ? "is-spinning" : undefined}
              />
              {t("images.refresh")}
            </button>
          </div>
        </header>

        {displayError && (
          <p className="gallery-error" role="alert">
            <AlertTriangle size={15} strokeWidth={1.7} />
            {displayError}
          </p>
        )}
        {notice && (
          <p className="gallery-notice" role="status">
            {notice}
          </p>
        )}

        <section className="gallery-studio" aria-label={t("images.studioLabel")}>
          <form className="gallery-studio-form" onSubmit={(event) => void generate(event)}>
            <div className="gallery-prompt-row">
              <div className="gallery-prompt-field">
                <Sparkles size={17} strokeWidth={1.6} aria-hidden="true" />
                <input
                  value={prompt}
                  onChange={(event) => setPrompt(event.target.value)}
                  placeholder={t("images.prompt")}
                  aria-label={t("images.promptLabel")}
                  disabled={generating}
                />
              </div>
              <button
                type="submit"
                className="gallery-generate-button"
                disabled={generating || !prompt.trim()}
              >
                <Sparkles size={15} strokeWidth={1.8} />
                {t("images.generate")}
              </button>
              <button
                type="button"
                className="cta-button cta-ghost gallery-secondary-button"
                onClick={() => openDecline(null)}
                disabled={generating}
              >
                <Layers size={15} strokeWidth={1.6} />
                {t("images.declineFor")}
              </button>
            </div>

            <div className="gallery-studio-controls">
              <div className="gallery-control gallery-control--format">
                <span className="gallery-control-label">{t("images.preset")}</span>
                <SocialPresetPicker t={t} disabled={generating} />
              </div>
              <div className="gallery-control gallery-control--provider">
                <label className="gallery-control-label" htmlFor="gallery-image-provider">
                  {t("settings.images.provider")}
                </label>
                <select
                  id="gallery-image-provider"
                  className="gallery-select"
                  value={imageConfig.provider}
                  onChange={(event) => changeProvider(event.target.value)}
                  disabled={generating || !imageConfigLoaded}
                >
                  {IMAGE_PROVIDERS.map((provider) => (
                    <option key={provider.id} value={provider.id}>
                      {t(`images.provider.${provider.id}` as MessageKey)}
                    </option>
                  ))}
                </select>
              </div>
              <div className="gallery-control gallery-control--model">
                <label className="gallery-control-label" htmlFor="gallery-image-model">
                  {t("settings.images.model")}
                </label>
                <div className="gallery-model-field">
                  <select
                    id="gallery-image-model"
                    className="gallery-select"
                    value={imageConfig.model}
                    onChange={(event) => changeModel(event.target.value)}
                    disabled={generating || !imageConfigLoaded || galleryModelOptions.length === 0}
                  >
                    {galleryModelOptions.map((option) => (
                      <option key={option.id} value={option.id}>
                        {option.label}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    className="icon-button gallery-model-refresh"
                    onClick={() => void refreshModels()}
                    disabled={imageModelsLoading}
                    title={t("settings.images.modelsRefresh")}
                    aria-label={t("settings.images.modelsRefresh")}
                  >
                    <RefreshCw
                      size={14}
                      strokeWidth={1.7}
                      className={imageModelsLoading ? "is-spinning" : undefined}
                    />
                  </button>
                </div>
                <span
                  className={`gallery-control-status ${imageModelsError ? "is-error" : ""}`}
                  role="status"
                >
                  {!imageConfigLoaded || imageModelsLoading
                    ? t("settings.images.modelsLoading")
                    : imageModelsError
                      ? t("settings.images.modelsError", { error: imageModelsError })
                      : imageModels.length > 0
                        ? t("settings.images.modelsFound", { count: imageModels.length })
                        : t("images.noModels")}
                </span>
              </div>
              {imageProviderInfo.cloud && (
                <div className="gallery-control gallery-control--cloud">
                  <label className="gallery-control-label" htmlFor="gallery-cloud-provider">
                    {t("images.cloudProvider")}
                  </label>
                  <select
                    id="gallery-cloud-provider"
                    className="gallery-select"
                    value={imageConfig.providerId}
                    onChange={(event) => changeCloudProvider(event.target.value)}
                    disabled={generating || !imageConfigLoaded}
                  >
                    {!cloudProviderOptions.some(
                      (option) => option.id === imageConfig.providerId,
                    ) && <option value="">—</option>}
                    {cloudProviderOptions.map((option) => (
                      <option key={option.id} value={option.id}>
                        {option.label}
                      </option>
                    ))}
                  </select>
                </div>
              )}
            </div>

            {imageProviderInfo.cloud && !imageConfig.cloudEnabled && (
              <p className="gallery-cloud-warning" role="status">
                <AlertTriangle size={14} strokeWidth={1.7} aria-hidden="true" />
                {t("images.cloudDisabledWarning")}
              </p>
            )}

            <div className="gallery-studio-footer">
              <div className="gallery-format-summary">
                <div
                  className="gallery-preset-frame"
                  style={{ aspectRatio: `${presetDimensions.width} / ${presetDimensions.height}` }}
                  aria-label={t("images.presetPreview", {
                    width: presetDimensions.width,
                    height: presetDimensions.height,
                  })}
                  role="img"
                >
                  <span>{selectedPreset.ratio}</span>
                  {showGuides && selectedPreset.safe_area && (
                    <span
                      className="gallery-safe-guide gallery-safe-guide--preview"
                      aria-hidden="true"
                      style={{
                        left: `${(selectedPreset.safe_area.x / selectedPreset.width) * 100}%`,
                        top: `${(selectedPreset.safe_area.y / selectedPreset.height) * 100}%`,
                        width: `${(selectedPreset.safe_area.width / selectedPreset.width) * 100}%`,
                        height: `${(selectedPreset.safe_area.height / selectedPreset.height) * 100}%`,
                      }}
                    />
                  )}
                </div>
                <div className="gallery-format-text">
                  <strong>
                    {t(`social.platform.${selectedPreset.platform}` as MessageKey)} ·{" "}
                    {t(selectedPreset.label_key as MessageKey)}
                  </strong>
                  <span>
                    {presetDimensions.width}×{presetDimensions.height} · {selectedPreset.ratio} ·{" "}
                    {t(selectedPreset.usage_key as MessageKey)}
                  </span>
                </div>
              </div>

              <div className="gallery-studio-options">
                {imageProviderInfo.cloud && (
                  <label className="gallery-inline-check" title={t("settings.images.cloudHint")}>
                    <input
                      type="checkbox"
                      checked={imageConfig.cloudEnabled}
                      onChange={(event) => setCloudEnabled(event.target.checked)}
                      disabled={generating}
                    />
                    <span>{t("images.cloudAuthorized")}</span>
                  </label>
                )}
                <label className="gallery-inline-control" title={t("images.anchor")}>
                  <span>{t("images.anchor")}</span>
                  <select
                    value={anchor}
                    onChange={(event) => setAnchor(event.target.value as typeof anchor)}
                    disabled={generating}
                    aria-label={t("images.anchor")}
                  >
                    <option value="center">{t("images.anchor.center")}</option>
                    <option value="top">{t("images.anchor.top")}</option>
                    <option value="bottom">{t("images.anchor.bottom")}</option>
                  </select>
                </label>
                <label className="gallery-inline-check" title={t("images.adaptNetworkHint")}>
                  <input
                    type="checkbox"
                    checked={enrichPrompt}
                    onChange={(event) => setEnrichPrompt(event.target.checked)}
                    disabled={generating}
                  />
                  <span>{t("images.adaptNetwork")}</span>
                </label>
                <label className="gallery-inline-check" title={t("images.showGuides")}>
                  <input
                    type="checkbox"
                    checked={showGuides}
                    onChange={(event) => setShowGuides(event.target.checked)}
                    disabled={generating}
                  />
                  <span>{t("images.showGuides")}</span>
                </label>
                <label className="gallery-inline-control" title={t("images.exportFormat")}>
                  <span>{t("images.exportFormat")}</span>
                  <select
                    value={exportFormat}
                    onChange={(event) => setExportFormat(event.target.value as typeof exportFormat)}
                    aria-label={t("images.exportFormat")}
                  >
                    <option value="png">{t("images.exportFormat.png")}</option>
                    <option value="jpeg">{t("images.exportFormat.jpeg")}</option>
                  </select>
                </label>
                {exportFormat === "jpeg" && (
                  <label className="gallery-inline-control" title={t("images.exportQuality")}>
                    <span>{t("images.exportQuality")}</span>
                    <input
                      type="number"
                      min={10}
                      max={100}
                      value={exportQuality}
                      onChange={(event) => setExportQuality(Number(event.target.value))}
                      aria-label={t("images.exportQuality")}
                      className="gallery-quality-input"
                    />
                  </label>
                )}
              </div>
            </div>
          </form>
        </section>

        {jobs.length > 0 && (
          <section className="gallery-jobs" aria-label={t("images.jobsTitle")}>
            <h3 className="gallery-jobs-title">{t("images.jobsTitle")}</h3>
            {jobs.slice(0, 4).map((payload) => {
              const active = isActiveJob(payload);
              return (
                <div className="gallery-job" key={payload.job.id}>
                  <div className="gallery-job-head">
                    <strong title={payload.job.prompt}>
                      {shortSource(payload.job.prompt || t("images.noPrompt"))}
                    </strong>
                    <span className={`gallery-job-status is-${payload.job.status}`}>
                      {t(`images.jobStatus.${payload.job.status}` as MessageKey)}
                    </span>
                    <span className="gallery-job-progress">
                      {t("images.jobProgress", {
                        completed: payload.job.completed,
                        total: payload.job.total,
                      })}
                    </span>
                    {payload.items.some((item) => item.status === "done") && (
                      <button
                        type="button"
                        className="icon-button"
                        onClick={() =>
                          void exportDeclineZip(payload.job.groupId, payload.job.prompt)
                        }
                        title={t("images.exportZip")}
                        aria-label={t("images.exportZip")}
                      >
                        <Download size={14} strokeWidth={1.6} />
                      </button>
                    )}
                    {active && (
                      <button
                        type="button"
                        className="icon-button"
                        onClick={() => void cancelDeclineJob(payload.job.id)}
                        title={t("images.jobCancel")}
                        aria-label={t("images.jobCancel")}
                      >
                        <Ban size={14} strokeWidth={1.6} />
                      </button>
                    )}
                  </div>
                  <progress
                    max={Math.max(1, payload.job.total)}
                    value={payload.job.completed}
                    aria-label={t("images.jobsTitle")}
                  />
                  <ul className="gallery-job-items">
                    {payload.items.map((item) => {
                      const preset = socialPresetById(item.presetId);
                      const label = preset
                        ? t("images.jobItemLabel", {
                            platform: platformLabelFor(item.platform),
                            preset: presetLabelFor(item.presetId) ?? item.presetId,
                            width: item.width,
                            height: item.height,
                          })
                        : t("images.jobItemLabel", {
                            platform: platformLabelFor(item.platform),
                            preset: item.presetId,
                            width: item.width,
                            height: item.height,
                          });
                      return (
                        <li key={item.id} className={`is-${item.status}`}>
                          <span>{label}</span>
                          <span>
                            {t(`images.jobStatus.${item.status}` as MessageKey)}
                            {item.error ? ` — ${item.error}` : ""}
                          </span>
                        </li>
                      );
                    })}
                  </ul>
                </div>
              );
            })}
          </section>
        )}

        <section
          ref={gridRef}
          className={`gallery-grid ${virtualizeImages ? "gallery-grid--virtual" : ""}`}
          style={virtualizeImages ? { height: gridVirtualizer.getTotalSize() } : undefined}
          aria-label={t("images.title")}
        >
          {loading ? (
            <p className="gallery-empty">{t("images.loading")}</p>
          ) : visible.length === 0 ? (
            <div className="gallery-empty-state">
              <ImageIcon size={28} strokeWidth={1.3} />
              <p>{t("images.empty")}</p>
              <p className="gallery-empty-hint">{t("images.emptyHint")}</p>
            </div>
          ) : virtualizeImages ? (
            gridVirtualizer.getVirtualItems().map((item) => {
              const row = virtualRows[item.index];
              if (!row) return null;
              return (
                <div
                  key={item.key}
                  className="gallery-row"
                  data-index={item.index}
                  ref={gridVirtualizer.measureElement}
                  style={{
                    gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
                    transform: `translateY(${item.start - scrollMargin}px)`,
                  }}
                >
                  {row.map((image) => renderGalleryCard(image))}
                </div>
              );
            })
          ) : (
            visible.map((image) => renderGalleryCard(image))
          )}
        </section>
      </div>

      {detailImage && (
        <div
          className="modal-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={t("images.detailTitle")}
        >
          <div className="modal gallery-detail-modal">
            <header className="modal-header">
              <div className="modal-title">
                <span className="modal-icon">
                  <ImageIcon size={18} strokeWidth={1.5} />
                </span>
                <h2>{t("images.detailTitle")}</h2>
              </div>
              <button
                type="button"
                className="icon-button"
                onClick={() => setDetailImage(null)}
                aria-label={t("common.close")}
              >
                <X size={16} strokeWidth={1.6} />
              </button>
            </header>
            <div className="modal-body gallery-detail-body">
              <div className="gallery-detail-image-wrap">
                <img
                  src={convertFileSrc(detailImage.path)}
                  alt={detailImage.prompt || t("images.noPrompt")}
                  className="gallery-detail-image"
                />
                {showGuides &&
                  (() => {
                    const preset = detailImage.presetId
                      ? socialPresetById(detailImage.presetId)
                      : undefined;
                    const safe = preset?.safe_area;
                    if (!safe) return null;
                    return (
                      <span
                        className="gallery-safe-guide gallery-safe-guide--detail"
                        aria-hidden="true"
                        style={{
                          left: `${(safe.x / detailImage.width) * 100}%`,
                          top: `${(safe.y / detailImage.height) * 100}%`,
                          width: `${(safe.width / detailImage.width) * 100}%`,
                          height: `${(safe.height / detailImage.height) * 100}%`,
                        }}
                      />
                    );
                  })()}
              </div>
              <dl className="gallery-detail-meta">
                <div>
                  <dt>{t("images.filter")}</dt>
                  <dd>{providerLabel(detailImage.provider)}</dd>
                </div>
                {detailImage.model && (
                  <div>
                    <dt>{t("settings.images.model")}</dt>
                    <dd>{detailImage.model}</dd>
                  </div>
                )}
                <div>
                  <dt>{t("images.size")}</dt>
                  <dd>
                    {detailImage.width} × {detailImage.height}
                  </dd>
                </div>
                {detailImage.platform && (
                  <div>
                    <dt>{t("images.detailPlatform")}</dt>
                    <dd>{platformLabelFor(detailImage.platform)}</dd>
                  </div>
                )}
                {detailImage.presetId && (
                  <div>
                    <dt>{t("images.detailPreset")}</dt>
                    <dd>{presetLabelFor(detailImage.presetId) ?? detailImage.presetId}</dd>
                  </div>
                )}
                <div>
                  <dt>{t("images.detailPrompt")}</dt>
                  <dd>{detailImage.prompt || t("images.noPrompt")}</dd>
                </div>
                {detailImage.promptUsed && detailImage.promptUsed !== detailImage.prompt && (
                  <div>
                    <dt>{t("images.detailPromptUsed")}</dt>
                    <dd>{detailImage.promptUsed}</dd>
                  </div>
                )}
              </dl>
            </div>
            <footer className="modal-body gallery-detail-actions">
              <label className="gallery-inline-check" title={t("images.showGuides")}>
                <input
                  type="checkbox"
                  checked={showGuides}
                  onChange={(event) => setShowGuides(event.target.checked)}
                  aria-label={t("images.showGuides")}
                />
                <span>{t("images.showGuides")}</span>
              </label>
              {detailImage.presetId && socialPresetById(detailImage.presetId)?.safe_area && (
                <button
                  type="button"
                  className="cta-button cta-ghost"
                  title={t("images.exportGuidesHint")}
                  onClick={() => void exportImage(detailImage, true)}
                >
                  <Download size={14} strokeWidth={1.5} />
                  {t("images.exportWithGuides")}
                </button>
              )}
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => openDecline(detailImage)}
              >
                <Layers size={14} strokeWidth={1.5} />
                {t("images.detailDecline")}
              </button>
              <button
                type="button"
                className="cta-button cta-ghost"
                onClick={() => void openExternal(detailImage)}
              >
                <ImageIcon size={14} strokeWidth={1.5} />
                {t("images.openExternal")}
              </button>
              <button
                type="button"
                className="cta-button cta-ghost"
                onClick={() => void sendToChat(detailImage)}
              >
                <MessageSquare size={14} strokeWidth={1.5} />
                {t("images.sendToChat")}
              </button>
            </footer>
          </div>
        </div>
      )}

      <DeclineDialog
        t={t}
        open={declineOpen}
        gallery={images}
        sourceImage={declineSource}
        composerPrompt={prompt}
        onClose={() => setDeclineOpen(false)}
        onStarted={(payload) => {
          upsertJob(payload);
          setNotice(
            t("images.declineStarted", {
              count: payload.items.length,
            }),
          );
          clearDecline();
          void refresh();
        }}
      />

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("images.deleteTitle")}
        message={t("images.deleteMessage", {
          prompt: pendingDelete?.prompt || t("images.noPrompt"),
        })}
        confirmLabel={t("images.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => {
          const target = pendingDelete;
          setPendingDelete(null);
          if (target) void remove(target);
        }}
      />
    </div>
  );
}
