import { DownloadCta } from "../DownloadCta";
import { Section } from "../Section";

export function FinalCta() {
  return (
    <Section id="download" className="py-[120px]">
      <div className="relative flex flex-wrap items-center justify-between gap-8 overflow-hidden rounded-[28px] bg-brand px-6 py-16 text-white sm:px-12">
        <svg viewBox="0 0 64 64" aria-hidden="true" className="pointer-events-none absolute -bottom-[90px] -right-[60px] size-80 opacity-[0.12]">
          <path d="M19 25.5l8.5 8.5L45 16.5" fill="none" stroke="#fff" strokeWidth="6.5" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M14 46.5q4.5-5.5 9 0t9 0t9 0t9 0" fill="none" stroke="#fff" strokeWidth="4.5" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
        <div className="relative min-w-0 flex-1 basis-[400px]">
          <h2 className="font-display text-[40px] font-semibold leading-[1.08] tracking-[-0.015em] md:text-[48px]">Send your next message with confidence.</h2>
          <p className="mt-3.5 text-lg leading-relaxed text-[#DCE6FA]">Free and ready in two minutes. Windows today, macOS next.</p>
        </div>
        <div className="relative min-w-0 flex-1 basis-[360px] md:max-w-[460px]">
          <DownloadCta dark />
        </div>
      </div>
    </Section>
  );
}
