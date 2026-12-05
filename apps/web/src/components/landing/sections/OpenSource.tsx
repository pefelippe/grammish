import { OPEN_SOURCE } from "@/content/landing";
import { REPO_URL } from "@/lib/site";
import { Eyebrow, Heading, Lead, PillLink, Section } from "../Section";

export function OpenSource() {
  return (
    <Section id="open-source" className="flex flex-wrap gap-x-20 gap-y-12">
      <div className="min-w-0 flex-[1_1_360px]">
        <Eyebrow>Open source</Eyebrow>
        <Heading>Every line is public.</Heading>
        <Lead className="max-w-[420px]">
          Don’t take our word for any of this. The app, the rules we give the AI and the tests that measure it are all on
          GitHub, for anyone to read, run or improve.
        </Lead>
        <PillLink href={REPO_URL} target="_blank" rel="noreferrer" className="mt-8 min-h-[50px]">View the code on GitHub</PillLink>
      </div>
      <ul className="min-w-0 flex-[1_1_480px] border-t border-line">
        {OPEN_SOURCE.map((o) => (
          <li key={o.title} className="border-b border-line py-[26px]">
            <div className="font-semibold">{o.title}</div>
            <code className="mt-1.5 block font-mono text-[13px] text-muted">{o.path}</code>
          </li>
        ))}
      </ul>
    </Section>
  );
}
