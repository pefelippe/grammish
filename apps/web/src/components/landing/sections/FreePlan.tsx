import { WINDOWS_URL } from "@/lib/site";
import { FREE_LIST } from "@/content/landing";
import { ButtonLink, Check, Heading, Lead, Section } from "../Section";

/** Where a pricing table would be: one plan, everything in it, $0. */
export function FreePlan() {
  return (
    <Section id="free" className="flex flex-col items-center gap-9">
      <div className="flex flex-col items-center text-center">
        <Heading>Everything is free. Really.</Heading>
        <Lead className="max-w-[600px]">No Pro plan, no trial, no word limit. Grammish is open source under the MIT license.</Lead>
      </div>
      <div className="flex w-full max-w-[820px] flex-wrap overflow-hidden rounded-[10px] border border-line">
        <div className="flex flex-[1_1_280px] flex-col gap-2.5 bg-brand-tint p-8">
          <p className="text-xs font-semibold text-brand">For everyone</p>
          <h3 className="font-display text-[26px] font-bold text-headline">Grammish</h3>
          <p className="flex items-baseline gap-1.5"><span className="font-display text-[44px] font-bold text-headline">$0</span><span className="text-xs text-muted">forever</span></p>
          <ButtonLink href={WINDOWS_URL} primary className="mt-2">Download for Windows →</ButtonLink>
        </div>
        <ul className="grid flex-[2_1_360px] content-center gap-x-6 gap-y-3.5 p-8 [grid-template-columns:repeat(auto-fit,minmax(220px,1fr))]">
          {FREE_LIST.map((f) => <li key={f} className="flex gap-2.5 text-[15px] text-ink-soft"><Check />{f}</li>)}
        </ul>
      </div>
    </Section>
  );
}
