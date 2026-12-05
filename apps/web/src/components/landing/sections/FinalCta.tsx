import { DownloadCta } from "../DownloadCta";
import { wrap } from "../Section";

export function FinalCta() {
  return (
    <section id="download" className={`${wrap} reveal scroll-mt-24 pb-32 pt-32 text-center md:pb-40 md:pt-[200px]`}>
      <h2 className="mx-auto max-w-[760px] font-display text-[44px] font-normal leading-[1.06] tracking-[-0.02em] md:text-[64px]">
        Send your next message with confidence.
      </h2>
      <p className="mt-6 text-[19px] text-ink-soft">Free and ready in two minutes. Windows today, macOS next.</p>
      <div className="mt-11">
        <DownloadCta note={false} />
      </div>
    </section>
  );
}
