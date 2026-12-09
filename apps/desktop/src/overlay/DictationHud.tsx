import { useEffect, useState } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { useT } from "../i18n";
import { createStore, useStore } from "../lib/store";

/** What src-tauri/src/dictation.rs says is happening. */
interface HudState {
  state: "listening" | "writing" | "error" | "hidden";
  code: "" | "meeting" | "no_model" | "no_field" | "silence" | "focus_moved" | "failed";
  message: string;
}

const hud = createStore<HudState & { since: number }>({ state: "hidden", code: "", message: "", since: 0 });

/** Listens to Rust for the dictation window. Call once, before the first render. */
export function startDictationBridge() {
  getCurrentWebviewWindow().listen<HudState>("dictation:state", (e) => hud.set({ ...e.payload, since: Date.now() }));
}

/** The pill at the bottom of the screen while dictating. */
export function DictationHud() {
  const t = useT();
  const s = useStore(hud);
  if (s.state === "hidden") return null;
  return (
    <div className="hud-wrap">
      <div className="hud" role="status">
        {s.state === "listening" && (
          <>
            <span className="hud-dot rec" />
            <span className="hud-bars" aria-hidden="true"><i /><i /><i /><i /><i /></span>
            <span className="hud-text">{t.dictationListening}</span>
            <Elapsed since={s.since} />
          </>
        )}
        {s.state === "writing" && (
          <>
            <span className="hud-spin" />
            <span className="hud-text">{t.dictationWriting}</span>
          </>
        )}
        {s.state === "error" && (
          <>
            <span className="hud-dot warn" />
            <span className="hud-text">{s.code && s.code !== "failed" ? t.dictationErrors[s.code] : s.message || t.dictationErrors.failed}</span>
          </>
        )}
      </div>
    </div>
  );
}

function Elapsed({ since }: { since: number }) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(id);
  }, []);
  const s = Math.max(0, Math.floor((now - since) / 1000));
  return <span className="hud-time">{Math.floor(s / 60)}:{String(s % 60).padStart(2, "0")}</span>;
}
