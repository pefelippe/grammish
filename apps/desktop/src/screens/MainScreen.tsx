import { Why } from "../components/Why";
import { ModelSetupScreen, needsModel } from "../components/ModelSetup";
import { useLocal } from "../lib/local";
import { commands, sentenceAround } from "../lib/commands";
import { useEffect, useState } from "react";
import mark from "../mark.svg";
import { IconCheck, IconGear } from "../components/icons";
import { MeetingsTab } from "../components/MeetingsTab";
import { useMeeting } from "../lib/meeting";
import type { SettingsTab } from "./SettingsScreen";
import { Highlighted } from "../components/Highlighted";
import { PauseMenu } from "../components/PauseMenu";
import { RewriteBox } from "../components/RewriteBox";
import { useT } from "../i18n";
import { resultStore, usePause, useResult, useStatus, type CheckResult } from "../lib/events";
import { setTone, useSettings } from "../lib/settings";
import { providerLabel, TONES, type StatusEvent, type Suggestion, type Tone } from "../lib/types";
import { isProblem, PausedScreen, ProblemScreen } from "./StatusScreens";

/** The panel: what Grammish is doing, then Writing (the last check's suggestions) or Meetings. */
export function MainScreen({ onOpenSettings }: { onOpenSettings: (tab?: SettingsTab) => void }) {
  const pause = usePause();
  const status = useStatus();
  const result = useResult();
  const meeting = useMeeting();
  const { tone, provider } = useSettings().settings;
  const local = useLocal();
  const [tab, setTab] = useState<"writing" | "meetings">("writing");

  // A meeting that starts brings its tab forward.
  useEffect(() => {
    if (meeting.active) setTab("meetings");
  }, [meeting.active]);

  if (needsModel(provider, local) || status.state === "no_model") return <ModelSetupScreen onOpenSettings={() => onOpenSettings("ai")} />;
  if (pause.paused) return <PausedScreen pause={pause} />;
  if (isProblem(status)) return <ProblemScreen status={status} onOpenSettings={() => onOpenSettings("ai")} />;

  return (
    <div className="screen">
      <TopBar status={status} recording={meeting.active} onOpenSettings={() => onOpenSettings(tab === "meetings" ? "meetings" : undefined)} />
      <Tabs tab={tab} onTab={setTab} recording={meeting.active} />
      {tab === "meetings" ? (
        <MeetingsTab onOpenSettings={() => onOpenSettings("meetings")} />
      ) : (
        <>
          {result ? <ResultView result={result} tone={tone} /> : <Welcome />}
          <WritingFooter result={result} tone={tone} />
        </>
      )}
    </div>
  );
}

function TopBar({ status, recording, onOpenSettings }: { status: StatusEvent; recording: boolean; onOpenSettings: () => void }) {
  const t = useT();
  const checking = status.state === "checking";
  const loading = status.state === "loading";
  const color = recording ? "var(--rec)" : checking || loading ? "var(--primary)" : "var(--success)";
  const label = recording ? t.statusRecording : loading ? t.loadingTitle : checking ? t.checking(appName(status.message)) : t.watching;
  return (
    <header className="topbar app-head">
      <img className="app-mark" src={mark} alt="" />
      <span className="grow head-text">
        <span className="app-name">Grammish</span>
        <span className="inline-status"><span className="dot" style={{ background: color }} />{label}</span>
      </span>
      <PauseMenu />
      <button className="icon-btn" onClick={onOpenSettings} aria-label={t.settings} title={t.settings}><IconGear /></button>
    </header>
  );
}

function Tabs({ tab, onTab, recording }: { tab: "writing" | "meetings"; onTab: (tab: "writing" | "meetings") => void; recording: boolean }) {
  const t = useT();
  return (
    <nav className="segmented two panel-tabs" aria-label={t.sections}>
      <button className={tab === "writing" ? "on" : ""} aria-current={tab === "writing" ? "page" : undefined} onClick={() => onTab("writing")}>{t.tabWriting}</button>
      <button className={tab === "meetings" ? "on" : ""} aria-current={tab === "meetings" ? "page" : undefined} onClick={() => onTab("meetings")}>
        {recording && <span className="dot" style={{ background: "var(--rec)" }} />}{t.tabMeetings}
      </button>
    </nav>
  );
}

