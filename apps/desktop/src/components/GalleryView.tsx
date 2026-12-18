import "../styles/gallery.css";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { FormEvent } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Download,
  Image as ImageIcon,
  MessageSquare,
  RefreshCw,
  Sparkles,
  Star,
  Trash2,
  X,
} from "lucide-react";
import type { GalleryImage } from "@glm/shared";
import { IPC_EVENTS } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { errorMessage, inTauri } from "../lib/tauri";
import { VIRTUALIZE_THRESHOLD, useScrollMargin } from "../lib/virtualList";
import { filterGallery, formatImageBytes, formatImageDate } from "../lib/images";
import { requireSocialPreset, resolvePresetDimensions } from "../lib/socialPresets";
import { useGalleryStore } from "../store/gallery";
import { SocialPresetPicker } from "./SocialPresetPicker";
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
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const selectedPreset = requireSocialPreset(selectedPresetId);
  const presetDimensions = resolvePresetDimensions(selectedPresetId, customWidth, customHeight);
  const [pendingDelete, setPendingDelete] = useState<GalleryImage | null>(null);
  const [detailImage, setDetailImage] = useState<GalleryImage | null>(null);
  const [brokenImages, setBrokenImages] = useState<Record<string, boolean>>({});

  const refresh = useCallback(async () => {
    if (!inTauri()) {
      setLoading(false);
      return;
    }
    try {
      const [list, providerList] = await Promise.all([
        invoke<GalleryImage[]>("images_list", { provider: null }),
        invoke<string[]>("images_providers"),
      ]);
      setImages(list);
      setProviders(providerList);
      setError(null);
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setLoading(false);
    }
  }, []);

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
    return () => {
      void listener.then((unlisten) => unlisten());
    };
  }, [refresh]);

  const visible = useMemo(() => filterGallery(images, filter), [images, filter]);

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

  async function exportImage(image: GalleryImage) {
    try {
      const fileName = image.path.split("/").pop() ?? "image.png";
      const target = await save({
        title: t("images.exportDialog"),
        defaultPath: fileName,
        filters: [{ name: "PNG", extensions: ["png"] }],
      });
      if (!target) return;
      const path = await invoke<string>("images_export", {
        imageId: image.id,
        path: target,
      });
      setNotice(t("images.exported", { path }));
    } catch (exportError) {
      setError(errorMessage(exportError));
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

  async function openExternal(image: GalleryImage) {
    try {
      await invoke("images_open", { imageId: image.id });
    } catch (openError) {
      setError(errorMessage(openError));
    }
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
              <ImageIcon size={20} strokeWidth={1.5} />
              {t("images.title")}
              <span className="gallery-count-badge">{images.length}</span>
            </h2>
            <p className="gallery-subtitle">{t("images.subtitle")}</p>
          </div>
          <div className="gallery-header-actions">
            <label className="gallery-filter">
              <span>{t("images.filter")}</span>
              <select value={filter} onChange={(event) => setFilter(event.target.value)}>
                {PROVIDER_FILTERS.filter(
                  (entry) => entry === "all" || providers.includes(entry),
                ).map((entry) => (
                  <option key={entry} value={entry}>
                    {entry === "all" ? t("images.filter.all") : providerLabel(entry)}
                  </option>
                ))}
              </select>
            </label>
            <button
              type="button"
              className="cta-button cta-ghost"
              onClick={() => void refresh()}
              disabled={loading}
            >
              <RefreshCw size={15} strokeWidth={1.5} />
              {t("common.retry")}
            </button>
          </div>
        </header>

        {error && (
          <p className="gallery-error" role="alert">
            <AlertTriangle size={15} strokeWidth={1.7} />
            {error}
          </p>
        )}
        {notice && (
          <p className="gallery-notice" role="status">
            {notice}
          </p>
        )}

        <form className="gallery-generator" onSubmit={(event) => void generate(event)}>
          <div className="gallery-prompt-field">
            <Sparkles size={16} strokeWidth={1.6} aria-hidden="true" />
            <input
              value={prompt}
              onChange={(event) => setPrompt(event.target.value)}
              placeholder={t("images.prompt")}
              aria-label={t("images.promptLabel")}
              disabled={generating}
            />
          </div>
          <SocialPresetPicker t={t} disabled={generating} />
          <button type="submit" className="cta-button" disabled={generating || !prompt.trim()}>
            <Sparkles size={15} strokeWidth={1.6} />
            {t("images.generate")}
          </button>
        </form>

        <div className="gallery-preset-preview">
          <div
            className="gallery-preset-frame"
            style={{ aspectRatio: `${presetDimensions.width} / ${presetDimensions.height}` }}
            aria-label={t("images.presetPreview", {
              width: presetDimensions.width,
              height: presetDimensions.height,
            })}
            role="img"
          >
            <span>
              {presetDimensions.width} × {presetDimensions.height}
            </span>
          </div>
          <div className="gallery-preset-caption">
            <strong>
              {t(`social.platform.${selectedPreset.platform}` as MessageKey)} ·{" "}
              {t(selectedPreset.label_key as MessageKey)}
            </strong>
            <span>
              {presetDimensions.width}×{presetDimensions.height} · {selectedPreset.ratio} ·{" "}
              {t(selectedPreset.usage_key as MessageKey)}
            </span>
          </div>
          <div className="gallery-preset-options">
            <label className="gallery-option" title={t("images.anchor")}>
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
            <label
              className="gallery-option gallery-option-check"
              title={t("images.adaptNetworkHint")}
            >
              <input
                type="checkbox"
                checked={enrichPrompt}
                onChange={(event) => setEnrichPrompt(event.target.checked)}
                disabled={generating}
              />
              <span>{t("images.adaptNetwork")}</span>
            </label>
          </div>
        </div>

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
          className="gallery-detail-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={t("images.detailTitle")}
        >
          <div className="gallery-detail-card">
            <header className="gallery-detail-head">
              <h3>{t("images.detailTitle")}</h3>
              <button
                type="button"
                className="icon-button"
                onClick={() => setDetailImage(null)}
                aria-label={t("common.close")}
              >
                <X size={16} strokeWidth={1.6} />
              </button>
            </header>
            <div className="gallery-detail-body">
              <img
                src={convertFileSrc(detailImage.path)}
                alt={detailImage.prompt || t("images.noPrompt")}
                className="gallery-detail-image"
              />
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
            <footer className="gallery-detail-actions">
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
