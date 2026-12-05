import { KINDS } from "@/content/landing";
import { KindLabel } from "../kinds";
import { Eyebrow, Heading, Lead, Section } from "../Section";

export function WhatItCatches() {
  return (
    <Section className="flex flex-wrap gap-x-20 gap-y-12">
      <div className="min-w-0 flex-[1_1_320px]">
        <Eyebrow>What it catches</Eyebrow>
        <Heading>More than a spell checker.</Heading>
        <Lead className="max-w-[380px]">Four kinds of help, each with a short reason, so every fix teaches you something.</Lead>
      </div>
      <ul className="min-w-0 flex-[2_1_560px] border-t border-line">
        {KINDS.map((k) => (
          <li key={k.kind} className="grid items-baseline gap-2 border-b border-line py-[30px] md:grid-cols-3 md:gap-6">
            <KindLabel kind={k.kind} />
            <span className="text-[19px]"><span className="text-muted line-through">{k.from}</span> → {k.to}</span>
            <span className="text-[15px] text-ink-soft">{k.why}</span>
          </li>
        ))}
      </ul>
    </Section>
  );
}
