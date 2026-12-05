// Shapes shared with the Rust core. Keep in step with src-tauri/src/checker.rs
// (events) and src-tauri/src/client.rs (settings and commands).

export type Lang = "en" | "pt-BR";

export type Kind = "spelling" | "grammar" | "clarity" | "tone";

export type Tone = "neutral" | "formal" | "casual";
export const TONES: Tone[] = ["neutral", "formal", "casual"];

export interface Suggestion {
  id: number;
  start: number; // UTF-16 offsets, same unit as JS strings
  end: number;
  original: string;
  replacement: string;
  type: Kind;
  explanation: string;
}

export interface SessionStats {
  checks: number;
  suggestions: number;
  apps: number;
}

/** Payload of the "suggestions" event. */
export interface SuggestionsEvent {
  app: string;
  text: string;
  suggestions: Suggestion[];
  elapsed_ms: number;
  provider: string;
  model: string;
  session: SessionStats;
}

export type CheckState =
  | "watching" | "checking" | "offline" | "rate_limited" | "provider_error"
  | "error" | "unsupported" | "daily_limit" | "no_key" | "loading" | "no_model";

/** Payload of the "status" event. */
export interface StatusEvent {
  state: CheckState;
  message: string;
}

/** Payload of the "pause" event. */
export interface PauseEvent {
  paused: boolean;
  /** When a timed pause ends, in ms since the Unix epoch. */
  until_ms: number | null;
}

/** Saved on this computer. */
export interface Settings {
  tone: Tone;
  provider: string; // "" = the model on this computer
  model: string; // "" = the provider's default
  keys: Record<string, string>; // the person's own API key, by provider
  ui_language: "" | Lang; // "" = follow the computer
  overlay: boolean; // suggestions over the text
  spelling_only: boolean; // dictionaries only, the AI model off
}

/** The person's words, the apps Grammish is off in, and changes muted by dismissing them. */
export interface Personal {
  words: string[];
  apps_off: string[];
  muted: [string, string][];
}

export interface ProvidersResponse {
  providers: { name: string; default_model: string }[];
  default_provider: string;
}

export interface RewriteResult {
  rewrite: string;
  summary: string;
}

export const PROVIDER_LABEL: Record<string, string> = { local: "On this computer", anthropic: "Claude", openai: "OpenAI", gemini: "Gemini" };
export const KNOWN_PROVIDERS = ["anthropic", "openai", "gemini"];

export const providerLabel = (name: string) => PROVIDER_LABEL[name] ?? name;

/** A model the app can download (src-tauri/src/ai.rs, core/src/local/catalog.rs). */
export interface LocalModel {
  id: string;
  name: string;
  bytes: number;
  min_ram_gb: number;
  license: string;
  downloaded: boolean;
}

export interface DownloadProgress {
  done: number;
  total: number;
  state: "" | "downloading" | "verifying" | "done" | "failed" | "cancelled";
  error: string;
}

export interface LocalStatus {
  ram_gb: number;
  recommended: string;
  selected: string;
  models: LocalModel[];
  ready: boolean;
  error: string;
  downloading: string | null;
  progress: DownloadProgress;
  installed: boolean;
}

export interface CallRecord {
  at_ms: number;
  task: string;
  engine: string;
  model: string;
  prompt_version: string;
  prompt_tokens: number;
  completion_tokens: number;
  ms: number;
  outcome: string;
}

export interface DebugInfo {
  engine: { engine: string; model: string; remote: boolean; size: string; health: string } | null;
  recent: CallRecord[];
  summary: [string, string, number, number, number][];
  audit: { at_ms: number; app: string; outcome: string }[];
  log_dir: string;
}
