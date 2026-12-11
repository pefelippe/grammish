import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { createStore, useStore } from "./store";
import type { Kind, RewriteResult, Tone } from "./types";
import { commands, settle, type Result } from "./commands";
import { currentSettings, setTone } from "./settings";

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

// The selection window: "Review" and "Translate" buttons by the selected
// text, which grow into a card with a rewrite that can replace the selection.

export interface SelectionView {
  app: string;
  text: string;
  mode: "chip" | "card";
}

/** Review rewrites in the tone; translate writes it in the other language. */
export type CardKind = "review" | "translate";
/** "auto": English for Portuguese text, Portuguese for English. */
export type TranslateTo = "auto" | "en" | "pt-BR";

export interface SelectionState {
  view: SelectionView | null;
  kind: CardKind;
  to: TranslateTo;
  /** The tone the card rewrites in: the saved one, changed from the card. */
  tone: Tone;
  /** Results already asked for this selection, by kind and target, so switching back does not ask again. */
  results: Partial<Record<string, Promise<Result<RewriteResult>>>>;
  error: string;
  replacing: boolean;
}

const EMPTY: SelectionState = { view: null, kind: "review", to: "auto", tone: "neutral", results: {}, error: "", replacing: false };
export const selectionStore = createStore<SelectionState>(EMPTY);

export const resultKey = (s: Pick<SelectionState, "kind" | "to" | "tone">) => (s.kind === "review" ? `review:${s.tone}` : `translate:${s.to}:${s.tone}`);

/** Starts the result for the card's current kind, unless it is already there. */
function withResult(s: SelectionState): SelectionState {
  const view = s.view;
  if (!view || view.mode !== "card") return s;
  const key = resultKey(s);
  if (s.results[key]) return s;
  const translate = s.kind === "translate" ? s.to : undefined;
  const result = settle(commands.rewrite(view.text, view.app, s.tone, translate));
  return { ...s, results: { ...s.results, [key]: result } };
}

/** Listens to Rust for the selection window. Call once, before the first render. */
export function startSelectionBridge() {
  const win = getCurrentWebviewWindow();
  win.listen<SelectionView>("selection:show", (e) =>
    selectionStore.set((s) => {
      const view = e.payload;
      const same = s.view?.text === view.text;
      const kept = same ? s : { ...EMPTY, kind: s.kind, tone: currentSettings()?.tone ?? s.tone };
      return withResult({ ...kept, view });
    }),
  );
  win.listen("selection:hide", () => selectionStore.set(EMPTY));
  win.listen<{ error: string }>("selection:result", (e) =>
    selectionStore.set((s) => ({ ...s, replacing: false, error: e.payload.error })),
  );
}

/** Grows the buttons into the card, open on `kind`. */
export function expandSelection(kind: CardKind) {
  selectionStore.set((s) => ({ ...s, kind, to: "auto" }));
  void invoke("expand_selection");
}

/** Switches the open card to review, or to translate toward `to`. */
export function showCard(kind: CardKind, to: TranslateTo = "auto") {
  selectionStore.set((s) => withResult({ ...s, kind, to, error: "" }));
}

/** Rewrites the card in another tone, and keeps it as the saved tone. */
export function setCardTone(tone: Tone) {
  selectionStore.set((s) => withResult({ ...s, tone, error: "" }));
  void setTone(tone);
}

/** Tells Rust how tall the card is, so its window fits it. */
export function fitSelection(height: number) {
  void invoke("fit_selection", { height });
}

export function closeSelection() {
  void invoke("close_selection");
}

export function replaceSelection(text: string) {
  selectionStore.set((s) => ({ ...s, replacing: true, error: "" }));
  void invoke("replace_selection", { text });
}

export const useSelection = () => useStore(selectionStore);
