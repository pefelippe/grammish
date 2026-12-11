import { useEffect, useState } from "react";
import { ModelSetupScreen, needsModel, ReadyScreen } from "../components/ModelSetup";
import { IconGear } from "../components/icons";
import { ToneSwitch } from "../components/ToneSwitch";
import { MeetingsTab } from "../components/MeetingsTab";
import { useT } from "../i18n";
import { commands } from "../lib/commands";
import { usePause, useResult, useStatus } from "../lib/events";
import { useLocal } from "../lib/local";
import { useMeeting } from "../lib/meeting";
import { setTone, useSettings } from "../lib/settings";
import { providerLabel, type PauseEvent, type StatusEvent, type UsageRow } from "../lib/types";
import mark from "../mark.svg";
import type { SettingsTab } from "./SettingsScreen";
import { isProblem, ProblemScreen } from "./StatusScreens";

type Tab = "home" | "meetings";

/**
 * The panel is for settings and status, not for reading suggestions: those
 * show in the app being typed in. Home says whether Grammish is on, pauses
 * and resumes it, and shows the AI in use, the tone and the tokens used.
 * Each thing is said once: the status lives in its card, not the header.
 */
export function MainScreen({ onOpenSettings }: { onOpenSettings: (tab?: SettingsTab) => void }) {
  const pause = usePause();
  const status = useStatus();
  const meeting = useMeeting();
  const { provider } = useSettings().settings;
  const local = useLocal();
  const [tab, setTab] = useState<Tab>("home");

  // A meeting that starts brings its tab forward.
  useEffect(() => {
    if (meeting.active) setTab("meetings");
  }, [meeting.active]);

  // The first run ends on a "ready" screen once the model is in.
  const setup = needsModel(provider, local) || status.state === "no_model";
  const [setupSeen, setSetupSeen] = useState(false);
  useEffect(() => {
    if (setup) setSetupSeen(true);
  }, [setup]);

  if (setup) return <ModelSetupScreen onOpenSettings={() => onOpenSettings("ai")} />;
  if (setupSeen && (!provider || provider === "local")) return <ReadyScreen onDone={() => setSetupSeen(false)} />;
  if (!pause.paused && isProblem(status)) return <ProblemScreen status={status} onOpenSettings={() => onOpenSettings("ai")} />;

  return (
    <div className="screen">
      <TopBar onOpenSettings={() => onOpenSettings(tab === "meetings" ? "meetings" : undefined)} />
      <Tabs tab={tab} onTab={setTab} recording={meeting.active} />
      {tab === "meetings" ? (
        <MeetingsTab onOpenSettings={() => onOpenSettings("meetings")} />
      ) : (
        <div className="body list">
          <StatusCard status={status} pause={pause} />
          <AiCard onChange={() => onOpenSettings("ai")} />
          <UsageCard />
        </div>
      )}
    </div>
  );
}

function TopBar({ onOpenSettings }: { onOpenSettings: () => void }) {
  const t = useT();
  return (
    <header className="topbar app-head">
      <img className="app-mark" src={mark} alt="" />
      <span className="grow app-name">Grammish</span>
      <button className="icon-btn" onClick={onOpenSettings} aria-label={t.settings} title={t.settings}><IconGear /></button>
    </header>
  );
}

function statusLabel(status: StatusEvent, t: ReturnType<typeof useT>) {
  return status.state === "loading" ? t.loadingTitle : status.state === "checking" ? t.checking(appName(status.message)) : t.watching;
}

function Tabs({ tab, onTab, recording }: { tab: Tab; onTab: (tab: Tab) => void; recording: boolean }) {
  const t = useT();
  return (
    <nav className="segmented two panel-tabs" aria-label={t.sections}>
      <button className={tab === "home" ? "on" : ""} aria-current={tab === "home" ? "page" : undefined} onClick={() => onTab("home")}>{t.tabHome}</button>
      <button className={tab === "meetings" ? "on" : ""} aria-current={tab === "meetings" ? "page" : undefined} onClick={() => onTab("meetings")}>
        {recording && <span className="dot" style={{ background: "var(--rec)" }} />}{t.tabMeetings}
      </button>
    </nav>
  );
}

/** On or paused: the switch turns it off until resumed, the chips pause it for a while. */
function StatusCard({ status, pause }: { status: StatusEvent; pause: PauseEvent }) {
  const t = useT();
  const busy = status.state === "checking" || status.state === "loading";
  const until = pause.paused && pause.until_ms
    ? new Date(pause.until_ms).toLocaleTimeString(document.documentElement.lang, { hour: "2-digit", minute: "2-digit" })
    : null;
  const title = pause.paused ? (until ? t.pausedTill(until) : t.paused) : t.statusOn;
  return (
    <section className={pause.paused ? "card status-card paused" : "card status-card"}>
      <label className="row status-head">
        <span className={pause.paused ? "status-dot off" : busy ? "status-dot busy" : "status-dot"} />
        <span className="grow status-title">{title}</span>
        <input type="checkbox" role="switch" className="switch" aria-label={title} checked={!pause.paused} onChange={(e) => void commands.setPaused(!e.target.checked)} />
      </label>
      <p className="hint">{pause.paused ? t.pausedShort : busy ? statusLabel(status, t) : t.statusOnSub}</p>
      {!pause.paused && (
        <div className="pause-row" role="group" aria-label={t.pause}>
          <span className="field-label">{t.pause}</span>
          <button className="chip-btn" onClick={() => void commands.setPaused(true, 30)}>{t.pause30}</button>
          <button className="chip-btn" onClick={() => void commands.setPaused(true, 60)}>{t.pause60}</button>
        </div>
      )}
      <p className="hint">{t.shortcutHint}</p>
    </section>
  );
}

