import { useEffect, useState } from "react";
import { useT } from "../i18n";
import { commands } from "../lib/commands";
import { closeAnswer, elapsed, host, useCaptions, useMeeting } from "../lib/meeting";
import { useSettings } from "../lib/settings";

/**
 * The captions window, over every app while a meeting is recorded: a bar
 * that says it is recording (drag it to move the window), the last lines
 * with who said them, and the suggested answer when there is one.
 */
export function Captions() {
  const t = useT();
  const meeting = useMeeting();
  const { lines, answer, problem } = useCaptions();
  const { meetings } = useSettings().settings;
  const now = useNow();
  const [asking, setAsking] = useState(false);

  async function ask() {
    setAsking(true);
    await commands.meetingAnswerNow().catch(() => false);
    setTimeout(() => setAsking(false), 1500);
  }

  return (
    <div className="captions">
      {answer && (
        <section className="cc-answer" aria-live="polite">
          <div className="row">
            <span className="eyebrow grow">{answer.searched ? t.ccAnswerSearched : t.ccAnswer}</span>
            <button className="cc-icon" onClick={closeAnswer} aria-label={t.close}>×</button>
          </div>
          <p className="cc-question">“{answer.question}”</p>
          <p className="cc-answer-text">{answer.answer}</p>
          {answer.sources.length > 0 && <p className="cc-sources">{answer.sources.map((s) => host(s.url)).join(" · ")}</p>}
        </section>
      )}
      <div className="cc-bar" data-tauri-drag-region>
        <span className="cc-rec" data-tauri-drag-region />
        <span className="cc-label grow" data-tauri-drag-region>
          {t.ccRecording(meeting.name || t.ccMeeting)} · {elapsed(meeting.started_at, now)}
        </span>
        <span className="cc-actions">
          {meetings.answers && (
            <button className="cc-icon" onClick={() => void ask()} disabled={asking} title={asking ? t.ccThinking : t.ccSuggest} aria-label={asking ? t.ccThinking : t.ccSuggest}>
              <span className={asking ? "cc-spark busy" : "cc-spark"} aria-hidden="true">✦</span>
            </button>
          )}
          <button className="cc-icon stop" onClick={() => void commands.meetingToggle()} title={t.ccStop} aria-label={t.ccStop}>
            <svg width="12" height="12" viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="5" width="14" height="14" rx="3" fill="currentColor" /></svg>
          </button>
          <button className="cc-icon" onClick={() => void commands.meetingHideCaptions()} title={t.ccHide} aria-label={t.ccHide}>–</button>
        </span>
      </div>
      {meetings.captions && meeting.participants.length > 0 && (
        <p className="cc-people" data-tauri-drag-region>{t.ccOnCall(people(meeting.participants))}</p>
      )}
      {meetings.captions && (
        <div className="cc-lines" aria-live="polite">
          {problem && lines.length === 0 && <p className="cc-line muted">{problem === "loading" ? t.ccLoading : problem}</p>}
          {!problem && lines.length === 0 && <p className="cc-line muted">{t.ccListening}</p>}
          {lines.map((l) => (
            <p key={l.id} className={`cc-line ${l.final ? "" : "partial"}`}>
              <span className={`cc-who ${l.speaker}${l.speaker !== "me" && meeting.other ? " named" : ""}`}>{l.speaker === "me" ? t.ccMe : meeting.other || t.ccOthers}</span>
              {l.text}
            </p>
          ))}
        </div>
      )}
    </div>
  );
}

/** "ana, bruno, carla +2": the first three names, then how many more. */
function people(names: string[]): string {
  const shown = names.slice(0, 3).join(", ");
  return names.length > 3 ? `${shown} +${names.length - 3}` : shown;
}

function useNow(): number {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);
  return now;
}
