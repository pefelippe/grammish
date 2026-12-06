import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { createStore, useStore } from "./store";
import type { Kind, RewriteResult } from "./types";
import { commands, settle, type Result } from "./commands";
import { loadSettings } from "./settings";

// The windows laid over other apps (src-tauri/src/overlay.rs): the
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

// The selection window: a "Review" button by the selected text, which grows
// into a card with a rewrite that can replace the selection.

export interface SelectionView {
  app: string;
  text: string;
  mode: "chip" | "card";
}

export interface SelectionState {
  view: SelectionView | null;
  /** The rewrite of the selected text, started when the card opens. */
  rewrite: Promise<Result<RewriteResult>> | null;
  error: string;
  replacing: boolean;
}

export const selectionStore = createStore<SelectionState>({ view: null, rewrite: null, error: "", replacing: false });

function rewriteOf(view: SelectionView): Promise<Result<RewriteResult>> {
  return settle(loadSettings().then((s) => commands.rewrite(view.text, view.app, s.settings.tone)));
}

/** Listens to Rust for the selection window. Call once, before the first render. */
export function startSelectionBridge() {
  const win = getCurrentWebviewWindow();
  win.listen<SelectionView>("selection:show", (e) =>
    selectionStore.set((s) => {
      const view = e.payload;
      const same = s.view?.text === view.text;
      const rewrite = view.mode === "card" ? (same && s.rewrite) || rewriteOf(view) : null;
      return { view, rewrite, error: same ? s.error : "", replacing: same && s.replacing };
    }),
  );
  win.listen("selection:hide", () => selectionStore.set({ view: null, rewrite: null, error: "", replacing: false }));
  win.listen<{ error: string }>("selection:result", (e) =>
    selectionStore.set((s) => ({ ...s, replacing: false, error: e.payload.error })),
  );
}

export function expandSelection() {
  void invoke("expand_selection");
}

export function closeSelection() {
  void invoke("close_selection");
}

export function replaceSelection(text: string) {
  selectionStore.set((s) => ({ ...s, replacing: true, error: "" }));
  void invoke("replace_selection", { text });
}

export const useSelection = () => useStore(selectionStore);