/** Which AI checks the text, with a way to change it. */
function AiCard({ onChange }: { onChange: () => void }) {
  const t = useT();
  const { provider, model, tone } = useSettings().settings;
  const local = useLocal();
  const last = useResult();
  const isLocal = !provider || provider === "local";
  const [fallback, setFallback] = useState("");
  useEffect(() => {
    if (isLocal) return;
    let live = true;
    commands.listProviders().then((r) => live && setFallback(r.providers.find((p) => p.name === provider)?.default_model ?? ""), () => {});
    return () => {
      live = false;
    };
  }, [provider, isLocal]);
  const localName = local?.models.find((m) => m.id === (model || local.recommended))?.name;
  const name = isLocal ? t.onThisComputer : providerLabel(provider);
  // The model the last check used, else the one picked, else the provider's default.
  const used = last && last.provider === (provider || "local") ? last.model : isLocal ? localName ?? "" : model || fallback || t.defaultModel;
  return (
    <section className="card ai-card">
      <div className="row">
        <span className="grow">
          <span className="eyebrow block">{t.aiInUse}</span>
          <span className="provider-name block">{name}</span>
          {used && <span className="provider-sub mono block">{used}</span>}
        </span>
        <button className="link-btn" onClick={onChange}>{t.change}</button>
      </div>
      <div className="tone-field">
        <span className="eyebrow block">{t.tone}</span>
        <ToneSwitch value={tone} onChange={(next) => void setTone(next)} />
      </div>
    </section>
  );
}

/** Tokens used today or this month, per model, from the app's own log. */
function UsageCard() {
  const t = useT();
  const [span, setSpan] = useState<"today" | "month">("today");
  const rows = useUsage(span);
  const fmt = (n: number) => n.toLocaleString(document.documentElement.lang || undefined);
  const total = (rows ?? []).reduce((a, r) => ({ p: a.p + r.prompt_tokens, c: a.c + r.completion_tokens, n: a.n + r.calls }), { p: 0, c: 0, n: 0 });
  return (
    <section className="card usage-card">
      <div className="row">
        <span className="eyebrow grow">{t.usageTitle}</span>
        <div className="segmented two mini" role="radiogroup" aria-label={t.usageTitle}>
          <button role="radio" aria-checked={span === "today"} className={span === "today" ? "on" : ""} onClick={() => setSpan("today")}>{t.today}</button>
          <button role="radio" aria-checked={span === "month"} className={span === "month" ? "on" : ""} onClick={() => setSpan("month")}>{t.thisMonth}</button>
        </div>
      </div>
      {rows === null ? null : total.n === 0 ? (
        <p className="hint">{t.noUsage}</p>
      ) : (
        <>
          <div>
            <span className="usage-total">{fmt(total.p + total.c)}</span> <span className="hint">{t.tokensWord}</span>
            <p className="hint">{t.usageDetail(fmt(total.p), fmt(total.c), fmt(total.n))}</p>
          </div>
          {rows.length > 1 && <ul className="usage-list">
            {rows.map((r) => (
              <li key={`${r.engine}/${r.model}`} className="row">
                <span className="grow ellipsis">
                  <span className="usage-provider">{r.engine === "local" ? t.onThisComputer : providerLabel(r.engine)}</span>{" "}
                  <span className="mono hint">{r.model}</span>
                </span>
                <span className="mono">{fmt(r.prompt_tokens + r.completion_tokens)}</span>
              </li>
            ))}
          </ul>}
        </>
      )}
    </section>
  );
}

/** Reads the usage when shown, then every minute; null until the first answer. */
function useUsage(span: "today" | "month"): UsageRow[] | null {
  const [rows, setRows] = useState<UsageRow[] | null>(null);
  useEffect(() => {
    let live = true;
    const read = () => {
      const now = new Date();
      const since = span === "today" ? new Date(now.getFullYear(), now.getMonth(), now.getDate()) : new Date(now.getFullYear(), now.getMonth(), 1);
      commands.aiUsage(since.getTime()).then((r) => live && setRows(r), () => live && setRows([]));
    };
    read();
    const id = setInterval(read, 60_000);
    return () => {
      live = false;
      clearInterval(id);
    };
  }, [span]);
  return rows;
}

function appName(exe: string) {
  return exe.replace(/\.exe$/i, "");
}
