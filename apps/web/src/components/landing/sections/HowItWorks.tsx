import { STEPS } from "@/content/landing";
import { Eyebrow, Heading, Section } from "../Section";

export function HowItWorks() {
  return (
    <Section id="how">
      <Eyebrow>How it works</Eyebrow>
      <Heading>Up and running in two minutes.</Heading>
      <ol className="mt-[72px] grid gap-14 md:grid-cols-3">
        {STEPS.map((s, i) => (
          <li key={s.title} className="border-t border-ink pt-7">
            <div className="font-display text-[22px] text-brand">{String(i + 1).padStart(2, "0")}</div>
            <h3 className="mt-[18px] text-[21px] font-semibold">{s.title}</h3>
            <p className="mt-3 leading-relaxed text-ink-soft">{s.body}</p>
          </li>
        ))}
      </ol>
    </Section>
  );
}
