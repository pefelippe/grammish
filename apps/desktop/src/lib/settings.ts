import { listen } from "@tauri-apps/api/event";
import { use } from "react";
import { commands } from "./commands";
import { createStore, useStore } from "./store";
import type { Lang, Settings, Tone } from "./types";

// The person's settings, saved by the Rust side (client.rs), and the
// interface language they resolve to. Loaded once at startup; every change
// goes through the actions below, which save first and then update the store.

export interface SettingsState {
  settings: Settings;
  lang: Lang;
}

const DEFAULTS: SettingsState = {
  settings: {
    tone: "neutral",
    provider: "",
    model: "",
    keys: {},
    ui_language: "",
    ai_language: "",
    overlay: true,
    spelling_only: false,
    auto_update: true,
    start_with_pc: false,
    meetings: { enabled: false, auto_start: true, captions: true, vault: "", folder: "Meeting Notes", answers: false, web_search: false, background: "", language: "" },
    dictation: { enabled: true, write_in: "" },
  },
  lang: "en",
};

const store = createStore<SettingsState | null>(null);
let ready: Promise<SettingsState> | null = null;

function apply(state: SettingsState) {
  document.documentElement.lang = state.lang;
  store.set(state);
  return state;
}

/** Starts loading the settings. Call once, before the first render. */
export function loadSettings(): Promise<SettingsState> {
  ready ??= Promise.all([commands.getSettings(), commands.getUiLanguage()])
    .then(([settings, lang]) => apply({ settings, lang }))
    .catch(() => apply(DEFAULTS));
  return ready;
}

/** The settings as loaded so far, outside React. */
export const currentSettings = () => store.get()?.settings;

/** The current settings. Suspends until they are first loaded. */
export function useSettings(): SettingsState {
  return useStore(store) ?? use(loadSettings());
}

/** The interface language, or English while the settings load. */
export function useLang(): Lang {
  return useStore(store)?.lang ?? "en";
}

async function update(saved: Settings) {
  const prev = store.get();
  const lang = prev && prev.settings.ui_language === saved.ui_language ? prev.lang : await commands.getUiLanguage();
  return apply({ settings: saved, lang }).settings;
}

/** Saves all settings. Rejects with the Rust side's message when invalid. */
export async function saveSettings(next: Settings): Promise<Settings> {
  return update(await commands.saveSettings(next));
}

/** Changes only the tone (the panel's quick switch). */
export async function setTone(tone: Tone): Promise<Settings> {
  return update(await commands.setTone(tone));
}

let syncing = false;

/** Follows settings saved in another window (the panel saves, the captions window reads). */
export function startSettingsSync() {
  if (syncing) return;
  syncing = true;
  void listen<Settings>("settings", (e) => {
    void update(e.payload);
  });
}
