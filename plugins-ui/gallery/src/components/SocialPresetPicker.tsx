import { useMemo, useState } from "react";
import { Check, ChevronDown, Search, X } from "lucide-react";
import type { MessageKey } from "../i18n";
import {
  CUSTOM_PRESET_ID,
  customBounds,
  groupedSocialPresets,
  presetSearchText,
  requireSocialPreset,
  resolvePresetDimensions,
  type SocialPreset,
} from "../lib/socialPresets";
import { useGalleryStore } from "../store/gallery";

interface Props {
  t: (key: MessageKey, vars?: Record<string, string | number>) => string;
  disabled?: boolean;
}

export function SocialPresetPicker({ t, disabled = false }: Props) {
  const selectedPresetId = useGalleryStore((state) => state.selectedPresetId);
  const recentPresetIds = useGalleryStore((state) => state.recentPresetIds);
  const customWidth = useGalleryStore((state) => state.customWidth);
  const customHeight = useGalleryStore((state) => state.customHeight);
  const selectPreset = useGalleryStore((state) => state.selectPreset);
  const setCustomDimensions = useGalleryStore((state) => state.setCustomDimensions);
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");

  const selected = requireSocialPreset(selectedPresetId);
  const dimensions = resolvePresetDimensions(selectedPresetId, customWidth, customHeight);
  const bounds = customBounds(CUSTOM_PRESET_ID);
  const platformLabel = (preset: SocialPreset) =>
    t(`social.platform.${preset.platform}` as MessageKey);
  const presetLabel = (preset: SocialPreset) => t(preset.label_key as MessageKey);

  const groups = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return groupedSocialPresets()
      .map((group) => ({
        ...group,
        presets: group.presets.filter((preset) => {
          if (!needle) return true;
          const haystack = [
            presetSearchText(preset),
            presetLabel(preset),
            t(preset.usage_key as MessageKey),
            platformLabel(preset),
          ]
            .join(" ")
            .toLowerCase();
          return haystack.includes(needle);
        }),
      }))
      .filter((group) => group.presets.length > 0);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query, t]);

  const recent = recentPresetIds.map((id) => requireSocialPreset(id));

  function choose(preset: SocialPreset) {
    selectPreset(preset.id);
    if (!preset.customizable) {
      setOpen(false);
      setQuery("");
    }
  }

  return (
    <div className="preset-picker">
      <button
        type="button"
        className="preset-trigger"
        aria-haspopup="dialog"
        aria-expanded={open}
        disabled={disabled}
        title={`${platformLabel(selected)} · ${presetLabel(selected)} · ${dimensions.width}×${dimensions.height}`}
        onClick={() => setOpen((value) => !value)}
      >
        <span className="sr-only">{t("images.presetChoose")} </span>
        <span className="preset-trigger-ratio">{selected.ratio}</span>
        <span className="preset-trigger-main">
          {platformLabel(selected)} · {presetLabel(selected)}
        </span>
        <ChevronDown
          size={14}
          strokeWidth={1.8}
          aria-hidden="true"
          className="preset-trigger-chevron"
        />
      </button>

      {open && (
        <div className="preset-panel" role="dialog" aria-label={t("images.presetDialog")}>
          <div className="preset-panel-head">
            <label className="preset-search">
              <Search size={14} strokeWidth={1.6} aria-hidden="true" />
              <input
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder={t("images.presetSearch")}
                aria-label={t("images.presetSearch")}
                autoFocus
              />
            </label>
            <button
              type="button"
              className="icon-button"
              aria-label={t("common.close")}
              onClick={() => {
                setOpen(false);
                setQuery("");
              }}
            >
              <X size={14} strokeWidth={1.6} />
            </button>
          </div>

          {recent.length > 0 && (
            <div className="preset-section">
              <p className="preset-section-title">{t("images.presetRecent")}</p>
              <div className="preset-recent-row">
                {recent.map((preset) => {
                  const dims = resolvePresetDimensions(preset.id, customWidth, customHeight);
                  return (
                    <button
                      key={preset.id}
                      type="button"
                      className={`preset-chip ${preset.id === selectedPresetId ? "is-selected" : ""}`}
                      onClick={() => choose(preset)}
                      aria-pressed={preset.id === selectedPresetId}
                    >
                      {platformLabel(preset)} · {presetLabel(preset)}
                      <span>
                        {dims.width}×{dims.height}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          <div className="preset-groups">
            {groups.length === 0 ? (
              <p className="preset-empty">{t("images.presetNoResults")}</p>
            ) : (
              groups.map((group) => (
                <div className="preset-group" key={group.platform}>
                  <p className="preset-section-title">
                    {t(`social.platform.${group.platform}` as MessageKey)}
                  </p>
                  <div className="preset-grid">
                    {group.presets.map((preset) => {
                      const dims = resolvePresetDimensions(preset.id, customWidth, customHeight);
                      const active = preset.id === selectedPresetId;
                      return (
                        <button
                          key={preset.id}
                          type="button"
                          className={`preset-option ${active ? "is-selected" : ""}`}
                          aria-pressed={active}
                          onClick={() => choose(preset)}
                        >
                          <span className="preset-option-head">
                            <strong>{presetLabel(preset)}</strong>
                            {active && <Check size={13} strokeWidth={2} aria-hidden="true" />}
                          </span>
                          <span className="preset-option-meta">
                            {dims.width}×{dims.height} · {preset.ratio}
                          </span>
                          <span className="preset-option-usage">
                            {t(preset.usage_key as MessageKey)}
                          </span>
                          {preset.safe_area && (
                            <span className="preset-option-safe">{t("images.presetSafeArea")}</span>
                          )}
                        </button>
                      );
                    })}
                  </div>
                </div>
              ))
            )}
          </div>

          {selected.customizable && (
            <div className="preset-custom">
              <label>
                <span>{t("images.presetCustomWidth")}</span>
                <input
                  type="number"
                  min={bounds.min}
                  max={bounds.max}
                  value={customWidth}
                  aria-label={t("images.presetCustomWidth")}
                  onChange={(event) =>
                    setCustomDimensions(Number(event.target.value), customHeight)
                  }
                />
              </label>
              <label>
                <span>{t("images.presetCustomHeight")}</span>
                <input
                  type="number"
                  min={bounds.min}
                  max={bounds.max}
                  value={customHeight}
                  aria-label={t("images.presetCustomHeight")}
                  onChange={(event) => setCustomDimensions(customWidth, Number(event.target.value))}
                />
              </label>
              <span className="preset-custom-hint">
                {bounds.min}–{bounds.max} px
              </span>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
