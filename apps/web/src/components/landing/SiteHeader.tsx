"use client";

import { Logo } from "@/components/ui";
import { NAV_IDS, NAV_LINKS } from "@/content/landing";
import { useActiveSection } from "@/lib/browser";
import { REPO_URL, WINDOWS_URL } from "@/lib/site";
import { Free, wrap } from "./Section";

/** Sticky white header with a hairline rule, the section in view marked. */
export function SiteHeader() {
  const active = useActiveSection(NAV_IDS, "top");
  return (
    <header className="sticky top-0 z-40 border-b border-rule bg-white/95 backdrop-blur-md">
      <div className={`${wrap} flex min-h-[65px] flex-wrap items-center gap-x-8 gap-y-2`}>
        <Logo className="text-[21px]" />
        <nav className="hidden flex-wrap items-center gap-6 text-sm text-ink md:flex" aria-label="Sections">
          {NAV_LINKS.map((l) => (
            <a key={l.id} href={`#${l.id}`} aria-current={active === l.id ? "true" : undefined} className="nav-link hover:text-brand">
              {l.label}
            </a>
          ))}
        </nav>
        <span className="flex-1" />
        <a href={REPO_URL} target="_blank" rel="noreferrer" className="text-sm font-semibold text-ink hover:text-brand">GitHub</a>
        <a href={WINDOWS_URL} className="inline-flex min-h-9 items-center gap-1.5 rounded-md bg-brand px-3.5 text-sm font-semibold text-white transition-colors hover:bg-brand-hover">
          Download <Free />
        </a>
      </div>
    </header>
  );
}
