"use client";

import { useEffect, useState } from "react";
import { Mark } from "@/components/ui";
import { COLORS, Kind, KindLabel } from "./kinds";

// The hero animation: a message is typed, Grammish flags four issues, then
// each fix is applied until the message "looks good". Loops. People who ask
// for reduced motion see the flagged state, still.

type Seg = { t: string; fix?: string; kind?: Kind };

const SEGS: Seg[] = [
  { t: "Hi Anna, " },
  { t: "I has", fix: "I have", kind: "grammar" },
  { t: " reviewed the contract and we will " },
  { t: "recieve", fix: "receive", kind: "spelling" },
  { t: " the signed copy tomorrow. " },
  { t: "In order to be able to move forward", fix: "To move forward", kind: "clarity" },
  { t: ", we need the invoice. " },
  { t: "Send it now.", fix: "Could you send it today?", kind: "tone" },
];
const FLAGGED = SEGS.filter((s) => s.kind);
const TOTAL = SEGS.reduce((n, s) => n + s.t.length, 0);

interface Frame {
  typed: number; // characters typed so far
  flagged: number; // suggestions shown
  applied: number; // suggestions applied
}

const STILL: Frame = { typed: TOTAL, flagged: FLAGGED.length, applied: 0 };

export function HeroDemo() {
  const [f, setF] = useState<Frame>(STILL);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    let cancelled = false;
    const timers: number[] = [];
    const at = (ms: number, frame: Frame) => timers.push(window.setTimeout(() => !cancelled && setF(frame), ms));

    function cycle() {
      let t = 0;
      at(t, { typed: 0, flagged: 0, applied: 0 });
      t += 500;
      for (let c = 1; c <= TOTAL; c++) at((t += 26), { typed: c, flagged: 0, applied: 0 });
      t += 700;
      for (let i = 1; i <= FLAGGED.length; i++) at((t += 380), { typed: TOTAL, flagged: i, applied: 0 });
      t += 1800;
      for (let i = 1; i <= FLAGGED.length; i++) at((t += 950), { typed: TOTAL, flagged: FLAGGED.length, applied: i });
      t += 2600;
      timers.push(window.setTimeout(() => !cancelled && cycle(), t));
    }
    cycle();
    return () => {
      cancelled = true;
      timers.forEach(clearTimeout);
    };
  }, []);

  // Build the message text for this frame.
  let left = f.typed;
  let flagIdx = 0;
  const parts = SEGS.map((s, i) => {
    const visible = s.t.slice(0, Math.max(0, left));
    left -= s.t.length;
    if (!s.kind) return <span key={i}>{visible}</span>;
    const idx = flagIdx++;
    if (idx < f.applied) return <span key={i} className="demo-fixed">{s.fix}</span>;
    if (idx < f.flagged)
      return <span key={i} className="wave demo-flag" style={{ textDecorationColor: COLORS[s.kind] }}>{visible}</span>;
    return <span key={i}>{visible}</span>;
  });
  const typing = f.typed < TOTAL;
  const open = FLAGGED.slice(f.applied, f.flagged);
  const done = f.flagged === FLAGGED.length && f.applied === FLAGGED.length;

  return (
    <div className="relative min-w-0 flex-1 basis-[480px]">
      <p className="sr-only">
        Example: in a Slack message, Grammish suggests “I have” for “I has”, “receive” for “recieve”, a shorter phrase
        for “In order to be able to move forward”, and a politer “Could you send it today?” for “Send it now.”
      </p>
      <div aria-hidden="true">
        <div className="overflow-hidden rounded-[18px] border border-line bg-white shadow-[0_40px_80px_-36px_rgba(29,95,214,0.28)]">
          <div className="flex items-center gap-2 border-b border-line bg-canvas px-4 py-3">
            {[0, 1, 2].map((i) => <span key={i} className="size-2.5 rounded-full bg-line" />)}
            <span className="ml-2 text-[13px] text-muted">Slack · #client-acme</span>
          </div>
          <div className="min-h-[300px] px-6 pb-[132px] pt-6 text-base leading-[1.8]">
            <div className="mb-2.5 flex items-center gap-2.5">
              <span className="grid size-8 place-items-center rounded-lg bg-brand-tint text-sm font-semibold text-brand">M</span>
              <span className="text-[15px] font-semibold">Marcos</span>
              <span className="text-xs text-muted">{typing ? "typing…" : "just now"}</span>
            </div>
            {parts}
            {typing && <span className="demo-caret" />}
          </div>
        </div>
        <div className="relative -mt-28 ml-auto flex min-h-[160px] w-[340px] max-w-[92%] flex-col gap-2 rounded-[18px] border border-line bg-white p-3.5 shadow-[0_28px_50px_-24px_rgba(22,24,29,0.32)]">
          <div className="flex items-center justify-between px-1 pb-1.5">
            <span className="flex items-center gap-2 text-sm font-semibold"><Mark className="size-[18px]" />Grammish</span>
            <span className="text-xs text-muted">
              {typing ? "Watching…" : done ? "Looks good" : `slack.exe · ${open.length} ${open.length === 1 ? "suggestion" : "suggestions"}`}
            </span>
          </div>
          {open.map((s) => (
            <div key={s.kind} className="demo-card rounded-xl border border-line px-3 py-2.5">
              <KindLabel kind={s.kind!} />
              <div className="mt-1 text-sm">
                <span className="text-muted line-through">{s.t}</span> → <b>{s.fix}</b>
              </div>
            </div>
          ))}
          {done && (
            <div className="demo-card flex flex-1 flex-col items-center justify-center gap-2 py-4 text-sm text-ink-soft">
              <span className="grid size-9 place-items-center rounded-full bg-brand-tint text-brand">
                <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round"><path d="m5 12 5 5 9-10" /></svg>
              </span>
              All four fixes applied.
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
