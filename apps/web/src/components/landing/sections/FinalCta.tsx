import { DownloadCta } from "../DownloadCta";
import { Section } from "../Section";

/** Last push, beside the mark drawn large: a check over a wave. */
export function FinalCta() {
  return (
    <Section id="download" className="flex flex-wrap items-center gap-12">
      <div className="flex min-w-0 max-w-[480px] flex-[1_1_360px] flex-col gap-4">
        <h2 className="font-display text-[38px] font-bold leading-[1.05] tracking-[-0.01em] text-headline md:text-[44px]">Fewer mistakes, starting in two minutes</h2>
        <p className="leading-relaxed text-ink-soft">Download, run, type. Grammish updates itself.</p>
        <DownloadCta align="start" />
      </div>
      <div className="flex min-w-0 flex-[1_1_360px] justify-end">
        <svg width="440" height="220" viewBox="0 0 440 220" className="max-w-full" role="img" aria-label="The Grammish mark: a check over a wave">
          <path d="M140 84l50 50L300 24" fill="none" stroke="#027e6f" strokeWidth="36" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M30 186q47.5-52 95 0t95 0t95 0t95 0" fill="none" stroke="#027e6f" strokeWidth="26" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </div>
    </Section>
  );
}
