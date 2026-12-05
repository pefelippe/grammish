import { PRIVACY } from "@/content/landing";
import { PrivacyGlyph } from "../icons";
import { Heading, Section } from "../Section";

export function Privacy() {
  return (
    <Section id="privacy" className="pt-[120px]">
      <div className="rounded-[28px] bg-ink px-6 py-14 text-white sm:px-12">
        <div className="text-[13px] font-semibold uppercase tracking-[0.08em] text-[#9DB8EE]">Privacy</div>
        <Heading className="max-w-[620px]">Private by design, not by promise.</Heading>
        <p className="mt-4 max-w-[620px] text-lg leading-relaxed text-[#C9CCD3]">
          And you can check: <a href="#open-source" className="text-white underline underline-offset-4">the code is open</a>.
        </p>
        <div className="mt-10 grid grid-cols-[repeat(auto-fit,minmax(220px,1fr))] gap-4">
          {PRIVACY.map((p) => (
            <div key={p.title} className="rounded-[18px] border border-white/10 bg-white/5 p-[22px] transition-colors duration-200 hover:bg-white/[0.08]">
              <PrivacyGlyph name={p.icon} />
              <h3 className="mt-3.5 text-[17px] font-semibold">{p.title}</h3>
              <p className="mt-2 text-[15px] leading-normal text-[#C9CCD3]">{p.body}</p>
            </div>
          ))}
        </div>
      </div>
    </Section>
  );
}
