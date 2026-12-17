import { invoke } from "@tauri-apps/api/core";
import { Download, RefreshCw } from "lucide-react";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

export function SettingsUpdates() {
  const {
    appInfo,
    setNotice,
    updateInfo,
    updateError,
    checkingUpdate,
    installingUpdate,
    updateProgress,
    updateInstalled,
    fallbackCommand,
    t,
    update,
    get,
    checkUpdates,
    downloadAndInstall,
  } = useSettingsContext();

  return (
    <>
      <h3>{t("settings.section.updates")}</h3>
      <div className="update-card">
        <div className="update-current">
          <span>{t("settings.updates.current")}</span>
          <strong>v{appInfo?.version ?? "—"}</strong>
        </div>
        <Toggle
          checked={get("update.auto", "true") !== "false"}
          onChange={(value) => update("update.auto", value ? "true" : "false")}
          label={t("settings.updates.auto")}
          hint={t("settings.updates.autoHint")}
        />
        <div className="update-actions">
          <button
            type="button"
            className="cta-button"
            onClick={() => void checkUpdates(true)}
            disabled={checkingUpdate}
          >
            <RefreshCw size={14} className={checkingUpdate ? "spin" : undefined} />
            {checkingUpdate ? t("settings.updates.checking") : t("settings.updates.check")}
          </button>
        </div>

        {updateError && (
          <p className="update-error" role="alert">
            {updateError}
          </p>
        )}

        {updateInfo && !updateInfo.available && !updateError && (
          <p className="update-ok">
            {t("settings.updates.upToDate", {
              version: updateInfo.latestVersion,
            })}
          </p>
        )}

        {updateInfo?.available && (
          <div className="update-available">
            <strong>
              {t("settings.updates.available", {
                version: updateInfo.latestVersion,
              })}
            </strong>
            <p className="settings-footnote">{t("settings.updates.notesHint")}</p>
            {installingUpdate && updateProgress && (
              <div className="update-progress" aria-hidden="true">
                <span
                  style={{
                    width: `${
                      updateProgress.total > 0
                        ? Math.round((updateProgress.downloaded / updateProgress.total) * 100)
                        : 0
                    }%`,
                  }}
                />
              </div>
            )}
            {!updateInstalled ? (
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => void downloadAndInstall()}
                disabled={installingUpdate || !updateInfo.package}
              >
                <Download size={14} />
                {installingUpdate
                  ? t("settings.updates.downloading", {
                      percent:
                        updateProgress && updateProgress.total > 0
                          ? Math.round((updateProgress.downloaded / updateProgress.total) * 100)
                          : 0,
                    })
                  : t("settings.updates.download", {
                      version: updateInfo.latestVersion,
                    })}
              </button>
            ) : (
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => void invoke("restart_app")}
              >
                <RefreshCw size={14} />
                {t("settings.updates.restart")}
              </button>
            )}
          </div>
        )}

        {fallbackCommand && (
          <div className="update-fallback">
            <code>{fallbackCommand}</code>
            <button
              type="button"
              className="text-button"
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(fallbackCommand);
                  setNotice(t("settings.updates.copied"));
                } catch {
                  // presse-papiers indisponible
                }
              }}
            >
              {t("settings.updates.copy")}
            </button>
          </div>
        )}

        {updateInstalled && <p className="update-ok">{t("settings.updates.installed")}</p>}
      </div>
    </>
  );
}
