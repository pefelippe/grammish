import { ReactNode, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import mark from "./mark.svg";

// ---------- types (mirror src-tauri/src/checker.rs) ----------

type Kind = "spelling" | "grammar" | "clarity" | "tone";

interface Suggestion {
  id: number;
  start: number; // UTF-16 offsets, same unit as JS strings
  end: number;
  original: string;
  replacement: string;
  type: Kind;
  explanation: string;
}

interface SuggestionsEvent {
  app: string;
  text: string;
  suggestions: Suggestion[];
  elapsed_ms: number;
  provider: string;
  model: string;
  session: { checks: number; suggestions: number; apps: number };
}

type State =
  | "watching" | "checking" | "offline" | "rate_limited" | "provider_error"
  | "error" | "unsupported" | "daily_limit";

interface StatusEvent {
  state: State;
  message: string;
}

interface PauseEvent {
  paused: boolean;
  until_ms: number | null;
}

type Tone = "neutral" | "formal" | "casual";

/** Saved on this computer (src-tauri/src/client.rs). */
interface Settings {
  tone: Tone;
  provider: string; // "" = Grammish's default
  model: string; // "" = the provider's default
  own_key: string;
}

interface ProvidersResponse {
  providers: { name: string; default_model: string }[];
  default_provider: string;
}

interface RewriteResult {
  rewrite: string;
  summary: string;
}

const TONES: { id: Tone; label: string }[] = [
  { id: "neutral", label: "Neutral" },
  { id: "formal", label: "Formal" },
  { id: "casual", label: "Casual" },
];

const KIND_LABEL: Record<Kind, string> = { spelling: "Spelling", grammar: "Grammar", clarity: "Clarity", tone: "Tone" };
const PROVIDER_LABEL: Record<string, string> = { anthropic: "Claude", openai: "OpenAI", gemini: "Gemini" };

// ---------- root ----------

export function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [editing, setEditing] = useState(false);

  useEffect(() => {
    invoke<Settings>("get_settings").then(setSettings);
  }, []);

  if (!settings) return <div className="screen"><p className="center muted">Loading…</p></div>;
  return (
    <>
      <Main settings={settings} onChange={setSettings} openSettings={() => setEditing(true)} />
      {editing && <SettingsScreen initial={settings} onClose={(s) => { if (s) setSettings(s); setEditing(false); }} />}
    </>
  );
}

// ---------- settings ----------

