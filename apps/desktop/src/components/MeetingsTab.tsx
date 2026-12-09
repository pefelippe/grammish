import { useEffect, useState } from "react";
import { useT } from "../i18n";
import { commands } from "../lib/commands";
import { gb, size } from "../lib/local";
import { elapsed, refreshMeetingModels, useMeeting, useMeetingModels } from "../lib/meeting";
import { saveSettings, useSettings } from "../lib/settings";
import type { MeetingSettings, RecentNote } from "../lib/types";
import { IconDone, IconFolder, IconOpen } from "./icons";
import { ObsidianCard } from "./ObsidianCard";

/** Both transcription models, in bytes (core catalog: WHISPER_LIVE + WHISPER_NOTES). */
export const MODELS_BYTES = 59_707_625 + 190_085_487;

/** The panel's Meetings tab: the steps to turn it on, or the meeting now and the last notes. */
export function MeetingsTab({ onOpenSettings }: { onOpenSettings: () => void }) {
  const meeting = useMeeting();
  const { meetings } = useSettings().settings;
  if (!meetings.enabled && !meeting.active && !meeting.writing) return <MeetingsIntro />;
  return <MeetingsHome onOpenSettings={onOpenSettings} />;
}

/** Saves a change to the meeting settings from the panel. */
function useSetMeetings() {
  const { settings } = useSettings();
  return async (patch: Partial<MeetingSettings>) => {
    await saveSettings({ ...settings, meetings: { ...settings.meetings, ...patch } });
    refreshMeetingModels();
  };
}

function MeetingsIntro() {
  const t = useT();
  const models = useMeetingModels();
  const setMeetings = useSetMeetings();
  const [error, setError] = useState("");
  const modelsReady = !!models && models.live && models.notes;
  const vaultReady = !!models?.vault?.exists;
  const p = models?.progress;
  const pct = p?.total ? Math.floor((p.done / p.total) * 100) : 0;

  async function turnOn() {
    setError("");
    try {
      await setMeetings({ enabled: true });
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="body intro">
      <h1 className="display mid">{t.introTitle}</h1>
      <p className="lead small">{t.introBody}</p>

      <ol className="steps card">
        <li className="step">
          <Num n={1} done={vaultReady} />
          <span className="grow"><span className="provider-name block">{t.stepVault}</span></span>
        </li>
        <li className="step-detail">
          <ObsidianCard onChoose={(vault) => setMeetings({ vault }).catch((e: unknown) => setError(String(e)))} />
        </li>
        <li className="step">
          <Num n={2} done={modelsReady} />
          <span className="grow">
            <span className="provider-name block">{t.stepModels}</span>
            <span className="hint block">
              {modelsReady ? t.stepModelsDone : models?.downloading ? (p?.state === "verifying" ? t.verifying : t.downloaded(gb(p?.done ?? 0), gb(p?.total ?? MODELS_BYTES))) : t.stepModelsSub(size(MODELS_BYTES))}
            </span>
          </span>
          {!modelsReady && !models?.downloading && (
            <button className="btn-tint small" onClick={() => void commands.meetingDownload()} disabled={models ? !models.installed : true}>{t.download}</button>
          )}
          {models?.downloading && <button className="btn-ghost small" onClick={() => void commands.meetingCancelDownload()}>{t.cancel}</button>}
        </li>
        {models?.downloading && (
          <li className="step-detail">
            <div className="progress" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}><span style={{ width: `${pct}%` }} /></div>
          </li>
        )}
        {models && !models.installed && <li className="step-detail"><p className="error-text">{t.meetingsServerMissing}</p></li>}
        {p?.state === "failed" && <li className="step-detail"><p className="error-text">{p.error}</p></li>}
        <li className="step">
          <Num n={3} done={false} />
          <span className="grow">
            <span className="provider-name block">{t.stepOn}</span>
            <span className="hint block">{t.stepOnSub}</span>
          </span>
          <button className="btn small" onClick={() => void turnOn()}>{t.turnOnMeetings}</button>
        </li>
      </ol>
      {error && <p className="error-text">{error}</p>}
      <p className="notice muted-notice">{t.consentShort}</p>
    </div>
  );
}

function Num({ n, done }: { n: number; done: boolean }) {
  return <span className={done ? "step-num done" : "step-num"} aria-hidden="true">{done ? <IconDone /> : n}</span>;
}

