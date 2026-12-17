import { createRoot } from "react-dom/client";
import { App } from "./App";
import { ErrorBoundary } from "./ErrorBoundary";
import { initializePreferences, persistence } from "../state/config";
import { startRuntime } from "../runtime/start";
// The game's own fonts, bundled with it (OFL), so text looks the same on
// every system and browser (the user's request of 2026-12-15).
import "@fontsource-variable/inter/wght.css";
import "@fontsource-variable/inter/wght-italic.css";
import "@fontsource-variable/jetbrains-mono/wght.css";
import "@radix-ui/themes/styles.css";
import "../styles/global.css";

initializePreferences();
createRoot(document.getElementById("overlay")!).render(
  <ErrorBoundary>
    <App />
  </ErrorBoundary>,
);
startRuntime(document.getElementById("arena") as HTMLCanvasElement);
window.addEventListener("pagehide", () => persistence.flush());