function SettingsScreen({ initial, onClose }: { initial: Settings; onClose: (saved?: Settings) => void }) {
  const [s, setS] = useState<Settings>(initial);
  const [list, setList] = useState<ProvidersResponse | null>(null);
  const [listError, setListError] = useState("");
  const [error, setError] = useState("");
  const [showKey, setShowKey] = useState(false);

  useEffect(() => {
    invoke<ProvidersResponse>("list_providers").then(setList).catch((e) => setListError(String(e)));
  }, []);

  const current = list?.providers.find((p) => p.name === (s.provider || list.default_provider));
  const defaultLabel = list ? `Grammish default (${PROVIDER_LABEL[list.default_provider] ?? list.default_provider})` : "Grammish default";
  // A provider the admin turned off still works with the person's own key.
  const options = list ? Array.from(new Set([...list.providers.map((p) => p.name), "anthropic", "openai", "gemini"])) : [];

  async function save() {
    setError("");
    try {
      onClose(await invoke<Settings>("save_settings", { settings: s }));
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="screen overlay" role="dialog" aria-label="Settings">
      <div className="topbar">
        <span className="display small">Settings</span>
        <button className="btn-ghost small" onClick={() => onClose()}>Cancel</button>
      </div>
      <div className="body form">
        <fieldset>
          <legend className="eyebrow">Tone</legend>
          <div className="segmented" role="radiogroup" aria-label="Writing tone">
            {TONES.map((t) => (
              <button key={t.id} role="radio" aria-checked={s.tone === t.id} className={s.tone === t.id ? "on" : ""} onClick={() => setS({ ...s, tone: t.id })}>
                {t.label}
              </button>
            ))}
          </div>
        </fieldset>

        <label className="field">
          <span className="eyebrow">AI provider</span>
          <select value={s.provider} onChange={(e) => setS({ ...s, provider: e.target.value, model: "", own_key: e.target.value === s.provider ? s.own_key : "" })}>
            <option value="">{defaultLabel}</option>
            {options.map((name) => <option key={name} value={name}>{PROVIDER_LABEL[name] ?? name}</option>)}
          </select>
          {listError && <span className="error-text">{listError}</span>}
        </label>

        {s.provider && (
          <>
            <label className="field">
              <span className="eyebrow">Model</span>
              <input value={s.model} onChange={(e) => setS({ ...s, model: e.target.value })} placeholder={current?.default_model ?? "Default model"} spellCheck={false} className="mono" />
              <span className="hint">Leave empty for the default.</span>
            </label>
            <label className="field">
              <span className="eyebrow">Your own API key (optional)</span>
              <div className="row">
                <input type={showKey ? "text" : "password"} value={s.own_key} onChange={(e) => setS({ ...s, own_key: e.target.value })} placeholder="Paste a key to use your own account" spellCheck={false} autoComplete="off" className="grow mono" />
                <button className="btn-ghost small" onClick={() => setShowKey(!showKey)} aria-label={showKey ? "Hide key" : "Show key"}>{showKey ? "Hide" : "Show"}</button>
              </div>
              <span className="hint">
                Grammish is free without one. With a key, checks go through your {PROVIDER_LABEL[s.provider] ?? s.provider} account and
                have no daily limit. It stays on this computer and is never stored by Grammish.
              </span>
            </label>
          </>
        )}
        {error && <p className="error-text">{error}</p>}
      </div>
      <footer className="bar">
        <span>Saved on this computer</span>
        <button className="btn small" onClick={save}>Save</button>
      </footer>
    </div>
  );
}

// ---------- signed in ----------

function Main({ settings, onChange, openSettings }: { settings: Settings; onChange: (s: Settings) => void; openSettings: () => void }) {
  const tone = settings.tone;
  const [toneError, setToneError] = useState("");
  const [status, setStatus] = useState<StatusEvent>({ state: "watching", message: "" });
  const [result, setResult] = useState<SuggestionsEvent | null>(null);
  const [pause, setPause] = useState<PauseEvent>({ paused: false, until_ms: null });
  const [dismissed, setDismissed] = useState<number[]>([]);
  const [copied, setCopied] = useState<number | null>(null);
  const [menu, setMenu] = useState(false);

  useEffect(() => {
    const offs = [
      listen<StatusEvent>("status", (e) => setStatus(e.payload)),
      listen<SuggestionsEvent>("suggestions", (e) => { setResult(e.payload); setDismissed([]); setCopied(null); }),
      listen<PauseEvent>("pause", (e) => setPause(e.payload)),
    ];
    return () => offs.forEach((p) => p.then((off) => off()));
  }, []);

  const setPaused = (value: boolean, minutes?: number) => {
    setMenu(false);
    invoke("set_paused", { value, minutes: minutes ?? null });
  };

  async function pickTone(t: Tone) {
    setToneError("");
    try {
      onChange(await invoke<Settings>("set_tone", { tone: t }));
    } catch (e) {
      setToneError(String(e));
    }
  }

  async function copy(s: Suggestion) {
    await navigator.clipboard.writeText(s.replacement);
    setCopied(s.id);
  }

  const open = (result?.suggestions ?? []).filter((s) => !dismissed.includes(s.id));
  const footer = result && (
    <footer className="bar">
      <span>{PROVIDER_LABEL[result.provider] ?? result.provider} · <span className="mono">{result.model}</span></span>
      <span>{result.elapsed_ms} ms</span>
    </footer>
  );

  // Full-screen states first.
  if (pause.paused) {
    const until = pause.until_ms ? new Date(pause.until_ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) : null;
    return (
      <Centered
        icon={<IconPause />} tone="neutral" title="Paused"
        body={until ? `Grammish isn’t reading anything you type. It resumes at ${until}.` : "Grammish isn’t reading anything you type. Resume when you’re ready."}
        action={<button className="btn wide" onClick={() => setPaused(false)}>Resume</button>}
      />
    );
  }
  const errorView = errorScreen(status, openSettings);
  if (errorView) return errorView;

  const checking = status.state === "checking";
  return (
    <div className="screen">
      <div className="topbar">
        <span className="inline-status">
          <span className="dot" style={{ background: checking ? "var(--primary)" : "var(--success)" }} />
          {checking ? `Checking ${status.message || ""}…` : "Watching what you type"}
        </span>
        <div className="row">
        <button className="pill icon-only" onClick={openSettings} aria-label="Settings"><IconGear /></button>
        <div className="menu-wrap">
          <button className="pill" onClick={() => setMenu(!menu)} aria-expanded={menu} aria-haspopup="menu">
            <IconPause small /> Pause
          </button>
          {menu && (
            <div className="menu" role="menu">
              <button role="menuitem" onClick={() => setPaused(true, 30)}>For 30 minutes</button>
              <button role="menuitem" onClick={() => setPaused(true, 60)}>For 1 hour</button>
              <button role="menuitem" onClick={() => setPaused(true)}>Until I resume</button>
            </div>
          )}
        </div>
        </div>
      </div>
      <div className="tone-row">
        <div className="segmented" role="radiogroup" aria-label="Writing tone">
          {TONES.map((t) => (
            <button key={t.id} role="radio" aria-checked={tone === t.id} className={tone === t.id ? "on" : ""} onClick={() => pickTone(t.id)}>
              {t.label}
            </button>
          ))}
        </div>
        {toneError && <p className="error-text">{toneError}</p>}
      </div>

      {!result ? (
        <div className="body center-col">
          <img className="logo-big soft" src={mark} alt="" />
          <h1 className="display">Start typing</h1>
          <p className="lead">Write in English in any app. When you pause for a second, suggestions show up here.</p>
        </div>
      ) : open.length === 0 ? (
        <>
          <div className="body center-col">
            <span className="badge-icon brand"><IconCheck /></span>
            <h1 className="display">Looks good</h1>
            <p className="lead">
              {result.suggestions.length ? "All suggestions handled." : `No suggestions for your last text${result.app ? ` in ${appName(result.app)}` : ""}.`}{" "}
              Grammish checks again when you pause.
            </p>
          </div>
          <div className="card stats">
            <div className="eyebrow">This session</div>
            <div className="grid3">
              <Stat n={result.session.checks} label="checks" />
              <Stat n={result.session.suggestions} label="suggestions" />
              <Stat n={result.session.apps} label={result.session.apps === 1 ? "app" : "apps"} />
            </div>
          </div>
          <RewriteBox key={result.text} text={result.text} app={result.app} tone={tone} />
        </>
      ) : (
        <>
          <div className="card snippet">
            <div className="eyebrow">{result.app || "Text"}</div>
            <Highlighted text={result.text} suggestions={open} />
          </div>
          <RewriteBox key={result.text} text={result.text} app={result.app} tone={tone} />
          <div className="list-head">
            <span className="display small">{open.length} {open.length === 1 ? "suggestion" : "suggestions"}</span>
            {copied !== null && <span className="muted small-text">Copied to clipboard</span>}
          </div>
          <div className="list">
            {open.map((s) => (
              <div key={s.id} className="card suggestion">
                <span className={`kind ${s.type}`}><span className="dot" />{KIND_LABEL[s.type]}</span>
                <div className="diff"><del>{s.original}</del> → <ins>{s.replacement}</ins></div>
                <p className="why">{s.explanation}</p>
                <div className="row">
                  <button className="btn small" onClick={() => copy(s)}>{copied === s.id ? "Copied" : "Copy fix"}</button>
                  <button className="btn-ghost small push" onClick={() => setDismissed([...dismissed, s.id])}>Dismiss</button>
                </div>
              </div>
            ))}
          </div>
        </>
      )}
      {footer}
    </div>
  );
}

function errorScreen(status: StatusEvent, openSettings: () => void): ReactNode {
  const retry = <p className="muted small-text">Grammish tries again on your next pause.</p>;
  const settings = <button className="btn wide" onClick={openSettings}>Open settings</button>;
  switch (status.state) {
    case "offline":
      return <Centered icon={<IconWifiOff />} tone="grammar" title="Can’t reach Grammish"
        body="Check your internet connection. Grammish will try again on your next pause." action={retry} />;
    case "rate_limited":
      return <Centered icon={<IconClock />} tone="brand" title="Taking a short break"
        body="You’re typing fast. Checks resume in a few seconds, nothing to do." />;
    case "daily_limit":
      return <Centered icon={<IconClock />} tone="brand" title="That’s all for today"
        body={status.message || "Today’s free checks are used up. They come back tomorrow."}
        action={<button className="btn wide" onClick={openSettings}>Add your own API key</button>} />;
    case "provider_error":
      return <Centered icon={<IconAlert />} tone="spelling" title="The AI provider didn’t answer"
        body={`${status.message || "The provider returned an error."} If you use your own API key, check it in Settings.`}
        action={settings} />;
    case "unsupported":
      return <Centered icon={<IconAlert />} tone="spelling" title="Not supported here" body={status.message} />;
    case "error":
      return <Centered icon={<IconAlert />} tone="spelling" title="Something went wrong" body={status.message} action={retry} />;
    default:
      return null;
  }
}

// ---------- pieces ----------

/** Rewrites the whole last text in the chosen tone, on demand. */
function RewriteBox({ text, app, tone }: { text: string; app: string; tone: Tone }) {
  const [busy, setBusy] = useState(false);
  const [out, setOut] = useState<(RewriteResult & { tone: Tone }) | null>(null);
  const [error, setError] = useState("");
  const [copied, setCopied] = useState(false);
  const label = TONES.find((t) => t.id === tone)?.label ?? tone;

  async function run() {
    setBusy(true);
    setError("");
    setCopied(false);
    try {
      const r = await invoke<RewriteResult>("rewrite", { text, appName: app, tone });
      setOut({ ...r, tone });
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function copy() {
    if (!out) return;
    await navigator.clipboard.writeText(out.rewrite);
    setCopied(true);
  }

  if (out && out.tone === tone) {
    return (
      <div className="card rewrite">
        <span className="kind tone"><span className="dot" />Rewrite · {label}</span>
        <p className="rewrite-text">{out.rewrite}</p>
        {out.summary && <p className="why">{out.summary}</p>}
        <div className="row">
          <button className="btn small" onClick={copy}>{copied ? "Copied" : "Copy rewrite"}</button>
          <button className="btn-ghost small push" onClick={() => setOut(null)}>Close</button>
        </div>
      </div>
    );
  }
  return (
    <div className="rewrite-cta">
      <button className="btn-secondary wide" onClick={run} disabled={busy}>
        {busy ? "Rewriting…" : `Rewrite as ${label.toLowerCase()}`}
      </button>
      {error && <p className="error-text">{error}</p>}
    </div>
  );
}

/** The checked text with wavy underlines; long texts are cut around the suggestions. */
function Highlighted({ text, suggestions }: { text: string; suggestions: Suggestion[] }) {
  const sorted = [...suggestions].sort((a, b) => a.start - b.start);
  let from = 0;
  let to = text.length;
  if (text.length > 360 && sorted.length) {
    from = Math.max(0, sorted[0].start - 80);
    to = Math.min(text.length, Math.max(sorted[sorted.length - 1].end + 80, from + 360));
  }
  const parts: ReactNode[] = [];
  let cursor = from;
  for (const s of sorted) {
    if (s.start < cursor || s.end > to) continue;
    parts.push(text.slice(cursor, s.start));
    parts.push(<span key={s.id} className={`wave ${s.type}`}>{text.slice(s.start, s.end)}</span>);
    cursor = s.end;
  }
  parts.push(text.slice(cursor, to));
  return <p className="snippet-text">{from > 0 && "… "}{parts}{to < text.length && " …"}</p>;
}

function Centered({ icon, tone, title, body, action, footer }: {
  icon: ReactNode;
  tone: "brand" | "neutral" | "grammar" | "spelling";
  title: string;
  body: string;
  action?: ReactNode;
  footer?: ReactNode;
}) {
  return (
    <div className="screen">
      <div className="body center-col">
        <span className={`badge-icon ${tone}`}>{icon}</span>
        <h1 className="display">{title}</h1>
        <p className="lead">{body}</p>
        {action}
      </div>
      {footer}
    </div>
  );
}

function Stat({ n, label }: { n: number; label: string }) {
  return <div><div className="stat-n">{n}</div><div className="stat-l">{label}</div></div>;
}

function appName(exe: string) {
  return exe.replace(/\.exe$/i, "");
}

// ---------- icons (inline stroke SVG) ----------

const svg = { fill: "none", stroke: "currentColor", strokeWidth: 2, strokeLinecap: "round" as const, strokeLinejoin: "round" as const, "aria-hidden": true };
function IconGear() { return <svg width="14" height="14" viewBox="0 0 24 24" {...svg}><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></svg>; }
function IconCheck() { return <svg width="26" height="26" viewBox="0 0 24 24" {...svg} strokeWidth={2.2}><path d="m5 12 5 5 9-10" /></svg>; }
function IconPause({ small }: { small?: boolean }) {
  const s = small ? 12 : 26;
  return <svg width={s} height={s} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 5h4v14H7zM13 5h4v14h-4z" /></svg>;
}
function IconWifiOff() { return <svg width="26" height="26" viewBox="0 0 24 24" {...svg}><path d="M2 8.8a15 15 0 0 1 20 0" /><path d="M5 12.5a10 10 0 0 1 14 0" /><path d="M8.5 16a5 5 0 0 1 7 0" /><path d="M3 3l18 18" /></svg>; }
function IconClock() { return <svg width="26" height="26" viewBox="0 0 24 24" {...svg}><circle cx="12" cy="12" r="9" /><path d="M12 7v5l3 2" /></svg>; }
function IconAlert() { return <svg width="26" height="26" viewBox="0 0 24 24" {...svg}><path d="M12 3 2 21h20L12 3z" /><path d="M12 10v5" /><path d="M12 18h.01" /></svg>; }
