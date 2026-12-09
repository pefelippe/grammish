import { listen } from "@tauri-apps/api/event";
import { commands } from "./commands";
import { createStore, useStore } from "./store";
import type { DownloadProgress, LocalStatus } from "./types";

// The model on this computer: which ones exist, which is downloaded, and the
// download in progress. Read from Rust on start and after each change, and
// kept current by the "model:progress" event.

export const localStore = createStore<LocalStatus | null>(null);

let started = false;

export function refreshLocal() {
  void commands.localStatus().then((s) => localStore.set(s), () => {});
}

/** Starts listening. Call once, before the first render. */
export function startLocalBridge() {
  if (started) return;
  started = true;
  refreshLocal();
  listen<DownloadProgress>("model:progress", (e) => {
    localStore.set((s) => (s ? { ...s, progress: e.payload, downloading: e.payload.state === "downloading" || e.payload.state === "verifying" ? s.downloading ?? s.selected : null } : s));
    if (e.payload.state !== "downloading") refreshLocal();
  });
}

export const useLocal = () => useStore(localStore);

export async function startDownload(id: string) {
  await commands.downloadModel(id);
  refreshLocal();
}

export const gb = (bytes: number) => (bytes / 1e9).toLocaleString(document.documentElement.lang || undefined, { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/** "250 MB" or "2,5 GB", in the interface language. */
export const size = (bytes: number) => (bytes < 1e9 ? `${Math.round(bytes / 1e6)} MB` : `${gb(bytes)} GB`);
