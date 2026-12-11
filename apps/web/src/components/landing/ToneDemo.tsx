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

const label = "text-xs font-semibold uppercase tracking-[0.08em]";

export function ToneDemo() {
  const [tone, setTone] = useState<Tone>("formal");
  const r = REWRITES[tone];

  return (
    <div className="w-full max-w-[480px] rounded-[10px] border-[1.5px] border-brand bg-white p-6 shadow-[0_18px_40px_-18px_rgba(22,24,29,0.35)] md:p-8">
      <p className={`${label} text-muted`}>You wrote</p>
      <p className="mt-2.5 text-ink-soft">{ORIGINAL}</p>

      <div className="mt-7 grid grid-cols-3 gap-1 rounded-full bg-selected p-1" role="radiogroup" aria-label="Tone">
        {TONES.map((t) => (
          <button
            key={t.id} role="radio" aria-checked={tone === t.id} onClick={() => setTone(t.id)}
            className={`min-h-11 rounded-full text-sm font-medium transition ${
              tone === t.id ? "bg-white text-ink shadow-[0_1px_3px_rgba(22,24,29,0.12)]" : "text-ink-soft hover:text-ink"
            }`}
          >
            {t.label}
          </button>
        ))}
      </div>

      <div key={tone} className="tone-swap" aria-live="polite">
        <p className={`${label} mt-7 text-brand`}>Rewrite · {TONES.find((t) => t.id === tone)?.label}</p>
        <p className="mt-2.5 text-lg leading-[1.55]">{r.text}</p>
        <p className="mt-3 text-[15px] text-muted">{r.note}</p>
      </div>
    </div>
  );
}
