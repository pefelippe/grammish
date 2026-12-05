import { Eyebrow, Heading, Lead, Section } from "../Section";
import { ToneDemo } from "../ToneDemo";

export function Tones() {
  return (
    <Section id="tones" className="flex flex-wrap items-center gap-x-24 gap-y-12">
      <div className="min-w-0 flex-[1_1_360px]">
        <Eyebrow className="text-tone">Tones and Rewrite</Eyebrow>
        <Heading>Sound right to every reader.</Heading>
        <Lead className="max-w-[440px]">
          Pick Neutral, Formal or Casual. Suggestions follow your tone, and Rewrite turns a whole message around in one
          click, keeping your facts and your length.
        </Lead>
      </div>
      <ToneDemo />
    </Section>
  );
}
