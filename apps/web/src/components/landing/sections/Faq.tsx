import { FAQ } from "@/content/landing";
import { PlusIcon } from "../icons";
import { Eyebrow, Heading, Section } from "../Section";

export function Faq() {
  return (
    <Section id="faq" className="flex flex-wrap gap-12 pt-[120px]">
      <div className="min-w-0 flex-1 basis-[280px]">
        <Eyebrow>FAQ</Eyebrow>
        <Heading>Questions, answered.</Heading>
        <p className="mt-4 text-[17px] leading-relaxed text-ink-soft">
          No account, no catch: download, open, write.
        </p>
      </div>
      <div className="min-w-0 flex-[2_1_520px] divide-y divide-line border-y border-line">
        {FAQ.map((f) => (
          <details key={f.q} className="faq group">
            <summary className="flex cursor-pointer list-none items-center justify-between gap-6 py-[22px] text-lg font-semibold [&::-webkit-details-marker]:hidden">
              {f.q}
              <span className="grid size-[30px] shrink-0 place-items-center rounded-full border border-line text-ink-soft transition-transform duration-300 group-open:rotate-45" aria-hidden="true">
                <PlusIcon />
              </span>
            </summary>
            <p className="pb-[22px] pr-12 text-base leading-relaxed text-ink-soft">{f.a}</p>
          </details>
        ))}
      </div>
    </Section>
  );
}
