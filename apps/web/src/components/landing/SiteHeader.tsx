"use client";

import { Logo } from "@/components/ui";
import { NAV_IDS, NAV_LINKS } from "@/content/landing";
import { useActiveSection, useScrolledPast } from "@/lib/browser";
import { wrap } from "./Section";

/** Sticky header: a hairline and a blurred background once the page scrolls, and a mark on the section in view. */
export function SiteHeader() {
  const scrolled = useScrolledPast(8);
  const active = useActiveSection(NAV_IDS, "top");

  return (
    <header
      className={`sticky top-0 z-40 border-b transition-[background-color,border-color] duration-300 ${
        scrolled ? "border-line bg-canvas/85 backdrop-blur-md" : "border-transparent"
      }`}
    >
      <div className={`${wrap} flex flex-wrap items-center justify-between gap-6 py-5`}>
        <Logo className="text-[17px]" />
        <nav className="flex flex-wrap items-center gap-x-9 gap-y-2 text-[15px] text-ink-soft">
          {NAV_LINKS.map((l) => (
            <a
              key={l.id} href={`#${l.id}`} aria-current={active === l.id ? "true" : undefined}
              className={`nav-link hidden md:inline ${active === l.id ? "text-ink" : "hover:text-ink"}`}
            >
              {l.label}
            </a>
          ))}
          <a href="#download" className="inline-flex min-h-11 items-center rounded-full bg-ink px-[22px] font-medium text-white transition-colors hover:bg-black">
            Download
          </a>
        </nav>
      </div>
    </header>
  );
}
