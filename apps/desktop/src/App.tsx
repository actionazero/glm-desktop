import { lazy, Suspense, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AgentBudget,
  AgentCheckpoint,
  SubagentView,
  ChatErrorPayload,
  DonePayload,
  TokenPayload,
  ToolApproval,
  ToolCallRecord,
  UpdateInfo,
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
import { WebDialog } from "./components/WebDialog";
import { SettingsView } from "./components/SettingsView";
import { applyAppearance } from "./lib/appearance";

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
import { useAppStore } from "./store/app";
import { useChatStore } from "./store/chat";
import { useFleetStore } from "./store/fleet";
import { useSubagentsStore } from "./store/subagents";
import { useTerminalStore } from "./store/terminal";
import { useWorkspaceStore } from "./store/workspace";
import { fetchAppInfo, inTauri } from "./lib/tauri";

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

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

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
    ]);
    return () => {
      void listeners.then((unlisten) => unlisten.forEach((fn) => fn()));
    };
  }, []);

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
      })
      .catch(() => undefined);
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
            useAppStore
              .getState()
              .setPendingUpdate(info.available ? info : null);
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
  }, []);

  // Ctrl+L : ramène le focus dans le composer (comme la barre d'adresse).
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (!(event.ctrlKey || event.metaKey)) return;
      const key = event.key.toLowerCase();
      if (key === ",") {
        event.preventDefault();
        useAppStore.getState().setView("settings");
      } else if (key === "`" || event.code === "Backquote") {
        event.preventDefault();
        const terminal = useTerminalStore.getState();
        if (!terminal.open) {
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
      } else if (key === "enter" && event.shiftKey) {
        event.preventDefault();
        void useChatStore.getState().resume();
      } else if (key === "l") {
        if (document.activeElement?.closest(".terminal-panel")) return;
        event.preventDefault();
        document.getElementById("composer-input")?.focus();
      } else if (key === "p" && event.shiftKey) {
        event.preventDefault();
        const store = useAppStore.getState();
        store.setModelPickerOpen(!store.modelPickerOpen);
      } else if (key === "b") {
        event.preventDefault();
        const store = useAppStore.getState();
        store.setView(store.view === "bots" ? "chat" : "bots");
      } else if (key === "m" && event.shiftKey) {
        event.preventDefault();
        useAppStore.getState().setView("mcp");
      } else if (key === "k" && event.shiftKey) {
        event.preventDefault();
        useAppStore.getState().setView("skills");
      } else if (key === "w" && event.shiftKey) {
        event.preventDefault();
        useAppStore.getState().setWebOpen(true);
      } else if (key === "c" && event.shiftKey) {
        event.preventDefault();
        useAppStore.getState().setView("connections");
      } else if (key === "f" && event.shiftKey) {
        event.preventDefault();
        useAppStore.getState().setView("fleet");
      } else if (key === "n" && event.shiftKey) {
        if (useAppStore.getState().view === "fleet") {
          event.preventDefault();
          useFleetStore.getState().setMissionOpen(true);
        }
      } else if (key === "m") {
        event.preventDefault();
        const store = useAppStore.getState();
        store.setMemoryOpen(!store.memoryOpen);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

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
          ) : view === "settings" ? (
            <SettingsView />
          ) : (
            <>
              <ChatView />
              <Suspense fallback={null}>
                <SubagentPanel />
              </Suspense>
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
      <ApprovalDialog />
      <UserMemoryPanel
        open={memoryOpen}
        onClose={() => setMemoryOpen(false)}
      />
      <MemoryDialog
        open={dotsMemoryOpen}
        onClose={() => setDotsMemoryOpen(false)}
      />
      <WebDialog open={webOpen} onClose={() => setWebOpen(false)} />
    </div>
  );
}
