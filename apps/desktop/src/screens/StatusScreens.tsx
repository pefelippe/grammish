import { useState, type ReactNode } from "react";
import { Centered } from "../components/Centered";
import { IconAlert, IconClock, IconGear, IconKey, IconPause, IconWifiOff } from "../components/icons";
import { useT, type Strings } from "../i18n";
import { commands } from "../lib/commands";
import { parseKeyPaste } from "../lib/keys";
import { saveSettings, useSettings } from "../lib/settings";
import { KNOWN_PROVIDERS, providerLabel } from "../lib/types";
import type { PauseEvent, StatusEvent } from "../lib/types";

/** Shown while monitoring is paused, with the time it resumes. */
export function PausedScreen({ pause }: { pause: PauseEvent }) {
  const t = useT();
  const until = pause.until_ms
    ? new Date(pause.until_ms).toLocaleTimeString(document.documentElement.lang, { hour: "2-digit", minute: "2-digit" })
    : null;
  return (
    <Centered
      icon={<IconPause />} tone="neutral" title={t.paused}
      body={until ? t.pausedUntil(until) : t.pausedOpen}
      action={<button className="btn wide" onClick={() => commands.setPaused(false)}>{t.resume}</button>}
    />
  );
}

/** True when the status needs the whole panel (offline, limits, errors). */
export function isProblem(status: StatusEvent) {
  return status.state !== "watching" && status.state !== "checking" && status.state !== "loading";
}

/** The full-panel message for a problem status. */
export function ProblemScreen({ status, onOpenSettings }: { status: StatusEvent; onOpenSettings: () => void }) {
  const t = useT();
  return problem(status, t, onOpenSettings);
}

function problem(status: StatusEvent, t: Strings, openSettings: () => void): ReactNode {
  const retry = <p className="muted small-text">{t.retry}</p>;
  const settingsButton = (label: string) => <button className="btn wide" onClick={openSettings}>{label}</button>;
  switch (status.state) {
    case "offline":
      return <Centered icon={<IconWifiOff />} tone="grammar" title={t.offlineTitle} body={t.offlineBody} action={retry} />;
    case "loading":
      return <Centered icon={<IconClock />} tone="brand" title={t.loadingTitle} body={t.loadingBody} />;
    case "rate_limited":
      return <Centered icon={<IconClock />} tone="brand" title={t.breakTitle} body={t.breakBody} />;
    case "daily_limit":
      return <Centered icon={<IconClock />} tone="brand" title={t.dailyTitle} body={t.dailyBody} action={settingsButton(t.addKey)} />;
    case "no_key":
      return <NoKeyScreen openSettings={openSettings} />;
    case "provider_error":
      return <Centered icon={<IconAlert />} tone="spelling" title={t.providerTitle} body={t.providerBody(status.message)} action={settingsButton(t.openSettings)} />;
    case "unsupported":
      return <Centered icon={<IconAlert />} tone="spelling" title={t.unsupportedTitle} body={status.message} />;
    case "error":
      return <Centered icon={<IconAlert />} tone="spelling" title={t.errorTitle} body={status.message} action={retry} />;
    default:
      return null;
  }
}

/** No key of the person's and the default provider failed: connect one right here. */
function NoKeyScreen({ openSettings }: { openSettings: () => void }) {
  const t = useT();
  const { settings } = useSettings();
  const [typed, setTyped] = useState("");
  const [note, setNote] = useState<{ text: string; ok: boolean } | null>(null);

  async function connect(text: string) {
    // A key we can't place goes to the provider already chosen, if there is one.
    const hit = parseKeyPaste(text) ?? (settings.provider && text.trim() ? { provider: settings.provider, key: text.trim() } : null);
    if (!hit) {
      setNote({ text: t.unknownKey, ok: false });
      return;
    }
    try {
      const model = hit.provider === settings.provider ? settings.model : "";
      await saveSettings({ ...settings, provider: hit.provider, model, keys: { ...settings.keys, [hit.provider]: hit.key } });
      setTyped("");
      setNote({ text: t.connectedRetry, ok: true });
    } catch (e) {
      setNote({ text: String(e), ok: false });
    }
  }

  return (
    <div className="screen">
      <div className="topbar">
        <span className="inline-status"><span className="dot" style={{ background: "var(--grammar)" }} />{t.notConnected}</span>
        <button className="pill icon-only" onClick={openSettings} aria-label={t.settings}><IconGear /></button>
      </div>
      <div className="body start-col">
        <span className="badge-icon brand square"><IconKey /></span>
        <h1 className="display">{t.noKeyTitle}</h1>
        <p className="lead">{t.noKeyBody}</p>
        <label className="field wide">
          <span className="eyebrow">{t.apiKey}</span>
          <input
            type="password" value={typed} placeholder={t.pasteKey} className="input mono"
            onChange={(e) => { setTyped(e.target.value); setNote(null); }}
            onPaste={(e) => {
              const text = e.clipboardData.getData("text");
              if (!parseKeyPaste(text)) return; // let it land in the field; Connect decides
              e.preventDefault();
              void connect(text);
            }}
            onKeyDown={(e) => e.key === "Enter" && void connect(typed)}
            spellCheck={false} autoComplete="off"
          />
          <span className={note?.ok ? "note-ok" : "hint"}>{note?.text ?? t.keyStaysHere}</span>
        </label>
        <button className="btn wide" onClick={() => void connect(typed)}>{t.connect}</button>
        <div className="key-links">
          <span>{t.getKeyFrom}</span>
          {KNOWN_PROVIDERS.map((name) => (
            <button key={name} className="link-btn" onClick={() => void commands.openKeyPage(name)}>{providerLabel(name)} ↗</button>
          ))}
        </div>
      </div>
    </div>
  );
}
