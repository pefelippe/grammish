import { useEffect, useState } from "react";
import { useT } from "../i18n";
import { commands } from "../lib/commands";
import { elapsed, useMeeting, useMeetingModels } from "../lib/meeting";
import { useSettings } from "../lib/settings";

/** The panel's meeting line: recording, writing the note, or the last note. */
export function MeetingCard({ onOpenSettings }: { onOpenSettings: () => void }) {
  const t = useT();
  const meeting = useMeeting();
  const models = useMeetingModels();
  const { meetings } = useSettings().settings;
  const now = useNow(meeting.active);
  const [error, setError] = useState("");

  if (!meetings.enabled && !meeting.active) return null;

  async function toggle() {
    setError("");
    const s = await commands.meetingToggle().catch((e: unknown) => {
      setError(String(e));
      return null;
    });
    if (s?.last_error) setError(s.last_error);
  }

  const noModels = models && !(models.live && models.notes);
  return (
    <div className="meeting-card">
      {meeting.active ? (
        <div className="row">
          <span className="cc-rec" />
          <span className="grow small-text">{t.meetingRecording(meeting.name, elapsed(meeting.started_at, now))}</span>
          <button className="btn-ghost small" onClick={() => void commands.meetingShowCaptions()}>{t.meetingShowCaptions}</button>
          <button className="btn small" onClick={() => void toggle()}>{t.ccStop}</button>
        </div>
      ) : meeting.writing ? (
        <p className="hint">{t.meetingWriting}</p>
      ) : noModels ? (
        <div className="row">
          <span className="grow hint">{t.meetingNeedsModels}</span>
          <button className="link-btn" onClick={onOpenSettings}>{t.openSettings}</button>
        </div>
      ) : (
        <div className="row">
          <span className="grow hint">{meetings.auto_start ? t.meetingWaiting : t.meetingManual}</span>
          <button className="btn-secondary small" onClick={() => void toggle()}>{t.meetingStart}</button>
        </div>
      )}
      {!meeting.active && meeting.last_note && (
        <div className="row">
          <span className="grow note-ok small-text">{t.meetingSaved(meeting.last_note.split(/[\\/]/).pop() ?? "")}</span>
          <button className="link-btn" onClick={() => void commands.meetingOpenNote(meeting.last_note)}>{t.meetingOpen}</button>
        </div>
      )}
      {(error || meeting.last_error) && <p className="error-text">{error || meeting.last_error}</p>}
    </div>
  );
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
