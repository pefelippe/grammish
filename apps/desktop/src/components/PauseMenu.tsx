import { useState } from "react";
import { useT } from "../i18n";
import { commands } from "../lib/commands";
import { IconPauseLine } from "./icons";

/** The "Pause" pill: for 30 minutes, an hour, or until resumed. */
export function PauseMenu() {
  const t = useT();
  const [open, setOpen] = useState(false);

  function pause(minutes?: number) {
    setOpen(false);
    commands.setPaused(true, minutes);
  }

  return (
    <div className="menu-wrap">
      <button className="icon-btn" onClick={() => setOpen(!open)} aria-expanded={open} aria-haspopup="menu" aria-label={t.pause} title={t.pause}>
        <IconPauseLine />
      </button>
      {open && (
        <div className="menu" role="menu">
          <button role="menuitem" onClick={() => pause(30)}>{t.for30}</button>
          <button role="menuitem" onClick={() => pause(60)}>{t.for1h}</button>
          <button role="menuitem" onClick={() => pause()}>{t.untilResume}</button>
        </div>
      )}
    </div>
  );
}
