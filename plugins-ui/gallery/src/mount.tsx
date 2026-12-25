import { createRoot } from "react-dom/client";
import "./styles/gallery.css";
import { GalleryView } from "./components/GalleryView";
import { SettingsImages } from "./components/settings/SettingsImages";
import { applyPluginHost, type PluginHostApi } from "./host";

export interface PluginMountHost extends PluginHostApi {
  slot?: string;
}

export function mount(container: HTMLElement, host: PluginMountHost) {
  applyPluginHost(host);
  const root = createRoot(container);
  const render = (api: PluginMountHost) => {
    root.render(api.slot === "settings" ? <SettingsImages /> : <GalleryView />);
  };
  render(host);
  return {
    update(next: PluginMountHost) {
      applyPluginHost(next);
      render(next);
    },
    unmount() {
      root.unmount();
    },
  };
}
