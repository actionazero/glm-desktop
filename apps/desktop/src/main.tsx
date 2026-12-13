import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/inter";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/500.css";
import "katex/dist/katex.min.css";
import "@glm/ui/tokens.css";
import "./styles/global.css";
import "./styles/app.css";
import "./styles/chat.css";
import "./styles/studio.css";
import { installE2E } from "./lib/e2e";
import App from "./App";

installE2E();

const root = document.getElementById("root");
if (!root) throw new Error("Element #root introuvable");

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
