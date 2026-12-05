import { FAQ } from "@/content/landing";
import { PlusIcon } from "../icons";
import { Eyebrow, Heading, Section } from "../Section";

export function Faq() {
  return (
    <Section id="faq" className="flex flex-wrap gap-x-20 gap-y-12">
      <div className="min-w-0 flex-[1_1_300px]">
        <Eyebrow>FAQ</Eyebrow>
        <Heading>Questions, answered.</Heading>
      </div>
      <div className="min-w-0 flex-[2_1_560px] border-t border-line">
        {FAQ.map((f) => (
          <details key={f.q} className="faq group border-b border-line">
            <summary className="flex cursor-pointer list-none items-center justify-between gap-6 py-7 text-[19px] font-medium [&::-webkit-details-marker]:hidden">
              {f.q}
              <span className="shrink-0 text-muted transition-transform duration-200 group-open:rotate-45" aria-hidden="true"><PlusIcon /></span>
            </summary>
            <p className="pb-7 pr-12 leading-relaxed text-ink-soft">{f.a}</p>
          </details>
        ))}
      </div>
    </Section>
  );
}
