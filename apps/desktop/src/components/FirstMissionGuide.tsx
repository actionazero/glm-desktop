import { FolderOpen, Rocket, Sparkles, X } from "lucide-react";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useWorkspaceStore } from "../store/workspace";
import { translate, type MessageKey } from "../i18n";
import { parameterSizeBillions } from "../lib/models";

export function FirstMissionGuide({ onDismiss }: { onDismiss: () => void }) {
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const queueComposerDraft = useAppStore((state) => state.queueComposerDraft);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const models = useChatStore((state) => state.models);
  const workingDir = useWorkspaceStore((state) => state.workingDir);
  const t = (key: MessageKey) => translate(locale, key);
  const selectedModelInfo = models.find((model) => model.name === selectedModel);
  const localModelLarge =
    selectedProviderId === "ollama-local" &&
    selectedModelInfo !== undefined &&
    selectedModelInfo.size > 3_000_000_000;
  const localModelBillions = parameterSizeBillions(selectedModelInfo?.parameterSize);
  const localModelTooSmall =
    selectedProviderId === "ollama-local" && localModelBillions !== null && localModelBillions < 2;

  function prepare(prompt: string) {
    queueComposerDraft(prompt);
    setView("chat");
  }

  return (
    <section className="first-mission" aria-labelledby="first-mission-title">
      <header className="first-mission-head">
        <div className="first-mission-intro">
          <span className="first-mission-kicker">
            <Sparkles size={13} strokeWidth={1.7} />
            {t("onboarding.firstMission.kicker")}
          </span>
          <h3 id="first-mission-title">{t("onboarding.firstMission.title")}</h3>
          <p>{t("onboarding.firstMission.subtitle")}</p>
        </div>
        <button type="button" className="text-button first-mission-dismiss" onClick={onDismiss}>
          <X size={13} strokeWidth={1.7} />
          {t("onboarding.firstMission.dismiss")}
        </button>
      </header>

      <ol className="first-mission-steps">
        <li>
          <span className="first-mission-step-number">1</span>
          <span>
            {t("onboarding.firstMission.step.workspace")}{" "}
            <code title={workingDir ?? undefined}>
              <FolderOpen size={12} strokeWidth={1.7} aria-hidden="true" />
              {workingDir ?? t("onboarding.firstMission.workspace.missing")}
            </code>
          </span>
        </li>
        <li>
          <span className="first-mission-step-number">2</span>
          <span>
            {t("onboarding.firstMission.step.model")}{" "}
            <code>{selectedModel ?? t("onboarding.firstMission.model.missing")}</code>
          </span>
        </li>
        <li>
          <span className="first-mission-step-number">3</span>
          <span>{t("onboarding.firstMission.step.verify")}</span>
        </li>
      </ol>

      {localModelLarge && (
        <p className="first-mission-warning" role="note">
          {t("onboarding.firstMission.localWarning")}
        </p>
      )}
      {localModelTooSmall && (
        <p className="first-mission-warning" role="note">
          {t("onboarding.firstMission.localTooSmall")}
        </p>
      )}

      <div className="first-mission-examples">
        <p>{t("onboarding.firstMission.examples")}</p>
        <div className="first-mission-actions">
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => prepare(t("onboarding.firstMission.prompt.bug"))}
          >
            <Rocket size={14} strokeWidth={1.6} />
            {t("onboarding.firstMission.example.bug")}
          </button>
          <button
            type="button"
            className="cta-button"
            onClick={() => prepare(t("onboarding.firstMission.prompt.test"))}
          >
            {t("onboarding.firstMission.example.test")}
          </button>
          <button
            type="button"
            className="cta-button"
            onClick={() => prepare(t("onboarding.firstMission.prompt.audit"))}
          >
            {t("onboarding.firstMission.example.audit")}
          </button>
        </div>
      </div>

      <p className="first-mission-note">{t("onboarding.firstMission.note")}</p>
    </section>
  );
}
