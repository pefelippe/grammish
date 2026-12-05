import type { ReactNode } from "react";
import { Mark } from "@/components/ui";
import { COLORS } from "../kinds";
import { card, Eyebrow, Heading, Section } from "../Section";

export function HowItWorks() {
  return (
    <Section id="how" className="pt-[120px]">
      <Eyebrow>How it works</Eyebrow>
      <Heading>Up and running in two minutes.</Heading>
      <div className="mt-11 grid grid-cols-[repeat(auto-fit,minmax(280px,1fr))] gap-4">
        <Step n={1} title="Install the app" body="It lives in a slim panel beside your work and stays out of the way until it has something useful to say.">
          <div className="flex items-center gap-2.5 text-sm font-semibold"><Mark className="size-[22px]" />Installing Grammish</div>
          <div className="h-2 overflow-hidden rounded-full bg-line"><div className="bar-fill h-full w-full rounded-full bg-brand" /></div>
        </Step>
        <Step n={2} title="Make it yours" body="No account, no sign-in. Pick your tone and, if you like, your AI provider, right in the app.">
          <div className="grid grid-cols-3 gap-1 rounded-[10px] bg-[#efede8] p-1 text-center text-[13px] font-medium text-ink-soft">
            <span className="rounded-lg py-1.5">Neutral</span>
            <span className="tone-pick rounded-lg py-1.5">Formal</span>
            <span className="rounded-lg py-1.5">Casual</span>
          </div>
          <div className="flex items-center justify-between rounded-[10px] border border-line bg-white px-3 py-2 text-[13px]">
            <span className="text-ink-soft">AI provider</span><span className="font-semibold">Claude</span>
          </div>
        </Step>
        <Step n={3} title="Just write" body="Pause for a second and suggestions appear, in whatever app you’re using. Copy a fix or let it go.">
          <div className="text-[15px]">
            Thanks for <span className="wave loop-wave" style={{ textDecorationColor: COLORS.spelling }}>you’re</span> help<span className="demo-caret" />
          </div>
          <div className="loop-card self-start rounded-full border border-line bg-white px-2.5 py-1.5 text-[13px]">
            <span className="text-muted line-through">you’re</span> → <b>your</b>
          </div>
        </Step>
      </div>
    </Section>
  );
}

function Step({ n, title, body, children }: { n: number; title: string; body: string; children: ReactNode }) {
  return (
    <article className={`${card} flex flex-col gap-[18px] p-6`}>
      <div className="flex h-32 flex-col justify-center gap-3 rounded-[14px] border border-line bg-canvas p-[18px]">{children}</div>
      <div className="flex items-baseline gap-3">
        <span className="font-display text-[22px] font-semibold text-brand">{n}</span>
        <h3 className="text-[19px] font-semibold">{title}</h3>
      </div>
      <p className="text-[15px] leading-relaxed text-ink-soft">{body}</p>
    </article>
  );
}
