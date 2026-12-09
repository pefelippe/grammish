import { invoke } from "@tauri-apps/api/core";
import type { DebugInfo, Lang, LocalStatus, MeetingModels, MeetingStatus, Personal, RecentNote, UsageRow, ProvidersResponse, RewriteResult, Settings, Tone } from "./types";

/** Typed wrappers over the Tauri commands registered in src-tauri/src/lib.rs. */
export const commands = {
  getSettings: () => invoke<Settings>("get_settings"),
  getUiLanguage: () => invoke<Lang>("get_ui_language"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  setTone: (tone: Tone) => invoke<Settings>("set_tone", { tone }),
  listProviders: () => invoke<ProvidersResponse>("list_providers"),
  rewrite: (text: string, appName: string, tone: Tone, translate?: "auto" | "en" | "pt-BR") =>
    invoke<RewriteResult>("rewrite", { text, appName, tone, translate: translate ?? null }),
  explain: (original: string, replacement: string, sentence: string) => invoke<string>("explain", { original, replacement, sentence }),
  listModels: (provider: string, key: string) => invoke<string[]>("list_models", { provider, key }),
  openKeyPage: (provider: string) => invoke<void>("open_key_page", { provider }),
  setPaused: (value: boolean, minutes?: number) => invoke<void>("set_paused", { value, minutes: minutes ?? null }),
  localStatus: () => invoke<LocalStatus>("local_status"),
  downloadModel: (id: string) => invoke<void>("download_model", { id }),
  cancelDownload: () => invoke<void>("cancel_download"),
  debugInfo: () => invoke<DebugInfo>("debug_info"),
  aiUsage: (sinceMs: number) => invoke<UsageRow[]>("ai_usage", { sinceMs }),
  personal: () => invoke<Personal>("personal"),
  addWord: (word: string) => invoke<Personal>("add_word", { word }),
  removeWord: (word: string) => invoke<Personal>("remove_word", { word }),
  setAppOff: (app: string, off: boolean) => invoke<Personal>("set_app_off", { app, off }),
  recordDismiss: (original: string, replacement: string) => invoke<void>("record_dismiss", { original, replacement }),
  forgetDismissed: () => invoke<Personal>("forget_dismissed"),
  meetingStatus: () => invoke<MeetingStatus>("meeting_status"),
  meetingModels: () => invoke<MeetingModels>("meeting_models"),
  meetingDownload: () => invoke<void>("meeting_download"),
  meetingCancelDownload: () => invoke<void>("meeting_cancel_download"),
  meetingToggle: () => invoke<MeetingStatus>("meeting_toggle"),
  meetingAnswerNow: () => invoke<boolean>("meeting_answer_now"),
  meetingHideCaptions: () => invoke<void>("meeting_hide_captions"),
  meetingShowCaptions: () => invoke<void>("meeting_show_captions"),
  meetingOpenNote: (path: string) => invoke<void>("meeting_open_note", { path }),
  meetingRecentNotes: () => invoke<RecentNote[]>("meeting_recent_notes"),
  meetingPickVault: () => invoke<string | null>("meeting_pick_vault"),
  meetingOpenVault: () => invoke<void>("meeting_open_vault"),
};

/** A finished call: the value, or the error message the Rust side returned. */
export type Result<T> = { ok: true; value: T } | { ok: false; error: string };

/** Turns a call into a promise that never rejects, for `use()` without an error boundary. */
export function settle<T>(promise: Promise<T>): Promise<Result<T>> {
  return promise.then(
    (value) => ({ ok: true, value }),
    (error: unknown) => ({ ok: false, error: String(error) }),
  );
}

const modelLists = new Map<string, Promise<Result<string[]>>>();

/** The models a key can use, asked once per provider and key. */
export function modelsFor(provider: string, key: string): Promise<Result<string[]>> {
  const id = `${provider}\u0000${key}`;
  let list = modelLists.get(id);
  if (!list) {
    list = settle(commands.listModels(provider, key));
    modelLists.set(id, list);
  }
  return list;
}

const explanations = new Map<string, Promise<Result<string>>>();

/** Why a suggestion is right, asked once per change and sentence. */
export function explanationFor(original: string, replacement: string, sentence: string): Promise<Result<string>> {
  const id = [original, replacement, sentence].join("\u0000");
  let p = explanations.get(id);
  if (!p) {
    p = settle(commands.explain(original, replacement, sentence));
    explanations.set(id, p);
  }
  return p;
}

/** The sentence around [start, end) in text (UTF-16 offsets, like JS strings). */
export function sentenceAround(text: string, start: number, end: number): string {
  const before = text.slice(0, start);
  const from = Math.max(...[".", "!", "?", "\n", "…"].map((c) => before.lastIndexOf(c))) + 1;
  const rest = text.slice(end).search(/[.!?…\n]/);
  const to = rest < 0 ? text.length : end + rest + 1;
  return text.slice(from, to).trim();
}
