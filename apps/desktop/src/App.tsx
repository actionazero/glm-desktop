import { lazy, Suspense, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AgentBudget,
  AgentCheckpoint,
  AutomationRecord,
  AutomationRun,
  BackgroundTaskView,
  BrowserPreviewPayload,
  SubagentView,
  ChatErrorPayload,
  DonePayload,
  TokenPayload,
  ToolApproval,
  ToolCallRecord,
  UpdateInfo,
  VoiceLevelPayload,
  VoiceStatePayload,
  VoiceTranscriptPayload,
} from "@glm/shared";
import { IPC_EVENTS } from "@glm/shared";
import { Sidebar } from "./components/Sidebar";
import { Topbar } from "./components/Topbar";
import { ChatView } from "./components/ChatView";
import { Composer } from "./components/Composer";
import { ErrorBanner } from "./components/ErrorBanner";
import { SidePanel } from "./components/SidePanel";
import { DoctorDialog } from "./components/DoctorDialog";
import { MemoryDialog } from "./components/MemoryDialog";
import { UserMemoryPanel } from "./components/UserMemoryPanel";
import { ApprovalDialog } from "./components/ApprovalDialog";
import { TaskToasts } from "./components/TaskToasts";
import { WebDialog } from "./components/WebDialog";
import { Palette } from "./components/Palette";
import { LockScreen } from "./components/LockScreen";
import { CompareDialog } from "./components/CompareDialog";
import { applyAppearance } from "./lib/appearance";
import { startDotAnimation } from "./lib/dotAnimation";

const BotsView = lazy(() =>
  import("./components/BotsView").then((module) => ({ default: module.BotsView })),
);
const McpView = lazy(() =>
  import("./components/McpView").then((module) => ({ default: module.McpView })),
);
const SkillsView = lazy(() =>
  import("./components/SkillsView").then((module) => ({ default: module.SkillsView })),
);
const ConnectionsView = lazy(() =>
  import("./components/ConnectionsView").then((module) => ({
    default: module.ConnectionsView,
  })),
);
const FleetView = lazy(() =>
  import("./components/FleetView").then((module) => ({ default: module.FleetView })),
);
const MissionsView = lazy(() =>
  import("./components/MissionsView").then((module) => ({ default: module.MissionsView })),
);
const DocumentsView = lazy(() =>
  import("./components/DocumentsView").then((module) => ({
    default: module.DocumentsView,
  })),
);

const StudioView = lazy(() =>
  import("./components/StudioView").then((module) => ({
    default: module.StudioView,
  })),
);
const AutomationsView = lazy(() =>
  import("./components/AutomationsView").then((module) => ({
    default: module.AutomationsView,
  })),
);
const ConversationView = lazy(() =>
  import("./components/ConversationView").then((module) => ({
    default: module.ConversationView,
  })),
);
const CostsView = lazy(() =>
  import("./components/CostsView").then((module) => ({ default: module.CostsView })),
);
const SettingsView = lazy(() =>
  import("./components/SettingsView").then((module) => ({ default: module.SettingsView })),
);
const SubagentPanel = lazy(() =>
  import("./components/SubagentPanel").then((module) => ({
    default: module.SubagentPanel,
  })),
);
const TerminalPanel = lazy(() =>
  import("./components/TerminalPanel").then((module) => ({
    default: module.TerminalPanel,
  })),
);
import { normalizeEffort, useAppStore } from "./store/app";
import { PluginViewSlot } from "./components/PluginSlot";
import { loadPluginViews } from "./lib/pluginUi";
import "./pluginUi.css";
import { useAutomationsStore } from "./store/automations";
import { useChatStore } from "./store/chat";
import { useCostStore } from "./store/costs";
import { useFleetStore } from "./store/fleet";
import { useSubagentsStore } from "./store/subagents";
import { useTasksStore } from "./store/tasks";
import { usePreviewStore } from "./store/preview";
import { useTerminalStore } from "./store/terminal";
import { useWorkspaceStore } from "./store/workspace";
import { useLockStore } from "./store/lock";
import { useShortcutsStore } from "./store/shortcuts";
import { SHORTCUT_ACTIONS, comboFromEvent } from "./lib/shortcuts";
import { attachVoiceStreaming, detachVoiceStreaming, useVoiceStore } from "./store/voice";
import { fetchAppInfo, inTauri } from "./lib/tauri";
import { translate } from "./i18n";

