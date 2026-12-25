import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  define: {
    "process.env.NODE_ENV": JSON.stringify("production"),
  },
  build: {
    outDir: "../../plugins-optionnels/gallery/ui/build",
    emptyOutDir: false,
    sourcemap: false,
    cssCodeSplit: true,
    lib: {
      entry: "src/mount.tsx",
      formats: ["es"],
      fileName: () => "gallery.js",
      cssFileName: "gallery",
    },
    rollupOptions: {
      output: { inlineDynamicImports: true },
    },
  },
});
