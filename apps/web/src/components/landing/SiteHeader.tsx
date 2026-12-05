"use client";

import { Logo } from "@/components/ui";
import { NAV_IDS, NAV_LINKS } from "@/content/landing";
import { useActiveSection, useScrolledPast } from "@/lib/browser";
import { REPO_URL } from "@/lib/site";
import { CodeIcon } from "./icons";

/** Sticky header: gains a blurred background once the page scrolls, and marks the section in view. */
export function SiteHeader() {
  const scrolled = useScrolledPast(8);
  const active = useActiveSection(NAV_IDS, "top");

  return (
    <header
      className={`sticky top-0 z-40 transition-[background-color,border-color,backdrop-filter] duration-300 ${
        scrolled ? "border-b border-line bg-canvas/80 backdrop-blur-md" : "border-b border-transparent"
      }`}
    >
      <div className="mx-auto flex max-w-[1120px] flex-wrap items-center justify-between gap-4 px-6 py-4">
        <Logo className="text-[17px]" />
        <nav className="flex flex-wrap items-center gap-x-6 gap-y-2 text-[15px] text-ink-soft">
          {NAV_LINKS.map((l) => (
            <a
              key={l.id} href={`#${l.id}`} aria-current={active === l.id ? "true" : undefined}
              className={`nav-link hidden md:inline ${active === l.id ? "text-ink" : "hover:text-ink"}`}
            >
              {l.label}
            </a>
          ))}
          <a href={REPO_URL} className="inline-flex items-center gap-1.5 hover:text-ink" target="_blank" rel="noreferrer">
            <CodeIcon size={16} />
            Code
          </a>
          <a href="#download" className="btn min-h-11 px-[18px]">Get Grammish</a>
        </nav>
      </div>
    </header>
  );
}
