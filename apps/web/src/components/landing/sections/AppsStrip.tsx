import { APPS } from "@/content/landing";
import { wrap } from "../Section";

export function AppsStrip() {
  return (
    <section aria-label="Apps Grammish works in" className={`${wrap} pt-32 text-center md:pt-[120px]`}>
      <p className="text-sm text-muted">Works where you already write</p>
      <p className="mx-auto mt-5 max-w-[900px] text-[19px] leading-loose text-ink-soft">{APPS.join(" · ")}</p>
    </section>
  );
}
