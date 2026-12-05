import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { startEventBridge } from "./lib/events";
import { loadSettings } from "./lib/settings";
import { startUpdateChecks } from "./lib/update";
import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/fraunces/400.css";
import "@fontsource/jetbrains-mono/500.css";
import "./styles.css";

// Outside React: listen to the checker's events and load the settings before
// the first render, so the panel only reads stores.
startEventBridge();
loadSettings();
startUpdateChecks();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
