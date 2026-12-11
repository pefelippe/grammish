import type { ReactNode } from "react";
import { wrap } from "../Section";

function Card({ tint, title, body, children }: { tint: string; title: string; body: string; children: ReactNode }) {
  return (
    <div className="overflow-hidden rounded-[10px] border border-line bg-white">
      <div className={`flex h-[200px] items-center justify-center p-5 ${tint}`}>{children}</div>
      <div className="flex flex-col gap-1.5 px-[22px] pb-6 pt-5">
        <h3 className="font-display text-xl font-bold text-headline">{title}</h3>
        <p className="text-[15px] leading-normal text-ink-soft">{body}</p>
      </div>
    </div>
  );
}

const pop = "w-full rounded-[10px] border-[1.5px] border-brand bg-white px-3.5 py-3 shadow-[0_18px_40px_-18px_rgba(22,24,29,0.35)]";

/** Four cards, each with a small piece of the product on a tinted panel. */
export function Features() {
  return (
    <section id="features" className={`${wrap} reveal scroll-mt-24 pb-24`} aria-label="Features">
      <div className="grid gap-4 [grid-template-columns:repeat(auto-fit,minmax(250px,1fr))]">
        <Card tint="bg-brand-tint" title="Fixes as you type" body="An underline in Slack, Discord or Notepad. One click fixes it.">
          <div className={`${pop} flex flex-col gap-2 text-sm`}>
            <span className="text-[11px] font-semibold text-spelling">● Correctness</span>
            <span>I <del className="text-muted">has went</del> <b className="text-brand">went</b> to the meeting.</span>
            <span className="flex gap-2 text-xs"><span className="rounded-md bg-brand px-2.5 py-1 font-semibold text-white">Accept</span><span className="py-1 text-muted">Dismiss</span></span>
          </div>
        </Card>
        <Card tint="bg-upsell" title="Rewrite or translate" body="Select a sentence. Get it in your tone, or in the other language.">
          <div className={`${pop} flex flex-col gap-2 border-line text-sm`}>
            <span className="flex gap-1.5 text-xs"><span className="rounded-full bg-selected px-2.5 py-0.5 font-semibold">Review</span><span className="px-1 py-0.5 text-muted">Translate</span><span className="flex-1" /><span className="text-muted">Casual ▾</span></span>
            <span>Is this fix ready to go to the client <mark className="rounded-sm bg-brand-tint text-inherit shadow-[inset_0_-2px_0_var(--color-brand)]">yet</mark>?</span>
          </div>
        </Card>
        <Card tint="bg-flagged" title="Speak to write" body="Hold Ctrl+Shift+Space and talk. Clean, punctuated text comes out.">
          <div className="flex items-center gap-2.5 rounded-full bg-toast px-[18px] py-2.5 text-[13px] text-white">
            <span className="size-2.5 rounded-full bg-spelling" />Listening… let go to type
          </div>
        </Card>
        <Card tint="bg-[#fff3d9]" title="Meeting notes" body="Live captions in calls, and bullet notes saved to your Obsidian vault.">
          <div className="flex w-full flex-col gap-1.5 rounded-[10px] border border-line bg-white px-3.5 py-3 text-[13px]">
            <b className="text-sm">Weekly sync · notes</b>
            <span>• Ship the fix to the client on Friday</span>
            <span>• Ana reviews the copy</span>
            <span className="text-muted">Saved to Obsidian</span>
          </div>
        </Card>
      </div>
    </section>
  );
}
