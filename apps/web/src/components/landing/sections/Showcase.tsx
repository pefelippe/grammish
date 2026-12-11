import type { ReactNode } from "react";
import { ToneDemo } from "../ToneDemo";
import { Heading, Lead, wrap } from "../Section";

function Row({ title, body, children }: { title: string; body: string; children: ReactNode }) {
  return (
    <div className="reveal flex flex-wrap items-center gap-12">
      <div className="min-w-0 max-w-[440px] flex-[1_1_360px]">
        <Heading>{title}</Heading>
        <Lead>{body}</Lead>
      </div>
      <div className="flex min-w-0 flex-[1_1_400px] justify-center">{children}</div>
    </div>
  );
}

const pop = "rounded-[10px] border-[1.5px] border-brand bg-white shadow-[0_18px_40px_-18px_rgba(22,24,29,0.35)]";

/** Three rows, text beside a piece of the product. */
export function Showcase() {
  return (
    <section className={`${wrap} flex flex-col gap-28 pb-28`} aria-label="How it helps">
      <Row title="Every fix says why" body="Spelling, grammar, clarity and tone, each with a short reason. Accept it, dismiss it, or add the word to your dictionary, and it stops coming back.">
        <div className="relative h-[240px] w-[440px] max-w-full">
          <div className="absolute inset-x-0 right-[60px] top-0 rounded-[10px] border border-line bg-white px-5 py-[18px] text-[15px] leading-relaxed">
            <b>Release notes</b><br />The new build <span className="border-b-2 border-clarity">is able to make</span> the export faster.
          </div>
          <div className={`${pop} absolute left-[70px] right-0 top-[110px] flex flex-col gap-2 px-4 py-3.5 text-sm`}>
            <span className="text-[11px] font-semibold text-clarity">● Clarity</span>
            <span><del className="text-spelling">is able to make</del> <b className="text-brand">makes</b> the export faster.</span>
            <span className="text-xs text-muted">Shorter and more direct.</span>
            <span><span className="rounded-md bg-brand px-3 py-1.5 text-xs font-semibold text-white">Accept</span></span>
          </div>
        </div>
      </Row>
      <Row title="Your voice, in the tone you need" body="Neutral for docs, formal for clients, casual for chat. Pick it once, and every fix and rewrite follows it.">
        <ToneDemo />
      </Row>
      <Row title="English and Portuguese, both ways" body="It knows which one you are writing. Select any text and translate it the way a native would put it at work, numbers and dates included.">
        <div className="flex w-[400px] max-w-full flex-col gap-2.5 rounded-[10px] border-[1.5px] border-line bg-white px-4 py-3.5 shadow-[0_18px_40px_-18px_rgba(22,24,29,0.35)]">
          <span className="flex items-center gap-1.5 text-xs">
            <span className="flex rounded-full bg-selected p-0.5"><span className="px-2.5 py-0.5 text-ink-soft">Review</span><span className="rounded-full bg-white px-2.5 py-0.5 font-semibold">Translate</span></span>
            <span className="flex-1" />
            <span className="rounded-md bg-selected px-2 py-1 font-semibold">PT → EN <span className="text-brand">⇄</span></span>
          </span>
          <span className="text-[15px] leading-relaxed">Could you send me the deck by 3 PM?</span>
          <span className="flex items-center gap-2.5 border-t border-line pt-2.5">
            <span className="rounded-full bg-brand px-3.5 py-1.5 text-[13px] font-semibold text-white">Replace</span>
            <span className="text-xs font-medium text-brand">Copy</span>
          </span>
        </div>
      </Row>
    </section>
  );
}
