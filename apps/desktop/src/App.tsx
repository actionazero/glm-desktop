import { useEffect } from "react";
import { Sidebar } from "./components/Sidebar";
import { Topbar } from "./components/Topbar";
import { ChatView } from "./components/ChatView";
import { Composer } from "./components/Composer";
import { SidePanel } from "./components/SidePanel";
import { DoctorDialog } from "./components/DoctorDialog";
import { useAppStore } from "./store/app";
import { fetchAppInfo } from "./lib/tauri";

export default function App() {
  const theme = useAppStore((state) => state.theme);
  const locale = useAppStore((state) => state.locale);
  const panelOpen = useAppStore((state) => state.panelOpen);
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

  return (
    <div
      className="app-shell"
      data-panel={panelOpen || undefined}
      data-sidebar={sidebarCollapsed ? "collapsed" : "expanded"}
    >
      <Sidebar />
      <main className="app-main">
        <Topbar />
        <ChatView />
        <Composer />
      </main>
      <SidePanel />
      <DoctorDialog />
    </div>
  );
}
