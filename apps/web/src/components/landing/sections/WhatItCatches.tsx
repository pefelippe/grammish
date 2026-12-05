import type { CSSProperties } from "react";
import { KINDS } from "@/content/landing";
import { COLORS, KindLabel } from "../kinds";
import { card, Eyebrow, Heading, Lead, Section } from "../Section";

export function WhatItCatches() {
  return (
    <Section className="pt-[120px]">
      <Eyebrow>What it catches</Eyebrow>
      <Heading className="max-w-[640px]">More than a spell checker.</Heading>
      <Lead className="max-w-[600px]">Four kinds of help, each with a short reason, so every fix teaches you something.</Lead>
      <div className="mt-11 grid grid-cols-[repeat(auto-fit,minmax(250px,1fr))] gap-4">
        {KINDS.map((k) => (
          <article key={k.kind} className={`${card} group overflow-hidden`}>
            <div className="px-6 py-7 text-xl leading-normal" style={{ background: k.tint }}>
              <span className="wave" style={{ textDecorationColor: COLORS[k.kind] } as CSSProperties}>{k.from}</span>
              <br />
              <b className="inline-block transition-transform duration-300 group-hover:translate-x-1">{k.to}</b>
            </div>
            <div className="px-6 pb-6 pt-5">
              <KindLabel kind={k.kind} />
              <p className="mt-2.5 text-[15px] leading-normal text-ink-soft">{k.why}</p>
            </div>
          </article>
        ))}
      </div>
    </Section>
  );
}
