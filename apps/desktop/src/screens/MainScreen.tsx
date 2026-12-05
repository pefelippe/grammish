import { Why } from "../components/Why";
import { ModelSetupScreen, needsModel } from "../components/ModelSetup";
import { useLocal } from "../lib/local";
import { sentenceAround } from "../lib/commands";
import { useState } from "react";
import mark from "../mark.svg";
import { IconCheck, IconGear } from "../components/icons";
import { Highlighted } from "../components/Highlighted";
import { PauseMenu } from "../components/PauseMenu";
import { RewriteBox } from "../components/RewriteBox";
import { ToneSwitch } from "../components/ToneSwitch";
import { useT } from "../i18n";
import { usePause, useResult, useStatus, type CheckResult } from "../lib/events";
import { setTone, useSettings } from "../lib/settings";
import { providerLabel, type StatusEvent, type Suggestion, type Tone } from "../lib/types";
import { isProblem, PausedScreen, ProblemScreen } from "./StatusScreens";

/** The panel: what Grammish is doing, the tone, and the last check's suggestions. */
export function MainScreen({ onOpenSettings }: { onOpenSettings: () => void }) {
  const pause = usePause();
  const status = useStatus();
  const result = useResult();
  const { tone, provider } = useSettings().settings;
  const local = useLocal();

  if (needsModel(provider, local) || status.state === "no_model") return <ModelSetupScreen onOpenSettings={onOpenSettings} />;
  if (pause.paused) return <PausedScreen pause={pause} />;
  if (isProblem(status)) return <ProblemScreen status={status} onOpenSettings={onOpenSettings} />;

  return (
    <div className="screen">
      <TopBar status={status} onOpenSettings={onOpenSettings} />
      <ToneRow tone={tone} />
      {result ? <ResultView result={result} tone={tone} /> : <Welcome />}
      {result && <ProviderFooter result={result} />}
    </div>
  );
}

function TopBar({ status, onOpenSettings }: { status: StatusEvent; onOpenSettings: () => void }) {
  const t = useT();
  const checking = status.state === "checking";
  return (
    <div className="topbar">
      <span className="inline-status">
        <span className="dot" style={{ background: checking ? "var(--primary)" : "var(--success)" }} />
        {checking ? t.checking(appName(status.message)) : t.watching}
      </span>
      <div className="row">
        <PauseMenu />
        <button className="pill icon-only" onClick={onOpenSettings} aria-label={t.settings}><IconGear /></button>
      </div>
    </div>
  );
}

function ToneRow({ tone }: { tone: Tone }) {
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
    <div className="tone-row">
      <ToneSwitch value={tone} onChange={pick} />
      {error && <p className="error-text">{error}</p>}
    </div>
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

  const dismiss = (id: number) => setDismissed({ seq: result.seq, ids: [...dismissedIds, id] });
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
        <div className="eyebrow">{result.app || t.text}</div>
        <Highlighted text={result.text} suggestions={open} />
      </div>
      <div className="list-head">
        <h1 className="display small">{t.nSuggestions(open.length)}</h1>
        {copiedId !== null && <span className="muted small-text">{t.copiedClipboard}</span>}
      </div>
      {open.map((s) => (
        <SuggestionCard key={s.id} s={s} text={result.text} copied={copiedId === s.id} onCopy={() => copy(s)} onDismiss={() => dismiss(s.id)} />
      ))}
      {rewrite}
    </div>
  );
}

function SuggestionCard({ s, text, copied, onCopy, onDismiss }: { s: Suggestion; text: string; copied: boolean; onCopy: () => void; onDismiss: () => void }) {
  const t = useT();
  return (
    <div className="card suggestion">
      <span className={`kind ${s.type}`}><span className="dot" />{t.kinds[s.type]}</span>
      <div className="diff"><del>{s.original}</del> → <ins>{s.replacement}</ins></div>
      <Why explanation={s.explanation} original={s.original} replacement={s.replacement} sentence={sentenceAround(text, s.start, s.end)} />
      <div className="row">
        <button className="btn small" onClick={onCopy}>{copied ? t.copied : t.copyFix}</button>
        <button className="btn-ghost small" onClick={onDismiss}>{t.dismiss}</button>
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

function ProviderFooter({ result }: { result: CheckResult }) {
  return (
    <footer className="bar">
      <span>{providerLabel(result.provider)} · <span className="mono">{result.model}</span></span>
      <span>{result.elapsed_ms} ms</span>
    </footer>
  );
}

function appName(exe: string) {
  return exe.replace(/\.exe$/i, "");
}
