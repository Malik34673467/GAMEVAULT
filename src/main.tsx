import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { MiniMirror } from "./components/mirror/MiniMirror";
import { hasBackend, isMiniWindow } from "./lib/api";
import "./styles/index.css";

// Frontend errors go into the same diagnostic log as the backend.
if (hasBackend) {
  void import("@tauri-apps/plugin-log").then(({ error }) => {
    window.addEventListener("error", (e) => void error(`[ui] ${e.message}`));
    window.addEventListener("unhandledrejection", (e) => void error(`[ui] unhandled: ${String(e.reason)}`));
  });
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {isMiniWindow ? <MiniMirror /> : <App />}
  </StrictMode>,
);
