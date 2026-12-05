import { DownloadCta } from "../DownloadCta";
import { HeroMockup } from "../HeroMockup";
import { wrap } from "../Section";

export function Hero() {
  return (
    <section id="top" className={`${wrap} flex flex-col items-center pt-20 text-center md:pt-[120px]`}>
      <p className="text-sm tracking-[0.04em] text-muted">Free · Open source · For Windows</p>
      <h1 className="mt-7 max-w-[880px] font-display text-[48px] font-normal leading-[1.04] tracking-[-0.02em] md:text-[76px]">
        Write with confidence, in every app.
      </h1>
      <p className="mt-8 max-w-[620px] text-lg leading-relaxed text-ink-soft md:text-xl">
        Grammish quietly checks what you type in Slack, Outlook, Word and your browser, in English or Brazilian
        Portuguese, and suggests clear, correct writing with a one-line reason.
      </p>
      <div className="mt-11">
        <DownloadCta secondary={{ href: "#how", label: "See how it works" }} />
      </div>
      <HeroMockup />
    </section>
  );
}
