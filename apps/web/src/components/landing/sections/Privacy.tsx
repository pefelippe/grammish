import { wrap } from "../Section";

const FACTS = [
  { big: "0", body: "words sent to a server with the local model" },
  { big: "MIT", body: "open source: read every line of the code" },
  { big: "No", body: "account, email or tracking to get started" },
];

export function Privacy() {
  return (
    <section id="privacy" className="scroll-mt-24 bg-brand text-white">
      <div className={`${wrap} reveal flex flex-col items-center gap-10 py-24 text-center`}>
        <div className="flex flex-col items-center gap-3">
          <p className="text-xs font-semibold text-white/85">Privacy</p>
          <h2 className="font-display text-[32px] font-bold leading-[1.1] md:text-[36px]">Private by design, not by promise</h2>
          <p className="max-w-[640px] leading-relaxed text-brand-tint">
            With the local model, your text is checked on your computer and never sent anywhere. Audio from calls is transcribed locally and never saved.
          </p>
        </div>
        <div className="grid w-full gap-4 text-left [grid-template-columns:repeat(auto-fit,minmax(240px,1fr))]">
          {FACTS.map((f) => (
            <div key={f.big} className="flex flex-col gap-2 rounded-[10px] bg-white p-6 text-ink">
              <span className="font-display text-[40px] font-bold leading-none text-headline">{f.big}</span>
              <span className="text-[15px] text-ink-soft">{f.body}</span>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}
