"use client";

import { useState } from "react";

// Default models as seeded in services/api/migrations/001_init.sql.
const PROVIDERS = [
  { id: "anthropic", name: "Claude", model: "claude-opus-5-5" },
  { id: "openai", name: "OpenAI", model: "gpt-5-mini" },
  { id: "gemini", name: "Gemini", model: "gemini-2.5-flash" },
];

const Lock = () => (
  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V7a4 4 0 0 1 8 0v4" /></svg>
);

/** Illustration of the app's provider setting, on the landing page. */
export function ProviderPicker() {
  const [picked, setPicked] = useState("anthropic");
  return (
    <div className="flex min-w-0 flex-1 basis-[440px] flex-col gap-2.5">
      <div className="flex flex-col gap-2.5" role="radiogroup" aria-label="AI provider">
        {PROVIDERS.map((p) => {
          const on = picked === p.id;
          return (
            <button
              key={p.id} role="radio" aria-checked={on} onClick={() => setPicked(p.id)}
              className={`flex min-h-[72px] items-center justify-between gap-4 rounded-2xl bg-white px-5 py-3.5 text-left transition-[border-color,box-shadow] duration-200 ${
                on ? "border-2 border-brand shadow-[0_16px_32px_-22px_var(--color-brand)]" : "border border-line hover:border-[#d6d2c8]"
              }`}
            >
              <span className="flex flex-col gap-0.5">
                <span className="text-base font-semibold">{p.name}</span>
                <span className="font-mono text-[13px] text-muted">{p.model}</span>
              </span>
              <span className={`size-5 shrink-0 rounded-full transition-[border-width] ${on ? "border-[6px] border-brand" : "border-2 border-line"}`} />
            </button>
          );
        })}
      </div>
      <div className="mt-1.5 flex flex-wrap gap-2 text-[13px] text-ink-soft">
        <span className="inline-flex items-center gap-1.5 rounded-full border border-line bg-white px-3 py-2"><Lock />Your key, stored encrypted</span>
        <span className="inline-flex items-center rounded-full border border-line bg-white px-3 py-2">Or use ours, free</span>
      </div>
    </div>
  );
}
