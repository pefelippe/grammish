import type { ReactNode } from "react";
import { Centered } from "../components/Centered";
import { IconAlert, IconClock, IconPause, IconWifiOff } from "../components/icons";
import { useT, type Strings } from "../i18n";
import { commands } from "../lib/commands";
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
  return status.state !== "watching" && status.state !== "checking";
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
    case "rate_limited":
      return <Centered icon={<IconClock />} tone="brand" title={t.breakTitle} body={t.breakBody} />;
    case "daily_limit":
      return <Centered icon={<IconClock />} tone="brand" title={t.dailyTitle} body={t.dailyBody} action={settingsButton(t.addKey)} />;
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
