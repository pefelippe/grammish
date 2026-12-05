import { KindLabel } from "./kinds";

// A still product shot: a Slack message with two flagged words and the
// Grammish panel beside it. Decorative; the copy above says the same.

const wavy = (color: string) => ({ textDecoration: `underline wavy ${color}`, textUnderlineOffset: 5 });

export function HeroMockup() {
  return (
    <div className="relative mt-24 w-full max-w-[980px] text-left">
      <p className="sr-only">
        Example: in a Slack message, Grammish suggests “I have” for “I has” and “receive” for “recieve”.
      </p>
      <div aria-hidden="true">
        <div className="overflow-hidden rounded-[20px] border border-line bg-white shadow-[0_40px_80px_-48px_rgba(22,24,29,0.25)]">
          <div className="flex items-center gap-2 border-b border-[#F0EDE7] px-[22px] py-4">
            {[0, 1, 2].map((i) => <span key={i} className="size-2.5 rounded-full bg-line" />)}
            <span className="ml-3 text-[13px] text-muted">Slack · #client-acme</span>
          </div>
          <div className="max-w-[620px] px-7 pb-[190px] pt-10 text-lg leading-[1.9] md:px-11 md:pb-[150px]">
            <div className="mb-2.5 flex items-center gap-3">
              <span className="grid size-[34px] place-items-center rounded-[9px] bg-brand-tint text-sm font-semibold text-brand">M</span>
              <span className="text-[15px] font-semibold">Marcos</span>
              <span className="text-[13px] text-muted">just now</span>
            </div>
            Hi Anna, <span style={wavy("var(--color-grammar)")}>I has</span> reviewed the contract and we will{" "}
            <span style={wavy("var(--color-spelling)")}>recieve</span> the signed copy tomorrow. Send it now.
          </div>
        </div>
        <div className="absolute -bottom-10 right-3 flex w-[340px] max-w-[88%] flex-col gap-3.5 rounded-[18px] border border-line bg-white p-5 shadow-[0_30px_60px_-30px_rgba(22,24,29,0.3)] md:-right-6">
          <div className="flex justify-between text-[13px] text-muted">
            <span className="font-semibold text-ink">Grammish</span>
            <span>slack · 2 suggestions</span>
          </div>
          <Suggestion kind="grammar" from="I has" to="I have" why="Use “have” with “I”." />
          <Suggestion kind="spelling" from="recieve" to="receive" />
        </div>
      </div>
    </div>
  );
}

function Suggestion({ kind, from, to, why }: { kind: "grammar" | "spelling"; from: string; to: string; why?: string }) {
  return (
    <div className="border-t border-[#F0EDE7] pt-3.5">
      <KindLabel kind={kind} className="text-[11px]" />
      <div className="mt-1 text-[15px]"><span className="text-muted line-through">{from}</span> → <b>{to}</b></div>
      {why && <div className="mt-0.5 text-[13px] text-muted">{why}</div>}
    </div>
  );
}
