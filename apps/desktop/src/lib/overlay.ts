import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { createStore, useStore } from "./store";
import type { Kind } from "./types";

// The two windows laid over other apps (src-tauri/src/overlay.rs): the
// underlines, and the popover with one suggestion. Rust moves them and sends
// what to draw; these stores hold it.

export interface ScreenRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** One underlined suggestion; rects are physical pixels inside the overlay window. */
export interface MarkView {
  id: number;
  kind: Kind;
  rects: ScreenRect[];
}

export interface PopoverView {
  id: number;
  kind: Kind;
  original: string;
  replacement: string;
  explanation: string;
  sentence: string;
}

/** The popover's suggestion, a sequence number (each opening starts clean), and an Accept error. */
export interface PopoverState {
  view: PopoverView | null;
  seq: number;
  error: string;
  applying: boolean;
}

export const marksStore = createStore<MarkView[]>([]);
export const popoverStore = createStore<PopoverState>({ view: null, seq: 0, error: "", applying: false });

/** Listens to Rust for this window. Call once, before the first render. */
export function startOverlayBridge(kind: "overlay" | "popover") {
  const win = getCurrentWebviewWindow();
  if (kind === "overlay") {
    win.listen<MarkView[]>("overlay:marks", (e) => marksStore.set(e.payload));
    return;
  }
  win.listen<PopoverView>("popover:show", (e) =>
    popoverStore.set((p) => ({ view: e.payload, seq: p.seq + 1, error: "", applying: false })),
  );
  win.listen<{ id: number; error: string }>("popover:result", (e) =>
    popoverStore.set((p) => (p.view?.id === e.payload.id ? { ...p, applying: false, error: e.payload.error } : p)),
  );
}

export function acceptSuggestion(id: number) {
  popoverStore.set((p) => ({ ...p, applying: true, error: "" }));
  void invoke("apply_suggestion", { id });
}

export function dismissSuggestion(id: number) {
  void invoke("dismiss_suggestion", { id });
}

export const useMarks = () => useStore(marksStore);
export const usePopover = () => useStore(popoverStore);
