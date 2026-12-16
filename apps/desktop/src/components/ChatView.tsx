import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { Bot, RotateCcw, Sparkles, Users } from "lucide-react";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate } from "../i18n";
import type { ArtCraftApp } from "@glm/shared";
import { listArtCraftApps, openArtCraftApp } from "../lib/artcraft";
import { DotAvatar } from "./DotAvatar";

const MessageList = lazy(() =>
  import("./MessageList").then((module) => ({ default: module.MessageList })),
);

export function ChatView() {
  const locale = useAppStore((state) => state.locale);
  const togglePanel = useAppStore((state) => state.togglePanel);
  const messages = useChatStore((state) => state.messages);
  const activeBot = useChatStore((state) => state.activeBot);
  const stream = useChatStore((state) => state.stream);
  const ready = useChatStore((state) => state.ready);
  const modelsError = useChatStore((state) => state.modelsError);
  const refreshModels = useChatStore((state) => state.refreshModels);
  const loading = useChatStore((state) => state.status === "loading");
  const setView = useAppStore((state) => state.setView);
  const setSettingsSection = useAppStore((state) => state.setSettingsSection);
  const [artcraft, setArtcraft] = useState<ArtCraftApp[]>([]);
  const t = (key: Parameters<typeof translate>[1]) => translate(locale, key);

  const scrollRef = useRef<HTMLDivElement>(null);

  const empty = messages.length === 0 && !stream;

  useEffect(() => {
    if (!empty) return;
    let cancelled = false;
    void listArtCraftApps()
      .then((apps) => {
        if (!cancelled) setArtcraft(apps);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [empty]);

  async function quickOpen(app: ArtCraftApp) {
    if (app.status !== "installed" || app.kind === "studio") {
      setSettingsSection("artcraft");
      setView("settings");
      return;
    }
    try {
      await openArtCraftApp(app.id);
    } catch {
      setSettingsSection("artcraft");
      setView("settings");
    }
  }

  const installedArtcraft = artcraft.filter(
    (app) => app.status === "installed" && app.kind !== "studio",
  );

  return (
    <div className="chat-scroll" ref={scrollRef}>
      <div className="chat-column">
        {!ready || loading ? (
          <div className="chat-loading" role="status">
            <span className="skeleton-line" />
            <span className="skeleton-line" />
            <span className="skeleton-line" />
          </div>
        ) : empty ? (
          <section className="empty-state" aria-labelledby="empty-title">
            <div className="dot-stage">
              <span className="dot-stage-halo" aria-hidden="true" />
              <DotAvatar
                seed={activeBot?.avatarSeed ?? "glm"}
                size={132}
                glow
                name={activeBot?.name ?? "GLM"}
              />
            </div>

            <h2 id="empty-title" className="empty-title">
              {translate(locale, "empty.title", {
                name: activeBot?.name ?? "GLM",
              })}
            </h2>
            <p className="empty-subtitle">{t("empty.subtitle")}</p>

            {modelsError && (
              <div className="empty-warning" role="alert">
                <p>{t("empty.ollamaDown")}</p>
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => void refreshModels()}
                >
                  <RotateCcw size={15} strokeWidth={1.5} />
                  {t("common.retry")}
                </button>
              </div>
            )}

            <div className="empty-actions">
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => {
                  document.getElementById("composer-input")?.focus();
                }}
              >
                <Sparkles size={16} strokeWidth={1.5} />
                {t("empty.cta.chat")}
              </button>
              <button
                type="button"
                className="cta-button"
                onClick={() => setView("bots")}
              >
                <Bot size={16} strokeWidth={1.5} />
                {t("empty.cta.bots")}
              </button>
              <button
                type="button"
                className="cta-button"
                onClick={() => togglePanel("fleet")}
              >
                <Users size={16} strokeWidth={1.5} />
                {t("empty.cta.fleet")}
              </button>
            </div>

            <span className="empty-hint">{t("empty.hint")}</span>

            {artcraft.length > 0 && (
              <div className="home-artcraft" data-testid="home-artcraft">
                <div className="home-artcraft-head">
                  <span>{t("home.artcraft.title")}</span>
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => {
                      setSettingsSection("artcraft");
                      setView("settings");
                    }}
                  >
                    {t("home.artcraft.configure")}
                  </button>
                </div>
                <div className="home-artcraft-row">
                  {installedArtcraft.map((app) => (
                    <button
                      key={app.id}
                      type="button"
                      className="home-artcraft-app"
                      title={app.name}
                      onClick={() => void quickOpen(app)}
                    >
                      <span
                        className={`artcraft-dot ${
                          app.running ? "is-running" : "is-installed"
                        }`}
                        aria-hidden="true"
                      />
                      {app.name}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </section>
        ) : (
          <Suspense
            fallback={
              <div className="chat-loading" role="status">
                <span className="skeleton-line" />
                <span className="skeleton-line" />
                <span className="skeleton-line" />
              </div>
            }
          >
            <MessageList scrollRef={scrollRef} />
          </Suspense>
        )}
      </div>
    </div>
  );
}
