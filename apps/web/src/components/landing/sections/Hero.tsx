import { DownloadCta } from "../DownloadCta";
import { wrap } from "../Section";

export function Hero() {
  return (
    <section id="top" className={`${wrap} flex flex-col items-center gap-6 pb-[72px] pt-20 text-center md:pt-[88px]`}>
      <h1 className="max-w-[900px] font-display text-[40px] font-bold leading-[1.05] tracking-[-0.01em] text-headline md:text-[54px]">
        Write it right, in every app. Free, for good.
      </h1>
      <p className="max-w-[720px] text-lg leading-relaxed text-ink-soft md:text-[19px]">
        Grammish fixes your English and Portuguese as you type, rewrites or translates any sentence in one click, and runs on the
        AI you choose: a private model on your computer, Claude or Gemini.
      </p>
      <div className="mt-2.5 w-full"><DownloadCta big /></div>
    </section>
  );
}
