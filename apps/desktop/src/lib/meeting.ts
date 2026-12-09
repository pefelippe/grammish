import { listen } from "@tauri-apps/api/event";
import { commands } from "./commands";
import { createStore, useStore } from "./store";
import type { Caption, DownloadProgress, MeetingAnswer, MeetingModels, MeetingStatus } from "./types";

// Meetings (src-tauri/src/meeting/mod.rs) push their state as Tauri events.
// The panel follows the status and the model download; the captions window
// follows the captions and the suggested answers.

const IDLE: MeetingStatus = { active: false, app: "", name: "", title: "", started_at: 0, manual: false, writing: false, last_note: "", last_error: "", participants: [], other: "" };

export const meetingStore = createStore<MeetingStatus>(IDLE);
export const meetingModelsStore = createStore<MeetingModels | null>(null);

export function refreshMeetingModels() {
  void commands.meetingModels().then((m) => meetingModelsStore.set(m), () => {});
}

let panelStarted = false;

/** For the panel. Call once, before the first render. */
export function startMeetingBridge() {
  if (panelStarted) return;
  panelStarted = true;
  void commands.meetingStatus().then((s) => meetingStore.set(s), () => {});
  refreshMeetingModels();
  listen<MeetingStatus>("meeting:status", (e) => meetingStore.set(e.payload));
  listen<DownloadProgress>("meeting:progress", (e) => {
    meetingModelsStore.set((m) => (m ? { ...m, progress: e.payload, downloading: e.payload.state === "downloading" || e.payload.state === "verifying" } : m));
    if (e.payload.state !== "downloading" && e.payload.state !== "verifying") refreshMeetingModels();
  });
}

export const useMeeting = () => useStore(meetingStore);
export const useMeetingModels = () => useStore(meetingModelsStore);

// ---------- the captions window ----------

export interface CaptionsState {
  /** The last lines, oldest first; a partial line is rewritten in place. */
  lines: Caption[];
  answer: MeetingAnswer | null;
  /** "loading" while the transcription model starts, or an error. */
  problem: string;
}

/** Lines kept on screen. */
const KEEP = 4;

export const captionsStore = createStore<CaptionsState>({ lines: [], answer: null, problem: "" });

let captionsStarted = false;
let answerTimer: ReturnType<typeof setTimeout> | undefined;

/** For the captions window. Call once, before the first render. */
export function startCaptionsBridge() {
  if (captionsStarted) return;
  captionsStarted = true;
  void commands.meetingStatus().then((s) => meetingStore.set(s), () => {});
  listen<MeetingStatus>("meeting:status", (e) => {
    // A new meeting starts with an empty window.
    if (e.payload.active && e.payload.started_at !== meetingStore.get().started_at) captionsStore.set({ lines: [], answer: null, problem: "" });
    meetingStore.set(e.payload);
  });
  listen<Caption>("meeting:caption", (e) =>
    captionsStore.set((s) => {
      const c = e.payload;
      const at = s.lines.findIndex((l) => l.id === c.id);
      const lines = at >= 0 ? s.lines.map((l, i) => (i === at ? c : l)) : [...s.lines, c];
      return { ...s, lines: lines.slice(-KEEP), problem: "" };
    }),
  );
  listen<string>("meeting:discard", (e) => captionsStore.set((s) => ({ ...s, lines: s.lines.filter((l) => l.id !== e.payload) })));
  listen<string>("meeting:problem", (e) => captionsStore.set((s) => ({ ...s, problem: e.payload })));
  listen<MeetingAnswer>("meeting:answer", (e) => {
    captionsStore.set((s) => ({ ...s, answer: e.payload }));
    clearTimeout(answerTimer);
    answerTimer = setTimeout(() => captionsStore.set((s) => ({ ...s, answer: null })), 60_000);
  });
}

export function closeAnswer() {
  clearTimeout(answerTimer);
  captionsStore.set((s) => ({ ...s, answer: null }));
}

export const useCaptions = () => useStore(captionsStore);

/** "12:04" since the meeting started. */
export function elapsed(startedAt: number, now: number): string {
  const s = Math.max(0, Math.floor((now - startedAt) / 1000));
  const mm = String(Math.floor(s / 60) % 60).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return s >= 3600 ? `${Math.floor(s / 3600)}:${mm}:${ss}` : `${mm}:${ss}`;
}

/** The host of a source link, shown instead of a clickable URL. */
export function host(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}
