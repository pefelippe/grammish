import { listen } from "@tauri-apps/api/event";
import { createStore, useStore } from "./store";
import type { PauseEvent, StatusEvent, SuggestionsEvent } from "./types";

// The checker (src-tauri/src/checker.rs) pushes its state as Tauri events.
// They are received here, outside React, from the moment the app starts, so
// none is lost while the panel is still loading.

/** A suggestions event plus a sequence number, so the UI can tell two results apart. */
export type CheckResult = SuggestionsEvent & { seq: number };

export const statusStore = createStore<StatusEvent>({ state: "watching", message: "" });
export const resultStore = createStore<CheckResult | null>(null);
export const pauseStore = createStore<PauseEvent>({ paused: false, until_ms: null });

let started = false;
let seq = 0;

/** Starts listening. Call once, before the first render. */
export function startEventBridge() {
  if (started) return;
  started = true;
  listen<StatusEvent>("status", (e) => statusStore.set(e.payload));
  listen<SuggestionsEvent>("suggestions", (e) => resultStore.set({ ...e.payload, seq: ++seq }));
  listen<PauseEvent>("pause", (e) => pauseStore.set(e.payload));
}

export const useStatus = () => useStore(statusStore);
export const useResult = () => useStore(resultStore);
export const usePause = () => useStore(pauseStore);