let chatInitialized = false;

export default function App() {
  const theme = useAppStore((state) => state.theme);
  const locale = useAppStore((state) => state.locale);
  const panelOpen = useAppStore((state) => state.panelOpen);
  const view = useAppStore((state) => state.view);
  const memoryOpen = useAppStore((state) => state.memoryOpen);
  const setMemoryOpen = useAppStore((state) => state.setMemoryOpen);
  const dotsMemoryOpen = useAppStore((state) => state.dotsMemoryOpen);
  const setDotsMemoryOpen = useAppStore((state) => state.setDotsMemoryOpen);
  const webOpen = useAppStore((state) => state.webOpen);
  const setWebOpen = useAppStore((state) => state.setWebOpen);
  const sidebarCollapsed = useAppStore((state) => state.sidebarCollapsed);
  const setAppInfo = useAppStore((state) => state.setAppInfo);
  const setRuntime = useAppStore((state) => state.setRuntime);
  const setPanelTab = useAppStore((state) => state.setPanelTab);
  const [closePrompt, setClosePrompt] = useState<number | null>(null);
  const lockReady = useLockStore((state) => state.ready);
  const lockLocked = useLockStore((state) => state.locked);
  const lockStatus = useLockStore((state) => state.status);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  // Animations légères des avatars (ordonnanceur unique, transitions HTML).
  useEffect(() => startDotAnimation(), []);

  useEffect(() => {
    let cancelled = false;
    fetchAppInfo().then((info) => {
      if (cancelled) return;
      setAppInfo(info);
      setRuntime(info ? "tauri" : "browser");
    });
    return () => {
      cancelled = true;
    };
  }, [setAppInfo, setRuntime]);

  // Écoute des événements de streaming (une seule fois par fenêtre).
  useEffect(() => {
    if (!inTauri()) return;
    // Lecture Piper au fil de l'eau (autoRead ou mode conversation). Attaché
    // avec les écouteurs pour survivre au double montage de StrictMode.
    attachVoiceStreaming();
    const listeners = Promise.all([
      listen<TokenPayload>(IPC_EVENTS.chatToken, (event) =>
        useChatStore.getState().onToken(event.payload),
      ),
      listen<TokenPayload>(IPC_EVENTS.chatThinking, (event) =>
        useChatStore.getState().onThinking(event.payload),
      ),
      listen<DonePayload>(IPC_EVENTS.chatDone, (event) =>
        useChatStore.getState().onDone(event.payload),
      ),
      listen<ChatErrorPayload>(IPC_EVENTS.chatError, (event) =>
        useChatStore.getState().onError(event.payload),
      ),
      listen<ToolCallRecord>(IPC_EVENTS.chatTool, (event) =>
        useChatStore.getState().onTool(event.payload),
      ),
      listen<ToolApproval>(IPC_EVENTS.chatApproval, (event) =>
        useChatStore.getState().onApproval(event.payload),
      ),
      listen<AgentBudget>(IPC_EVENTS.chatBudget, (event) =>
        useChatStore.getState().onBudget(event.payload),
      ),
      listen<AgentCheckpoint>(IPC_EVENTS.checkpointCreated, (event) =>
        useChatStore.getState().onCheckpoint(event.payload),
      ),
      listen<SubagentView>(IPC_EVENTS.subagentUpdate, (event) =>
        useSubagentsStore.getState().apply(event.payload),
      ),
      listen<AutomationRun>(IPC_EVENTS.automationRun, (event) =>
        useAutomationsStore.getState().applyRun(event.payload),
      ),
      listen<AutomationRecord>(IPC_EVENTS.automationUpdate, (event) =>
        useAutomationsStore.getState().applyAutomation(event.payload),
      ),
      listen<BackgroundTaskView>(IPC_EVENTS.backgroundUpdate, (event) =>
        useTasksStore.getState().apply(event.payload),
      ),
      listen<BrowserPreviewPayload>(IPC_EVENTS.browserPreview, (event) => {
        usePreviewStore.getState().setUrl(event.payload.url);
        if (event.payload.url) setPanelTab("preview");
      }),
      listen<number>(IPC_EVENTS.closeRequested, (event) => setClosePrompt(event.payload)),
      listen<VoiceStatePayload>(IPC_EVENTS.voiceState, (event) =>
        useVoiceStore.getState().onState(event.payload),
      ),
      listen<VoiceTranscriptPayload>(IPC_EVENTS.voiceTranscript, (event) =>
        useVoiceStore.getState().onTranscript(event.payload),
      ),
      listen<VoiceLevelPayload>(IPC_EVENTS.voiceLevel, (event) =>
        useVoiceStore.getState().onLevel(event.payload),
      ),
      listen(IPC_EVENTS.costUpdate, () => void useCostStore.getState().refresh()),
    ]);
    return () => {
      detachVoiceStreaming();
      void listeners.then((unlisten) => unlisten.forEach((fn) => fn()));
    };
  }, [setPanelTab]);

  // Préférences globales (apparence, Entrée, lecture auto, raccourcis).
  useEffect(() => {
    if (!inTauri()) return;
    let cancelled = false;
    void invoke<Record<string, string>>("get_settings")
      .then((settings) => {
        if (cancelled) return;
        applyAppearance(settings);
        useAppStore.getState().setPreferences({
          enterToSend: settings["general.enterToSend"] !== "false",
          autoRead: settings["voice.autoRead"] === "true",
        });
        useAppStore.getState().setEffort(normalizeEffort(settings["agent.effort"]));
        useAppStore.getState().setGalleryEnabled(settings["plugins.galleryEnabled"] !== "false");
        useAppStore.getState().setHomeDashboard(settings["appearance.homeDashboard"] !== "false");
        useShortcutsStore.getState().setFromSettings(settings);
        // Démarrage explicite seulement : jamais de micro ouvert par défaut.
        if (settings["voice.conversationAutostart"] === "true") {
          void useVoiceStore.getState().start();
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  // Vues UI fournies par les plugins installés (chargées dynamiquement).
  useEffect(() => {
    let cancelled = false;
    void loadPluginViews().then((views) => {
      if (!cancelled) useAppStore.getState().setPluginViews(views);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  // Vérification automatique des mises à jour (1×/24 h, désactivable).
  useEffect(() => {
    if (!inTauri()) return;
    let cancelled = false;
    void invoke<Record<string, string>>("get_settings")
      .then((settings) => {
        if (cancelled || settings["update.auto"] === "false") return;
        const last = Number(settings["update.lastAutoCheck"] ?? 0);
        if (Number.isFinite(last) && Date.now() - last < 86_400_000) return;
        void invoke<UpdateInfo>("check_update", { force: false })
          .then((info) => {
            if (cancelled) return;
            useAppStore.getState().setPendingUpdate(info.available ? info : null);
            void invoke("set_setting", {
              key: "update.lastAutoCheck",
              value: String(Date.now()),
            }).catch(() => undefined);
          })
          .catch(() => undefined);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  // Chargement initial des sessions et des modèles.
  useEffect(() => {
    if (chatInitialized) return;
    chatInitialized = true;
    void useChatStore.getState().init();
    void useWorkspaceStore.getState().load();
    void useSubagentsStore.getState().load();
    void useTasksStore.getState().load();
    void usePreviewStore.getState().load();
    void useVoiceStore.getState().refresh();
    void useCostStore.getState().refresh();
  }, []);

  // Raccourcis clavier globaux (remappables dans Réglages → Raccourcis).
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (useLockStore.getState().locked || event.repeat) return;
      const combo = comboFromEvent(event);
      if (!combo) return;
      const bindings = useShortcutsStore.getState().bindings;
      const action = SHORTCUT_ACTIONS.find((entry) => bindings[entry.id] === combo)?.id;
      if (!action) return;
      const store = useAppStore.getState();
      const prevent = () => event.preventDefault();
      switch (action) {
        case "settings":
          prevent();
          store.setView("settings");
          break;
        case "palette":
          prevent();
          store.setPaletteOpen(!store.paletteOpen);
          break;
        case "composer":
          if (document.activeElement?.closest(".terminal-panel")) return;
          prevent();
          document.getElementById("composer-input")?.focus();
          break;
        case "resume":
          prevent();
          void useChatStore.getState().resume();
          break;
        case "terminal": {
          prevent();
          const terminal = useTerminalStore.getState();
          const visible = terminal.open && !terminal.collapsed && store.view === "chat";
          if (!visible) {
            // Le panneau terminal n'est affiché que dans la vue chat : on y
            // bascule si nécessaire pour que le raccourci fonctionne partout.
            if (store.view !== "chat") store.setView("chat");
            if (terminal.collapsed) terminal.setCollapsed(false);
            terminal.setOpen(true);
            window.setTimeout(() => {
              const id = useTerminalStore.getState().activeId;
              if (id) {
                void import("./components/TerminalPanel").then((module) =>
                  module.focusTerminal(id),
                );
              }
            }, 180);
          } else {
            terminal.setOpen(false);
            document.getElementById("composer-input")?.focus();
          }
          break;
        }
        case "modelPicker":
          prevent();
          store.setModelPickerOpen(!store.modelPickerOpen);
          break;
        case "newChat":
          prevent();
          if (store.view === "fleet") {
            useFleetStore.getState().setMissionOpen(true);
          } else {
            void useChatStore.getState().newChat();
            document.getElementById("composer-input")?.focus();
          }
          break;
        case "search":
          prevent();
          if (store.sidebarCollapsed) store.toggleSidebar();
          window.dispatchEvent(new Event("glm:focus-search"));
          break;
        case "compare":
          prevent();
          store.setCompareOpen(true);
          break;
        case "lock":
          prevent();
          useLockStore.getState().lock();
          break;
        case "bots":
          prevent();
          store.setView(store.view === "bots" ? "chat" : "bots");
          break;
        case "memory":
          prevent();
          store.setMemoryOpen(!store.memoryOpen);
          break;
        case "mcp":
          prevent();
          store.setView("mcp");
          break;
        case "skills":
          prevent();
          store.setView("skills");
          break;
        case "web":
          prevent();
          store.setWebOpen(true);
          break;
        case "connections":
          prevent();
          store.setView("connections");
          break;
        case "fleet":
          prevent();
          store.setView("fleet");
          break;
        case "tasksPanel":
          prevent();
          store.togglePanel("tasks");
          break;
        case "studio":
          prevent();
          store.setView(store.view === "studio" ? "chat" : "studio");
          break;
        case "automations":
          prevent();
          store.setView("automations");
          break;
        case "previewPanel":
          prevent();
          store.togglePanel("preview");
          break;
        case "conversation":
          prevent();
          store.setView("conversation");
          break;
        default:
          break;
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    if (inTauri()) {
      void useLockStore.getState().init();
    } else {
      useLockStore.setState({ ready: true, locked: false });
    }
  }, []);

  // Verrouillage automatique après inactivité (si activé).
  useEffect(() => {
    if (!lockStatus?.enabled || lockLocked) return;
    let lastActivity = Date.now();
    const timeoutMs = Math.max(1, lockStatus.idleMinutes) * 60_000;
    const onActivity = () => {
      lastActivity = Date.now();
    };
    const events: Array<keyof WindowEventMap> = ["pointerdown", "keydown", "wheel", "touchstart"];
    events.forEach((event) => window.addEventListener(event, onActivity, { passive: true }));
    const timer = window.setInterval(() => {
      if (Date.now() - lastActivity >= timeoutMs) {
        useLockStore.getState().lock();
      }
    }, 10_000);
    return () => {
      events.forEach((event) => window.removeEventListener(event, onActivity));
      window.clearInterval(timer);
    };
  }, [lockStatus, lockLocked]);

  if (inTauri() && !lockReady) {
    return <div className="app-lock-loading" aria-busy="true" />;
  }
  if (lockLocked) {
    return <LockScreen />;
  }

  return (
    <div
      className="app-shell"
      data-panel={panelOpen || undefined}
      data-sidebar={sidebarCollapsed ? "collapsed" : "expanded"}
    >
      <Sidebar />
      <main className="app-main">
        <Topbar />
        <ErrorBanner />
        <Suspense
          fallback={
            <div className="view-loading" role="status">
              Chargement…
            </div>
          }
        >
          {view === "bots" ? (
            <BotsView />
          ) : view === "mcp" ? (
            <McpView />
          ) : view === "skills" ? (
            <SkillsView />
          ) : view === "connections" ? (
            <ConnectionsView />
          ) : view === "fleet" ? (
            <FleetView />
          ) : view === "missions" ? (
            <MissionsView />
          ) : view === "documents" ? (
            <DocumentsView />
          ) : view === "images" ? (
            <PluginViewSlot viewId="images" />
          ) : view === "costs" ? (
            <CostsView />
          ) : view === "studio" ? (
            <StudioView />
          ) : view === "automations" ? (
            <AutomationsView />
          ) : view === "conversation" ? (
            <ConversationView />
          ) : view === "settings" ? (
            <SettingsView />
          ) : (
            <>
              <div className="chat-stage">
                <ChatView />
                <Suspense fallback={null}>
                  <SubagentPanel />
                </Suspense>
              </div>
              <Composer />
            </>
          )}
        </Suspense>
        <Suspense fallback={null}>
          <TerminalPanel hidden={view !== "chat"} />
        </Suspense>
      </main>
      <SidePanel />
      <DoctorDialog />
      <CompareDialog />
      <Palette />
      <ApprovalDialog />
      <UserMemoryPanel open={memoryOpen} onClose={() => setMemoryOpen(false)} />
      <MemoryDialog open={dotsMemoryOpen} onClose={() => setDotsMemoryOpen(false)} />
      <WebDialog open={webOpen} onClose={() => setWebOpen(false)} />
      <TaskToasts />
      {closePrompt !== null && (
        <div
          className="modal-backdrop"
          role="presentation"
          onClick={(event) => {
            if (event.target === event.currentTarget) {
              setClosePrompt(null);
            }
          }}
        >
          <div
            className="modal modal--small"
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="close-title"
          >
            <header className="modal-header">
              <h2 id="close-title">{translate(locale, "close.title")}</h2>
            </header>
            <div className="modal-body">
              <p className="modal-text">
                {translate(locale, "close.message", { count: closePrompt })}
              </p>
              <div className="modal-actions">
                <button
                  type="button"
                  className="button button--ghost"
                  onClick={() => setClosePrompt(null)}
                >
                  {translate(locale, "close.stay")}
                </button>
                <button
                  type="button"
                  className="button button--ghost"
                  onClick={() => invoke("quit_app", { cancelTasks: true })}
                >
                  {translate(locale, "close.cancel")}
                </button>
                <button
                  type="button"
                  className="button button--primary"
                  onClick={() => invoke("quit_app", { cancelTasks: false })}
                >
                  {translate(locale, "close.daemon")}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
