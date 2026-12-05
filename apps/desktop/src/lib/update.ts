import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { createStore, useStore } from "./store";

// Updates: checked once at start and every few hours, against latest.json on
// the newest GitHub release. The panel shows a bar when one is ready.

export type UpdateState =
  | { stage: "none" }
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
  } catch {
    // Offline, or no release yet: try again later, silently.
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

export function useUpdate(): UpdateState {
  return useStore(store);
}
