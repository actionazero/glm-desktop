import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw } from "lucide-react";
import type { MessageKey } from "../../i18n";
import {
  IMAGE_PROVIDERS,
  IMAGE_SIZE_PRESETS,
  clampImageSize,
  imageProvider,
  isCloudProvider,
  providersForImageProvider,
  type ImageModelOption,
  type ImageModelsResult,
} from "../../lib/images";
import { errorMessage, inTauri } from "../../lib/tauri";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "../../host";

export function SettingsImages() {
  const { setView, providers, t, update, get, imageProviderId } = useSettingsContext();
  const providerInfo = imageProvider(imageProviderId);
  const baseUrlValue = get("images.baseUrl", providerInfo.baseUrl);
  const providerIdValue = get("images.providerId", "");
  const cloudProviders = useMemo(
    () => providersForImageProvider(imageProviderId, providers),
    [imageProviderId, providers],
  );
  const selectedCloudProvider = cloudProviders.some(
    (entry) => entry.provider.id === providerIdValue,
  )
    ? providerIdValue
    : "";
  const [imageModels, setImageModels] = useState<ImageModelOption[]>([]);
  const [modelsLoading, setModelsLoading] = useState(false);
  const [modelsError, setModelsError] = useState<string | null>(null);

  const loadModels = useCallback(async () => {
    if (!inTauri()) return;
    setModelsLoading(true);
    setModelsError(null);
    try {
      const result = await invoke<ImageModelsResult>("images_models", {
        provider: imageProviderId,
        baseUrl: baseUrlValue,
        providerId: providerIdValue,
      });
      const models = Array.isArray(result?.models) ? [...result.models] : [];
      models.sort((left, right) =>
        (left.name || left.id).localeCompare(right.name || right.id, undefined, {
          sensitivity: "base",
        }),
      );
      setImageModels(models);
      setModelsError(result?.error ?? null);
    } catch (error) {
      setImageModels([]);
      setModelsError(errorMessage(error));
    } finally {
      setModelsLoading(false);
    }
  }, [imageProviderId, baseUrlValue, providerIdValue]);

  useEffect(() => {
    if (!inTauri()) return;
    if (!isCloudProvider(imageProviderId)) return;
    if (providerIdValue.trim()) return;
    const matches = providersForImageProvider(imageProviderId, providers);
    const match = matches.find((entry) => entry.provider.enabled && entry.hasKey) ?? matches[0];
    if (match) update("images.providerId", match.provider.id);
  }, [imageProviderId, providerIdValue, providers, update]);

  useEffect(() => {
    if (!inTauri()) return;
    if (isCloudProvider(imageProviderId) && !providerIdValue.trim()) {
      setImageModels([]);
      setModelsError(null);
      return;
    }
    const timer = window.setTimeout(() => {
      void loadModels();
    }, 350);
    return () => window.clearTimeout(timer);
  }, [imageProviderId, providerIdValue, baseUrlValue, loadModels]);

  return (
    <>
      <h3>{t("settings.section.images")}</h3>
      <p className="settings-footnote">{t("settings.images.intro")}</p>
      <div className="setting-row">
        <div>
          <strong>{t("settings.images.provider")}</strong>
          <p>{t("settings.images.providerHint")}</p>
        </div>
        <select
          value={imageProviderId}
          onChange={(event) => {
            const id = imageProvider(event.target.value).id;
            const next = imageProvider(id);
            update("images.provider", id);
            // Vide = URL du provider sélectionné, sinon défaut backend.
            update("images.baseUrl", "");
            update("images.model", next.model);
            update(
              "images.cloudEnabled",
              isCloudProvider(id) ? get("images.cloudEnabled", "false") : "false",
            );
            if (isCloudProvider(id)) {
              const matches = providersForImageProvider(id, providers);
              const match =
                matches.find((entry) => entry.provider.enabled && entry.hasKey) ?? matches[0];
              update("images.providerId", match?.provider.id ?? "");
            } else {
              update("images.providerId", "");
            }
          }}
        >
          {IMAGE_PROVIDERS.map((provider) => (
            <option key={provider.id} value={provider.id}>
              {t(`images.provider.${provider.id}` as MessageKey)}
            </option>
          ))}
        </select>
      </div>
      {isCloudProvider(imageProviderId) && (
        <>
          <Toggle
            checked={get("images.cloudEnabled", "false") === "true"}
            onChange={(value) => update("images.cloudEnabled", value ? "true" : "false")}
            label={t("settings.images.cloud")}
            hint={t("settings.images.cloudHint")}
          />
          <div className="setting-row">
            <div>
              <strong>{t("settings.images.providerId")}</strong>
              <p>{t("settings.images.providerIdHint")}</p>
            </div>
            <select
              value={selectedCloudProvider}
              onChange={(event) => update("images.providerId", event.target.value)}
            >
              <option value="">—</option>
              {cloudProviders.map((entry) => (
                <option key={entry.provider.id} value={entry.provider.id}>
                  {entry.provider.name}
                  {entry.hasKey ? "" : " (clé absente)"}
                </option>
              ))}
            </select>
          </div>
        </>
      )}
      <div className="setting-row">
        <div>
          <strong>{t("settings.images.baseUrl")}</strong>
          <p>{t("settings.images.baseUrlHint")}</p>
        </div>
        <input
          type="text"
          value={get("images.baseUrl", imageProvider(imageProviderId).baseUrl)}
          placeholder={imageProvider(imageProviderId).baseUrl}
          onChange={(event) => update("images.baseUrl", event.target.value)}
        />
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.images.model")}</strong>
          <p>{t("settings.images.modelHint")}</p>
        </div>
        <div className="settings-images-model-field">
          <div className="settings-inline-fields">
            {imageModels.length > 0 ? (
              <select
                aria-label={t("settings.images.model")}
                value={get("images.model", providerInfo.model)}
                onChange={(event) => update("images.model", event.target.value)}
              >
                {!imageModels.some(
                  (model) => model.id === get("images.model", providerInfo.model),
                ) &&
                  get("images.model", providerInfo.model) && (
                    <option value={get("images.model", providerInfo.model)}>
                      {get("images.model", providerInfo.model)}
                    </option>
                  )}
                {imageModels.map((model) => (
                  <option key={model.id} value={model.id}>
                    {model.name && model.name !== model.id
                      ? `${model.name} — ${model.id}`
                      : model.id}
                  </option>
                ))}
              </select>
            ) : (
              <input
                type="text"
                autoComplete="off"
                aria-label={t("settings.images.model")}
                value={get("images.model", providerInfo.model)}
                placeholder={providerInfo.model}
                onChange={(event) => update("images.model", event.target.value)}
              />
            )}
            <button
              type="button"
              className="icon-button"
              onClick={() => void loadModels()}
              disabled={modelsLoading}
              title={t("settings.images.modelsRefresh")}
              aria-label={t("settings.images.modelsRefresh")}
            >
              <RefreshCw size={14} strokeWidth={1.6} />
            </button>
          </div>
          {(modelsLoading || modelsError || imageModels.length > 0) && (
            <p
              className={`settings-images-models-status ${modelsError ? "is-error" : ""}`}
              role="status"
            >
              {modelsLoading
                ? t("settings.images.modelsLoading")
                : modelsError
                  ? t("settings.images.modelsError", { error: modelsError })
                  : imageModels.length > 0
                    ? t("settings.images.modelsFound", { count: imageModels.length })
                    : null}
            </p>
          )}
        </div>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.images.size")}</strong>
          <p>{t("settings.images.sizeHint")}</p>
        </div>
        <div className="settings-inline-fields">
          <select
            value={String(clampImageSize(Number(get("images.width", "1024"))))}
            onChange={(event) => update("images.width", event.target.value)}
          >
            {IMAGE_SIZE_PRESETS.map((value) => (
              <option key={value} value={String(value)}>
                {value}
              </option>
            ))}
          </select>
          <span>×</span>
          <select
            value={String(clampImageSize(Number(get("images.height", "1024"))))}
            onChange={(event) => update("images.height", event.target.value)}
          >
            {IMAGE_SIZE_PRESETS.map((value) => (
              <option key={value} value={String(value)}>
                {value}
              </option>
            ))}
          </select>
        </div>
      </div>
      {!isCloudProvider(imageProviderId) && (
        <>
          <div className="setting-row">
            <div>
              <strong>{t("settings.images.steps")}</strong>
              <p>{t("settings.images.stepsHint")}</p>
            </div>
            <input
              type="number"
              min={1}
              max={80}
              value={get("images.steps", "25")}
              onChange={(event) => update("images.steps", event.target.value)}
            />
          </div>
          <div className="setting-row">
            <div>
              <strong>{t("settings.images.negative")}</strong>
              <p>{t("settings.images.negativeHint")}</p>
            </div>
            <input
              type="text"
              value={get("images.negativePrompt", "")}
              onChange={(event) => update("images.negativePrompt", event.target.value)}
            />
          </div>
        </>
      )}
      <div className="setting-row">
        <div>
          <strong>{t("settings.images.timeout")}</strong>
          <p>{t("settings.images.timeoutHint")}</p>
        </div>
        <input
          type="number"
          min={5}
          max={600}
          value={get("images.timeoutSec", "180")}
          onChange={(event) => update("images.timeoutSec", event.target.value)}
        />
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("images.title")}</strong>
          <p>{t("images.emptyHint")}</p>
        </div>
        <button type="button" className="cta-button" onClick={() => setView("images")}>
          {t("settings.images.openGallery")}
        </button>
      </div>
      <h4 className="settings-subtitle">{t("settings.images.visionTitle")}</h4>
      <p className="settings-footnote">{t("settings.images.visionProviderHint")}</p>
      <div className="setting-row">
        <div>
          <strong>{t("settings.images.visionProvider")}</strong>
          <p>{t("settings.images.visionProviderHint")}</p>
        </div>
        <select
          value={get("vision.provider", "")}
          onChange={(event) => update("vision.provider", event.target.value)}
        >
          <option value="">—</option>
          {providers.map((entry) => (
            <option key={entry.provider.id} value={entry.provider.id}>
              {entry.provider.name}
            </option>
          ))}
        </select>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.images.visionModel")}</strong>
          <p>{t("settings.images.visionModelHint")}</p>
        </div>
        <input
          type="text"
          value={get("vision.model", "")}
          placeholder="qwen2.5-vl:7b"
          onChange={(event) => update("vision.model", event.target.value)}
        />
      </div>
    </>
  );
}
