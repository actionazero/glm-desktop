import { Boxes, Users, X } from "lucide-react";
import { useAppStore } from "../store/app";
import { lazy, Suspense } from "react";
import { translate } from "../i18n";

const ArtifactPanel = lazy(() =>
  import("./ArtifactPanel").then((module) => ({ default: module.ArtifactPanel })),
);

export function SidePanel() {
  const panelOpen = useAppStore((state) => state.panelOpen);
  const panelTab = useAppStore((state) => state.panelTab);
  const setPanelTab = useAppStore((state) => state.setPanelTab);
  const closePanel = useAppStore((state) => state.closePanel);
  const locale = useAppStore((state) => state.locale);
  const t = (key: Parameters<typeof translate>[1]) => translate(locale, key);

  if (!panelOpen) return null;

  return (
    <aside className="side-panel" aria-label={t("panel.title")}>
      <header className="side-panel-header">
        <div className="side-panel-tabs" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={panelTab === "artifacts"}
            className={`panel-tab ${panelTab === "artifacts" ? "is-active" : ""}`}
            onClick={() => setPanelTab("artifacts")}
          >
            <Boxes size={15} strokeWidth={1.5} />
            {t("panel.artifacts")}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={panelTab === "fleet"}
            className={`panel-tab ${panelTab === "fleet" ? "is-active" : ""}`}
            onClick={() => setPanelTab("fleet")}
          >
            <Users size={15} strokeWidth={1.5} />
            {t("panel.fleet")}
          </button>
        </div>
        <button
          type="button"
          className="icon-button"
          onClick={closePanel}
          title={t("panel.close")}
          aria-label={t("panel.close")}
        >
          <X size={17} strokeWidth={1.5} />
        </button>
      </header>

      <div className="side-panel-body">
        {panelTab === "artifacts" ? (
          <Suspense fallback={<div className="panel-empty">…</div>}>
            <ArtifactPanel />
          </Suspense>
        ) : (
          <div className="panel-empty">
            <span className="panel-empty-icon" aria-hidden="true">
              <Users size={26} />
            </span>
            <p>{t("panel.empty")}</p>
          </div>
        )}
      </div>
    </aside>
  );
}
