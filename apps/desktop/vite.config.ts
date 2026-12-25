import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";

function pluginGalleryDevAssets(): Plugin {
  const middlewares: Array<{ path: string; type: string; file: string }> = [
    { path: "/@glm-plugin/gallery.js", type: "text/javascript", file: "gallery.js" },
    { path: "/@glm-plugin/gallery.css", type: "text/css", file: "mount.css" },
  ];
  return {
    name: "glm-plugin-gallery-dev",
    async configureServer(server) {
      const fsModule = "node:fs";
      const urlModule = "node:url";
      const { readFileSync } = (await import(/* @vite-ignore */ fsModule)) as {
        readFileSync: (path: string) => Uint8Array;
      };
      const { fileURLToPath } = (await import(/* @vite-ignore */ urlModule)) as {
        fileURLToPath: (url: URL) => string;
      };
      const root = fileURLToPath(
        new URL("../../plugins-optionnels/gallery/ui/build/", import.meta.url),
      );
      for (const entry of middlewares) {
        server.middlewares.use(entry.path, (_request, response, next) => {
          try {
            response.setHeader("Content-Type", entry.type);
            response.end(readFileSync(root + entry.file));
          } catch {
            next();
          }
        });
      }
    },
  };
}

// Tauri attend un port fixe et n'aime pas que Vite efface l'écran.
export default defineConfig({
  plugins: [react(), pluginGalleryDevAssets()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    host: "127.0.0.1",
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    target: "es2021",
    sourcemap: false,
    chunkSizeWarningLimit: 900,
  },
});