function MeetingsHome({ onOpenSettings }: { onOpenSettings: () => void }) {
  const t = useT();
  const meeting = useMeeting();
  const models = useMeetingModels();
  const { meetings } = useSettings().settings;
  const now = useNow(meeting.active);
  const [error, setError] = useState("");
  const notes = useRecentNotes(meeting.last_note, models?.vault?.path ?? "");
  const noModels = models && !(models.live && models.notes);

  async function toggle() {
    setError("");
    const s = await commands.meetingToggle().catch((e: unknown) => {
      setError(String(e));
      return null;
    });
    if (s?.last_error) setError(s.last_error);
  }

  return (
    <>
      <div className="body list">
        {meeting.active ? (
          <section className="card live-card" aria-live="polite">
            <div className="row">
              <span className="cc-rec" />
              <span className="grow rec-label">{t.recordingNow}</span>
              <span className="mono timer">{elapsed(meeting.started_at, now)}</span>
            </div>
            <div>
              <h1 className="live-title">{meeting.title || meeting.name || t.ccMeeting}</h1>
              {meeting.app && meeting.app !== meeting.name && <p className="hint">{meeting.app}</p>}
            </div>
            <div className="row">
              <button className="btn-tint small grow" onClick={() => void commands.meetingShowCaptions()}>{t.showCaptions}</button>
              <button className="btn small grow" onClick={() => void toggle()}>{t.stopAndSave}</button>
            </div>
          </section>
        ) : meeting.writing ? (
          <section className="card live-card">
            <p className="hint">{t.meetingWriting}</p>
            <div className="progress indeterminate"><span /></div>
          </section>
        ) : noModels ? (
          <section className="card live-card">
            <span className="provider-name">{t.meetingNeedsModels}</span>
            <button className="btn small" onClick={onOpenSettings}>{t.openSettings}</button>
          </section>
        ) : (
          <section className="card live-card">
            <div className="row">
              <span className="grow">
                <span className="provider-name block">{t.meetingReady}</span>
                <span className="hint block">{meetings.auto_start ? t.meetingIdleAuto : t.meetingIdleManual}</span>
              </span>
              <button className="btn-tint small" onClick={() => void toggle()}>{t.meetingStart}</button>
            </div>
          </section>
        )}
        {(error || meeting.last_error) && <p className="error-text">{error || meeting.last_error}</p>}

        <div className="list-head">
          <span className="eyebrow">{t.recentNotes}</span>
        </div>
        {notes.length === 0 ? (
          <p className="hint">{t.noNotesYet}</p>
        ) : (
          <ul className="card note-list">
            {notes.map((n) => <NoteRow key={n.path} note={n} />)}
          </ul>
        )}
      </div>
      <footer className="bar">
        <span className="row tight grow vault-line">
          <span className="vault-icon"><IconFolder /></span>
          <span className="ellipsis">{models?.vault ? `${models.vault.name} › ${meetings.folder || "Meeting Notes"}` : t.obsPick}</span>
        </span>
        <button className="link-btn" onClick={onOpenSettings}>{t.change}</button>
      </footer>
    </>
  );
}

function NoteRow({ note }: { note: RecentNote }) {
  const t = useT();
  const day = new Date(`${note.date}T12:00:00`);
  const lang = document.documentElement.lang || undefined;
  const dd = Number.isNaN(day.getTime()) ? note.date : String(day.getDate()).padStart(2, "0");
  const mon = Number.isNaN(day.getTime()) ? "" : day.toLocaleDateString(lang, { month: "short" }).replace(".", "");
  return (
    <li>
      <button className="note-row" onClick={() => void commands.meetingOpenNote(note.path)} title={t.meetingOpen}>
        <span className="note-date"><span className="note-dd">{dd}</span><span className="note-mon">{mon}</span></span>
        <span className="grow">
          <span className="note-title block">{note.title}</span>
          {note.time && <span className="hint block">{note.time}</span>}
        </span>
        <IconOpen />
      </button>
    </li>
  );
}

/** The newest notes, read again when a note is written or the vault changes. */
function useRecentNotes(lastNote: string, vault: string): RecentNote[] {
  const [notes, setNotes] = useState<RecentNote[]>([]);
  useEffect(() => {
    let live = true;
    commands.meetingRecentNotes().then((n) => live && setNotes(n), () => live && setNotes([]));
    return () => {
      live = false;
    };
  }, [lastNote, vault]);
  return notes;
}

function useNow(running: boolean): number {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (!running) return;
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, [running]);
  return now;
}
