import { AI_OPTIONS } from "@/content/landing";
import { Check, Heading, Lead, wrap } from "../Section";

/** The difference: the AI is yours to pick, local by default. */
export function AiChoice() {
  return (
    <section id="ai" className="scroll-mt-24 border-y border-selected bg-ground">
      <div className={`${wrap} reveal flex flex-col gap-10 py-24`}>
        <div className="flex flex-col items-center text-center">
          <Heading>Your AI, your choice</Heading>
          <Lead className="max-w-[620px]">Start with the free model that runs on your computer. Prefer a cloud model? Paste your own key. Switch any time.</Lead>
        </div>
        <div className="grid gap-4 [grid-template-columns:repeat(auto-fit,minmax(280px,1fr))]">
          {AI_OPTIONS.map((o) => (
            <div key={o.name} className={`relative flex flex-col gap-3.5 rounded-[10px] bg-white p-[26px] ${o.main ? "border-2 border-brand" : "border border-line"}`}>
              {o.main && <span className="absolute -top-3 left-6 rounded-full bg-brand px-2.5 py-0.5 text-[11px] font-semibold text-white">Default</span>}
              <p className={`text-xs font-semibold ${o.main ? "text-brand" : "text-muted"}`}>{o.eyebrow}</p>
              <h3 className="font-display text-2xl font-bold text-headline">{o.name}</h3>
              <p className="text-[15px] leading-normal text-ink-soft">{o.body}</p>
              <ul className="flex flex-col gap-2">
                {o.points.map((p) => <li key={p} className="flex gap-2.5 text-[15px] text-ink-soft"><Check />{p}</li>)}
              </ul>
            </div>
          ))}
        </div>
        <p className="text-center text-[13px] text-muted">OpenAI keys work too.</p>
      </div>
    </section>
  );
}
