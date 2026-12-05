import { PRIVACY } from "@/content/landing";
import { Eyebrow, Heading, Section } from "../Section";

export function Privacy() {
  return (
    <Section id="privacy">
      <div className="rounded-[32px] bg-ink px-7 py-16 text-white md:px-[72px] md:py-[88px]">
        <Eyebrow className="text-[#9DB8EE]">Privacy</Eyebrow>
        <Heading className="max-w-[640px]">Private by design, not by promise.</Heading>
        <div className="mt-16 grid gap-x-[72px] gap-y-12 md:grid-cols-2">
          {PRIVACY.map((p) => (
            <div key={p.title}>
              <h3 className="text-[19px] font-semibold">{p.title}</h3>
              <p className="mt-2.5 leading-relaxed text-[#C9CCD3]">{p.body}</p>
            </div>
          ))}
        </div>
      </div>
    </Section>
  );
}
