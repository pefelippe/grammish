import { APPS } from "@/content/landing";

/** Endless strip of app names; the second copy only completes the loop. */
export function AppsStrip() {
  return (
    <section aria-label="Apps Grammish works in" className="overflow-hidden border-y border-line bg-white py-[22px]">
      <div className="marquee text-[17px] font-medium text-ink-soft">
        {APPS.map((a) => <span key={a}>{a}</span>)}
        {APPS.map((a) => <span key={`${a}-2`} aria-hidden="true">{a}</span>)}
      </div>
    </section>
  );
}
