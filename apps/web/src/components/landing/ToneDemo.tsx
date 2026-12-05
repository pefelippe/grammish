"use client";

import { useState } from "react";
import { TONES, type Tone } from "@/lib/tones";

// Fixed examples: the landing page never calls the API.
const ORIGINAL = "hey, i need the report by friday. its already late and the client keep asking about it.";
const REWRITES: Record<Tone, { text: string; note: string }> = {
  neutral: {
    text: "I need the report by Friday. It’s already late, and the client keeps asking about it.",
    note: "Fixed the capitals, “it’s” and “keeps”, and kept your words.",
  },
  formal: {
    text: "Could you please send the report by Friday? It is already overdue, and the client has asked about it several times.",
    note: "Turned the demand into a polite request, ready for a client thread.",
  },
  casual: {
    text: "Hey! Could you get me the report by Friday? It’s running late and the client keeps asking about it.",
    note: "Kept it light and friendly, with the fixes in place.",
  },
};

export function ToneDemo() {
  const [tone, setTone] = useState<Tone>("formal");
  const r = REWRITES[tone];

  return (
    <div className="min-w-0 flex-1 basis-[480px] rounded-[22px] border border-line bg-white p-7 shadow-[0_30px_60px_-34px_rgba(103,65,217,0.35)]">
      <div className="text-[11px] font-semibold uppercase tracking-[0.08em] text-muted">You wrote</div>
      <p className="mt-2 text-base leading-relaxed text-ink-soft">{ORIGINAL}</p>

      <div className="mt-6 grid grid-cols-3 gap-1 rounded-xl bg-[#efede8] p-1" role="radiogroup" aria-label="Tone">
        {TONES.map((t) => (
          <button
            key={t.id} role="radio" aria-checked={tone === t.id} onClick={() => setTone(t.id)}
            className={`min-h-10 rounded-[9px] text-sm font-medium transition ${tone === t.id ? "bg-white text-ink shadow-[0_1px_2px_rgba(22,24,29,0.12)]" : "text-ink-soft hover:text-ink"}`}
          >
            {t.label}
          </button>
        ))}
      </div>

      <div key={tone} className="tone-swap mt-5 rounded-[14px] bg-[#F6F3FE] p-5" aria-live="polite">
        <span className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.08em] text-tone">
          <span className="size-[7px] rounded-full bg-tone" />
          Rewrite · {TONES.find((t) => t.id === tone)?.label}
        </span>
        <p className="mt-2.5 text-lg leading-relaxed">{r.text}</p>
        <p className="mt-2.5 text-sm leading-normal text-ink-soft">{r.note}</p>
      </div>
    </div>
  );
}
