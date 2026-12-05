import { TONE_POINTS } from "@/content/landing";
import { CheckIcon } from "../icons";
import { Eyebrow, Heading, Lead, Section } from "../Section";
import { ToneDemo } from "../ToneDemo";

export function Tones() {
  return (
    <Section id="tones" className="flex flex-wrap items-center gap-16 pt-[120px]">
      <div className="min-w-0 flex-1 basis-[380px]">
        <Eyebrow className="!text-tone">Tones and Rewrite</Eyebrow>
        <Heading>Sound right to every reader.</Heading>
        <Lead>
          Pick Neutral, Formal or Casual. Suggestions follow your tone, and Rewrite turns a whole message around in one
          click, keeping your facts and your length.
        </Lead>
        <ul className="mt-6 flex flex-col gap-3 text-base">
          {TONE_POINTS.map((t) => (
            <li key={t} className="flex items-center gap-2.5"><CheckIcon color="var(--color-tone)" />{t}</li>
          ))}
        </ul>
      </div>
      <ToneDemo />
    </Section>
  );
}
