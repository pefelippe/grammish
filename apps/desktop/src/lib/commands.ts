import { invoke } from "@tauri-apps/api/core";
import type { Lang, ProvidersResponse, RewriteResult, Settings, Tone } from "./types";

/** Typed wrappers over the Tauri commands registered in src-tauri/src/lib.rs. */
export const commands = {
  getSettings: () => invoke<Settings>("get_settings"),
  getUiLanguage: () => invoke<Lang>("get_ui_language"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  setTone: (tone: Tone) => invoke<Settings>("set_tone", { tone }),
  listProviders: () => invoke<ProvidersResponse>("list_providers"),
  rewrite: (text: string, appName: string, tone: Tone) => invoke<RewriteResult>("rewrite", { text, appName, tone }),
  listModels: (provider: string, key: string) => invoke<string[]>("list_models", { provider, key }),
  openKeyPage: (provider: string) => invoke<void>("open_key_page", { provider }),
  setPaused: (value: boolean, minutes?: number) => invoke<void>("set_paused", { value, minutes: minutes ?? null }),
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
