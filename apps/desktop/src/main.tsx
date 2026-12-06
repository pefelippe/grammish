import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { StrictMode, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Popover } from "./overlay/Popover";
import { SelectionCard } from "./overlay/SelectionCard";
import { Underlines } from "./overlay/Underlines";
import { startOverlayBridge, startSelectionBridge } from "./lib/overlay";
import { startEventBridge } from "./lib/events";
import { startLocalBridge } from "./lib/local";
import { loadSettings } from "./lib/settings";
import { startUpdateChecks } from "./lib/update";
import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/fraunces/400.css";
import "@fontsource/jetbrains-mono/500.css";
import "./styles.css";

// One bundle, three windows: the panel, and the two laid over other apps
// (src-tauri/src/overlay.rs). Each starts only what it needs, outside React,
// before the first render, so components only read stores.
function boot(label: string): ReactNode {
  if (label === "selection") {
    document.documentElement.classList.add("see-through");
    startSelectionBridge();
    loadSettings();
    return <SelectionCard />;
  }
  if (label === "overlay" || label === "popover") {
    document.documentElement.classList.add("see-through");
    startOverlayBridge(label);
    if (label === "overlay") return <Underlines />;
    loadSettings(); // the popover speaks the app's language
    return <Popover />;
  }
  startEventBridge();
  startLocalBridge();
  loadSettings();
  startUpdateChecks();
  return <App />;
}

createRoot(document.getElementById("root")!).render(<StrictMode>{boot(getCurrentWebviewWindow().label)}</StrictMode>);
