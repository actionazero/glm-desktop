import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import type {
  ChatErrorPayload,
  DonePayload,
  TokenPayload,
} from "@glm/shared";
import { IPC_EVENTS } from "@glm/shared";
import { Sidebar } from "./components/Sidebar";
import { Topbar } from "./components/Topbar";
import { ChatView } from "./components/ChatView";
import { Composer } from "./components/Composer";
import { ErrorBanner } from "./components/ErrorBanner";
import { BotsView } from "./components/BotsView";
import { FleetView } from "./components/FleetView";
import { McpView } from "./components/McpView";
import { SkillsView } from "./components/SkillsView";
import { SidePanel } from "./components/SidePanel";
import { DoctorDialog } from "./components/DoctorDialog";
import { MemoryDialog } from "./components/MemoryDialog";
import { WebDialog } from "./components/WebDialog";
import { useAppStore } from "./store/app";
import { useChatStore } from "./store/chat";
import { useFleetStore } from "./store/fleet";
import { fetchAppInfo, inTauri } from "./lib/tauri";

let chatInitialized = false;

export default function App() {
  const theme = useAppStore((state) => state.theme);
  const locale = useAppStore((state) => state.locale);
  const panelOpen = useAppStore((state) => state.panelOpen);
  const view = useAppStore((state) => state.view);
  const memoryOpen = useAppStore((state) => state.memoryOpen);
  const setMemoryOpen = useAppStore((state) => state.setMemoryOpen);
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
    ]);
    return () => {
      void listeners.then((unlisten) => unlisten.forEach((fn) => fn()));
    };
  }, []);

  // Chargement initial des sessions et des modèles.
  useEffect(() => {
    if (chatInitialized) return;
    chatInitialized = true;
    void useChatStore.getState().init();
  }, []);

  // Ctrl+L : ramène le focus dans le composer (comme la barre d'adresse).
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (!(event.ctrlKey || event.metaKey)) return;
      const key = event.key.toLowerCase();
      if (key === "l") {
        event.preventDefault();
        document.getElementById("composer-input")?.focus();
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
        {view === "bots" ? (
          <BotsView />
        ) : view === "mcp" ? (
          <McpView />
        ) : view === "skills" ? (
          <SkillsView />
        ) : view === "fleet" ? (
          <FleetView />
        ) : (
          <>
            <ChatView />
            <Composer />
          </>
        )}
      </main>
      <SidePanel />
      <DoctorDialog />
      <MemoryDialog
        open={memoryOpen}
        onClose={() => setMemoryOpen(false)}
      />
      <WebDialog open={webOpen} onClose={() => setWebOpen(false)} />
    </div>
  );
}
