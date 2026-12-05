import { OPEN_SOURCE } from "@/content/landing";
import { REPO_URL } from "@/lib/site";
import { CheckIcon, CodeIcon } from "../icons";
import { Eyebrow, Heading, Lead, Section } from "../Section";

export function OpenSource() {
  return (
    <Section id="open-source" className="pt-[120px]">
      <div className="flex flex-wrap items-center gap-12 rounded-[28px] border border-line bg-white p-6 sm:p-12">
        <div className="min-w-0 flex-1 basis-[380px]">
          <Eyebrow>Open source</Eyebrow>
          <Heading>Every line is public.</Heading>
          <Lead>
            Don’t take our word for any of this. The app, the server and the rules we give the AI are all on GitHub, for
            anyone to read, run or improve.
          </Lead>
          <a href={REPO_URL} target="_blank" rel="noreferrer" className="btn mt-7 min-h-12 gap-2 rounded-xl px-6 text-base">
            <CodeIcon />
            View the code on GitHub
          </a>
        </div>
        <ul className="grid min-w-0 flex-1 basis-[380px] gap-3">
          {OPEN_SOURCE.map((o) => (
            <li key={o.title} className="lift flex gap-4 rounded-2xl border border-line bg-canvas p-5">
              <span className="mt-0.5 grid size-9 shrink-0 place-items-center rounded-full bg-brand-tint text-brand"><CheckIcon /></span>
              <span>
                <span className="block font-semibold">{o.title}</span>
                <span className="mt-1 block text-[15px] leading-normal text-ink-soft">{o.body}</span>
                <code className="mt-2 inline-block rounded-md bg-white px-2 py-0.5 font-mono text-[12px] text-ink-soft ring-1 ring-line">{o.path}</code>
              </span>
            </li>
          ))}
        </ul>
      </div>
    </Section>
  );
}