/** Who checked the last text, and the tone, which used to sit above the suggestions. */
function WritingFooter({ result, tone }: { result: CheckResult | null; tone: Tone }) {
  const t = useT();
  const [error, setError] = useState("");

  async function pick(next: Tone) {
    setError("");
    try {
      await setTone(next);
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <footer className="bar">
      <span className="ellipsis grow" title={error || undefined}>
        {error ? <span className="error-text">{error}</span> : result ? <>{providerLabel(result.provider)} · <span className="mono">{result.model}</span> · {result.elapsed_ms} ms</> : null}
      </span>
      <label className="row tight">
        {t.tone}
        <select className="input compact" value={tone} onChange={(e) => void pick(e.target.value as Tone)}>
          {TONES.map((id) => <option key={id} value={id}>{t.tones[id]}</option>)}
        </select>
      </label>
    </footer>
  );
}

function Welcome() {
  const t = useT();
  return (
    <div className="body center-col">
      <img className="logo-big soft" src={mark} alt="" />
      <h1 className="display">{t.startTyping}</h1>
      <p className="lead">{t.startBody}</p>
      <p className="muted small-text">Slack · Outlook · Word · Chrome · Notepad</p>
    </div>
  );
}

/** Turns Grammish off in an app and clears what it showed there. */
async function turnOff(app: string) {
  await commands.setAppOff(app, true);
  resultStore.set(null);
}

/**
 * Dismissed and copied suggestions belong to one result: each is stored with
 * the result's sequence number, so a new result starts clean without
 * resetting anything else (such as a finished rewrite of the same text).
 */
function ResultView({ result, tone }: { result: CheckResult; tone: Tone }) {
  const t = useT();
  const [dismissed, setDismissed] = useState<{ seq: number; ids: number[] }>({ seq: result.seq, ids: [] });
  const [copied, setCopied] = useState<{ seq: number; id: number } | null>(null);
  const dismissedIds = dismissed.seq === result.seq ? dismissed.ids : [];
  const copiedId = copied?.seq === result.seq ? copied.id : null;
  const open = result.suggestions.filter((s) => !dismissedIds.includes(s.id));

  const hide = (id: number) => setDismissed({ seq: result.seq, ids: [...dismissedIds, id] });
  function dismiss(s: Suggestion) {
    hide(s.id);
    void commands.recordDismiss(s.original, s.replacement);
  }
  function addWord(s: Suggestion) {
    hide(s.id);
    void commands.addWord(s.original);
  }
  async function copy(s: Suggestion) {
    await navigator.clipboard.writeText(s.replacement);
    setCopied({ seq: result.seq, id: s.id });
  }

  const rewrite = <RewriteBox key={result.text} text={result.text} app={result.app} tone={tone} />;

  if (open.length === 0) {
    return (
      <>
        <div className="body center-col">
          <span className="badge-icon brand"><IconCheck /></span>
          <h1 className="display">{t.looksGood}</h1>
          <p className="lead">
            {result.suggestions.length ? t.allHandled : t.noSuggestions(appName(result.app))} {t.checksAgain}
          </p>
        </div>
        <SessionCard result={result} />
        {rewrite}
      </>
    );
  }

  return (
    <div className="body list">
      <div className="card snippet">
        <div className="row">
          <div className="eyebrow grow">{result.app || t.text}</div>
          {result.app && <button className="link-btn small-text" onClick={() => void turnOff(result.app)}>{t.turnOffHere}</button>}
        </div>
        <Highlighted text={result.text} suggestions={open} />
      </div>
      <div className="list-head">
        <h1 className="display small">{t.nSuggestions(open.length)}</h1>
        {copiedId !== null && <span className="muted small-text">{t.copiedClipboard}</span>}
      </div>
      {open.map((s) => (
        <SuggestionCard key={s.id} s={s} text={result.text} copied={copiedId === s.id} onCopy={() => copy(s)} onDismiss={() => dismiss(s)} onAddWord={() => addWord(s)} />
      ))}
      {rewrite}
    </div>
  );
}

function SuggestionCard({ s, text, copied, onCopy, onDismiss, onAddWord }: { s: Suggestion; text: string; copied: boolean; onCopy: () => void; onDismiss: () => void; onAddWord: () => void }) {
  const t = useT();
  return (
    <div className="card suggestion">
      <span className={`kind ${s.type}`}><span className="dot" />{t.kinds[s.type]}</span>
      <div className="diff"><del>{s.original}</del> → <ins>{s.replacement}</ins></div>
      <Why explanation={s.explanation} original={s.original} replacement={s.replacement} sentence={sentenceAround(text, s.start, s.end)} />
      <div className="row">
        <button className="btn small" onClick={onCopy}>{copied ? t.copied : t.copyFix}</button>
        <button className="btn-ghost small" onClick={onDismiss}>{t.dismiss}</button>
        {s.type === "spelling" && <button className="btn-ghost small" onClick={onAddWord}>{t.addToDictionary}</button>}
      </div>
    </div>
  );
}

function SessionCard({ result }: { result: CheckResult }) {
  const t = useT();
  const { checks, suggestions, apps } = result.session;
  return (
    <div className="card stats">
      <div className="eyebrow">{t.thisSession}</div>
      <div className="grid3">
        <Stat n={checks} label={t.checks} />
        <Stat n={suggestions} label={t.suggestionsWord} />
        <Stat n={apps} label={t.apps(apps)} />
      </div>
    </div>
  );
}

function Stat({ n, label }: { n: number; label: string }) {
  return <div><div className="stat-n">{n}</div><div className="stat-l">{label}</div></div>;
}

function appName(exe: string) {
  return exe.replace(/\.exe$/i, "");
}
