import { getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { loadSettings } from "./settings";
import { createStore, useStore } from "./store";

// Updates: checked once at start and every few hours, against latest.json on
// the newest GitHub release. With automatic updates on (the default) a new
// version is installed right away; else the panel shows a bar to install it.

export type UpdateState =
  | { stage: "none" }
  | { stage: "checking" }
  | { stage: "latest" }
  | { stage: "check_failed"; error: string }
  | { stage: "ready"; version: string }
  | { stage: "installing"; version: string; percent: number | null }
  | { stage: "failed"; version: string; error: string };

const store = createStore<UpdateState>({ stage: "none" });
let pending: Update | null = null;

const EVERY_MS = 6 * 60 * 60 * 1000;

export function startUpdateChecks() {
  void look();
  setInterval(() => void look(), EVERY_MS);
}

async function look() {
  if (store.get().stage === "installing") return;
  try {
    const update = await check();
    if (!update) return;
    pending = update;
    store.set({ stage: "ready", version: update.version });
    if ((await loadSettings()).settings.auto_update) await installUpdate();
  } catch {
    // Offline, or no release yet: try again later, silently.
  }
}

/** The "Check for updates" button: like the background check, but says how it went. */
export async function checkNow() {
  const stage = store.get().stage;
  if (stage === "installing" || stage === "checking") return;
  if (stage === "ready") return;
  store.set({ stage: "checking" });
  try {
    const update = await check();
    pending = update;
    store.set(update ? { stage: "ready", version: update.version } : { stage: "latest" });
  } catch (e) {
    store.set({ stage: "check_failed", error: String(e) });
  }
}

/** Downloads the update, installs it and restarts the app. */
export async function installUpdate() {
  const update = pending;
  if (!update) return;
  let total = 0;
  let done = 0;
  store.set({ stage: "installing", version: update.version, percent: null });
  try {
    await update.downloadAndInstall((event) => {
      if (event.event === "Started") total = event.data.contentLength ?? 0;
      if (event.event === "Progress") {
        done += event.data.chunkLength;
        store.set({ stage: "installing", version: update.version, percent: total ? Math.round((done / total) * 100) : null });
      }
    });
    await relaunch();
  } catch (e) {
    store.set({ stage: "failed", version: update.version, error: String(e) });
  }
}

const version = getVersion().catch(() => "");

/** This app's version, e.g. "0.1.2". */
export function appVersion(): Promise<string> {
  return version;
}

export function useUpdate(): UpdateState {
  return useStore(store);
}
