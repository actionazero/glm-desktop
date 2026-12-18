import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Layers, X } from "lucide-react";
import type { GalleryImage, ImageJobPayload } from "@glm/shared";
import type { MessageKey } from "../i18n";
import {
  groupedSocialPresets,
  requireSocialPreset,
  type PresetStrategy,
  type SocialPreset,
} from "../lib/socialPresets";
import { errorMessage } from "../lib/tauri";
import { useChatStore } from "../store/chat";
import { useGalleryStore } from "../store/gallery";

interface Props {
  t: (key: MessageKey, vars?: Record<string, string | number>) => string;
  open: boolean;
  gallery: GalleryImage[];
  sourceImage: GalleryImage | null;
  composerPrompt: string;
  onClose: () => void;
  onStarted: (payload: ImageJobPayload) => void;
}

function shortPrompt(value: string, fallback: string): string {
  const trimmed = value.trim();
  if (!trimmed) return fallback;
  return trimmed.length > 54 ? `${trimmed.slice(0, 51)}…` : trimmed;
}

export function DeclineDialog({
  t,
  open,
  gallery,
  sourceImage,
  composerPrompt,
  onClose,
  onStarted,
}: Props) {
  const declinePresetIds = useGalleryStore((state) => state.declinePresetIds);
  const declineStrategies = useGalleryStore((state) => state.declineStrategies);
  const anchor = useGalleryStore((state) => state.anchor);
  const toggleDeclinePreset = useGalleryStore((state) => state.toggleDeclinePreset);
  const setDeclineStrategy = useGalleryStore((state) => state.setDeclineStrategy);
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const [sourceId, setSourceId] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const candidates = useMemo(() => {
    if (!sourceImage) return gallery;
    if (gallery.some((image) => image.id === sourceImage.id)) return gallery;
    return [sourceImage, ...gallery];
  }, [gallery, sourceImage]);

  useEffect(() => {
    if (!open) return;
    setSourceId(sourceImage?.id ?? "");
    setError(null);
  }, [open, sourceImage?.id]);

  const selectedSource = candidates.find((image) => image.id === sourceId) ?? null;
  const sourcePrompt = selectedSource
    ? selectedSource.promptUsed || selectedSource.prompt
    : composerPrompt.trim();
  const groups = useMemo(
    () =>
      groupedSocialPresets()
        .map((group) => ({
          ...group,
          presets: group.presets.filter((preset) => !preset.customizable),
        }))
        .filter((group) => group.presets.length > 0),
    [],
  );

  if (!open) return null;

  const platformLabel = (preset: SocialPreset) =>
    t(`social.platform.${preset.platform}` as MessageKey);
  const presetLabel = (preset: SocialPreset) => t(preset.label_key as MessageKey);
  const selectedPresets = declinePresetIds.map((id) => requireSocialPreset(id));
  const hasDeriveWithoutSource =
    !selectedSource &&
    selectedPresets.some(
      (preset) => (declineStrategies[preset.id] ?? preset.default_strategy) === "derive",
    );
  const canSubmit = selectedPresets.length > 0 && !hasDeriveWithoutSource && !busy;

  async function submit() {
    if (!canSubmit) return;
    setBusy(true);
    setError(null);
    try {
      const payload = await invoke<ImageJobPayload>("images_decline", {
        sourceImageId: selectedSource?.id ?? null,
        prompt: sourcePrompt,
        items: selectedPresets.map((preset) => ({
          presetId: preset.id,
          strategy: declineStrategies[preset.id] ?? preset.default_strategy,
          anchor,
        })),
        chatProviderId: selectedProviderId ?? "ollama-local",
        chatModel: selectedModel ?? "",
      });
      onStarted(payload);
      onClose();
    } catch (submitError) {
      setError(errorMessage(submitError));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label={t("images.declineTitle")}
    >
      <div className="modal gallery-detail-modal decline-modal">
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Layers size={18} strokeWidth={1.5} />
            </span>
            <h2>{t("images.declineTitle")}</h2>
          </div>
          <button
            type="button"
            className="icon-button"
            onClick={onClose}
            aria-label={t("common.close")}
          >
            <X size={16} strokeWidth={1.6} />
          </button>
        </header>

        <div className="modal-body decline-body">
          <p className="decline-hint">{t("images.declineHint")}</p>

          <label className="field decline-source">
            <span>{t("images.declineSource")}</span>
            <select
              value={sourceId}
              onChange={(event) => setSourceId(event.target.value)}
              aria-label={t("images.declineSource")}
              disabled={busy}
            >
              <option value="">{t("images.declineNoSource")}</option>
              {candidates.map((image) => (
                <option key={image.id} value={image.id}>
                  {shortPrompt(image.prompt, image.id.slice(0, 8))}
                </option>
              ))}
            </select>
          </label>
          <p className="decline-source-preview">
            {selectedSource
              ? shortPrompt(sourcePrompt, t("images.noPrompt"))
              : composerPrompt.trim() || t("images.declineComposerEmpty")}
          </p>

          <div className="decline-groups">
            {groups.map((group) => (
              <fieldset className="decline-group" key={group.platform}>
                <legend>{t(`social.platform.${group.platform}` as MessageKey)}</legend>
                <div className="decline-grid">
                  {group.presets.map((preset) => {
                    const checked = declinePresetIds.includes(preset.id);
                    const strategy = (declineStrategies[preset.id] ??
                      preset.default_strategy) as PresetStrategy;
                    return (
                      <div
                        key={preset.id}
                        className={`decline-option ${checked ? "is-checked" : ""}`}
                      >
                        <div className="decline-option-label">
                          <input
                            id={`decline-${preset.id}`}
                            type="checkbox"
                            checked={checked}
                            onChange={() => toggleDeclinePreset(preset.id)}
                            disabled={busy}
                            aria-label={`${presetLabel(preset)} ${preset.width}×${preset.height}`}
                          />
                          <span>
                            <strong>{presetLabel(preset)}</strong>
                            <small>
                              {preset.width}×{preset.height}
                            </small>
                          </span>
                        </div>
                        {checked && (
                          <select
                            value={strategy}
                            onChange={(event) =>
                              setDeclineStrategy(preset.id, event.target.value as PresetStrategy)
                            }
                            aria-label={`${t("images.declineStrategy")} ${platformLabel(preset)} ${presetLabel(preset)}`}
                            disabled={busy}
                          >
                            <option value="derive">{t("images.strategy.derive")}</option>
                            <option value="regenerate">{t("images.strategy.regenerate")}</option>
                          </select>
                        )}
                      </div>
                    );
                  })}
                </div>
              </fieldset>
            ))}
          </div>

          {hasDeriveWithoutSource && (
            <p className="decline-warning" role="status">
              {t("images.declineNeedSource")}
            </p>
          )}
          {selectedPresets.length === 0 && (
            <p className="decline-hint">{t("images.declineEmpty")}</p>
          )}
          {error && (
            <p className="gallery-error" role="alert">
              {error}
            </p>
          )}
        </div>

        <footer className="modal-body gallery-detail-actions">
          <button type="button" className="cta-button cta-ghost" onClick={onClose} disabled={busy}>
            {t("common.cancel")}
          </button>
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => void submit()}
            disabled={!canSubmit}
          >
            <Layers size={14} strokeWidth={1.6} />
            {t("images.declineSubmit")}
          </button>
        </footer>
      </div>
    </div>
  );
}
