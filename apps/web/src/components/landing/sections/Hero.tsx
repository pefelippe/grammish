import { DownloadCta } from "../DownloadCta";
import { HeroDemo } from "../HeroDemo";
import { wrap } from "../Section";

export function Hero() {
  return (
    <section id="top" className={`${wrap} flex flex-wrap items-center gap-16 pb-24 pt-[72px]`}>
      <div className="min-w-0 flex-1 basis-[440px]">
        <span className="inline-flex items-center gap-2 rounded-full border border-line bg-white py-1.5 pl-2 pr-3 text-[13px] font-medium text-ink-soft">
          <span className="pulse size-2 rounded-full bg-success" />
          Free · Open source · For Windows
        </span>
        <h1 className="mt-[22px] font-display text-5xl font-semibold leading-[1.03] tracking-[-0.025em] md:text-[60px]">
          Write with confidence, in every app.
        </h1>
        <p className="mt-[22px] max-w-[500px] text-[19px] leading-relaxed text-ink-soft">
          Grammish quietly checks what you type in Slack, Outlook, Word and your browser, in English or Brazilian
          Portuguese, and suggests clear, correct writing with a one-line reason. Free, open source and no account.
        </p>
        <div className="mt-8">
          <DownloadCta />
        </div>
      </div>
      <HeroDemo />
    </section>
  );
}
