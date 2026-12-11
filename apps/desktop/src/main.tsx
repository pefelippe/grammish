import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { StrictMode, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Captions } from "./overlay/Captions";
import { Popover } from "./overlay/Popover";
import { SelectionCard } from "./overlay/SelectionCard";
import { Underlines } from "./overlay/Underlines";
import { startOverlayBridge, startSelectionBridge } from "./lib/overlay";
import { startEventBridge } from "./lib/events";
import { startLocalBridge } from "./lib/local";
import { startCaptionsBridge, startMeetingBridge } from "./lib/meeting";
import { loadSettings, startSettingsSync } from "./lib/settings";
import { startUpdateChecks } from "./lib/update";
import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/dm-sans/700.css";
import "@fontsource/jetbrains-mono/500.css";
import { DictationHud, startDictationBridge } from "./overlay/DictationHud";
import "./styles.css";

// One bundle, several windows: the panel, the ones laid over other apps
// (src-tauri/src/overlay.rs) and the meeting captions (src-tauri/src/meeting). Each starts only what it needs, outside React,
// before the first render, so components only read stores.
function boot(label: string): ReactNode {
  if (label === "captions") {
    document.documentElement.classList.add("see-through");
    startCaptionsBridge();
    loadSettings();
    startSettingsSync();
    return <Captions />;
  }
  if (label === "dictation") {
    document.documentElement.classList.add("see-through");
    startDictationBridge();
    loadSettings(); // the window speaks the app's language
    return <DictationHud />;
  }
  if (label === "selection") {
    document.documentElement.classList.add("see-through");
    startSelectionBridge();
    loadSettings();
    startSettingsSync(); // the card starts in the tone saved in the panel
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
  startMeetingBridge();
  loadSettings();
  startUpdateChecks();
  return <App />;
}

createRoot(document.getElementById("root")!).render(<StrictMode>{boot(getCurrentWebviewWindow().label)}</StrictMode>);
