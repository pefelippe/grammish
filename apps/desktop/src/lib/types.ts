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
  | "watching" | "checking" | "offline" | "provider_error"
  | "error" | "unsupported" | "no_key" | "loading" | "no_model";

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
  ai_language: "" | "en" | "pt-BR"; // what the AI writes for you; "" = automatic
  overlay: boolean; // suggestions over the text
  spelling_only: boolean; // dictionaries only, the AI model off
  auto_update: boolean; // install new versions on their own
  start_with_pc: boolean; // start with the computer, in the tray
  meetings: MeetingSettings;
  dictation: DictationSettings;
}

/** Hold Ctrl+Shift+Space, speak, let go (src-tauri/src/dictation.rs). */
export interface DictationSettings {
  enabled: boolean;
  write_in: "" | "en" | "pt-BR"; // "" = the language spoken
}

/** Meeting notes and captions (src-tauri/src/meeting/mod.rs). */
export interface MeetingSettings {
  enabled: boolean;
  auto_start: boolean; // start on every call found
  captions: boolean;
  vault: string; // "" = the vault Obsidian has open
  folder: string;
  answers: boolean; // suggest answers to questions from the others
  web_search: boolean; // with the person's Claude key
  background: string; // what the answers should know
  language: "" | "en" | "pt-BR"; // spoken; "" = Portuguese or English, found as it goes
}

export interface MeetingStatus {
  active: boolean;
  app: string;
  name: string;
  title: string;
  started_at: number;
  manual: boolean;
  writing: boolean;
  last_note: string;
  last_error: string;
  participants: string[]; // the others on the call, when the call app says (Discord)
  other: string; // the only other person, when certain
}

export interface Vault {
  path: string;
  name: string;
  open: boolean;
}

export interface MeetingModels {
  installed: boolean; // the transcription server ships with the app
  live: boolean; // the captions model is downloaded
  notes: boolean; // the notes model is downloaded
  downloading: boolean;
  progress: DownloadProgress;
  vaults: Vault[];
  vault: VaultInfo | null; // where the notes go now
}

/** The vault the notes go to: picked in settings, or the one Obsidian has open. */
export interface VaultInfo {
  path: string;
  name: string;
  exists: boolean;
  chosen: boolean; // picked by the person
}

/** A note in the notes folder (core/src/meeting/obsidian.rs, recent_notes). */
export interface RecentNote {
  path: string;
  title: string;
  date: string; // "2026-12-08"
  time: string; // "14:30" or ""
}

export interface Caption {
  id: string;
  speaker: "me" | "others";
  text: string;
  final: boolean;
  start_ms: number;
}

export interface MeetingAnswer {
  question: string;
  answer: string;
  sources: { title: string; url: string }[];
  searched: boolean;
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
  /** The text's language, and for a translation the one it was written in. */
  from: Lang | "auto";
  to: "en" | "pt-BR" | null;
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

/** Tokens one model used in a span of time (core/src/store.rs, usage_since). */
export interface UsageRow {
  engine: string; // "local", "anthropic", "openai", "gemini"…
  model: string;
  calls: number;
  prompt_tokens: number;
  completion_tokens: number;
}
