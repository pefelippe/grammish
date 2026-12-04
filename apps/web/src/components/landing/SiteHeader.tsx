"use client";

import { useEffect, useState } from "react";
import { Logo } from "@/components/ui";
import { REPO_URL } from "@/lib/site";

const LINKS = [
  { id: "how", label: "How it works" },
  { id: "tones", label: "Tones" },
  { id: "ai", label: "Choose your AI" },
  { id: "privacy", label: "Privacy" },
  { id: "open-source", label: "Open source" },
  { id: "faq", label: "FAQ" },
];

/** Sticky header: gains a blurred background once the page scrolls, and marks the section in view. */
export function SiteHeader() {
  const [scrolled, setScrolled] = useState(false);
  const [active, setActive] = useState("");

  useEffect(() => {
    const onScroll = () => setScrolled(window.scrollY > 8);
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });

    // A section counts as "in view" when it crosses the upper third of the screen.
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) setActive(e.target.id);
      },
      { rootMargin: "-30% 0px -60% 0px" },
    );
    const sections = LINKS.map((l) => document.getElementById(l.id)).filter(Boolean) as HTMLElement[];
    sections.forEach((s) => io.observe(s));
    // Above the first section nothing is active.
    const top = new IntersectionObserver(([e]) => e.isIntersecting && setActive(""), { rootMargin: "0px 0px -70% 0px" });
    const hero = document.getElementById("top");
    if (hero) top.observe(hero);

    return () => {
      window.removeEventListener("scroll", onScroll);
      io.disconnect();
      top.disconnect();
    };
  }, []);

  return (
    <header
      className={`sticky top-0 z-40 transition-[background-color,border-color,backdrop-filter] duration-300 ${
        scrolled ? "border-b border-line bg-canvas/80 backdrop-blur-md" : "border-b border-transparent"
      }`}
    >
      <div className="mx-auto flex max-w-[1120px] flex-wrap items-center justify-between gap-4 px-6 py-4">
        <Logo className="text-[17px]" />
        <nav className="flex flex-wrap items-center gap-x-6 gap-y-2 text-[15px] text-ink-soft">
          {LINKS.map((l) => (
            <a
              key={l.id} href={`#${l.id}`} aria-current={active === l.id ? "true" : undefined}
              className={`nav-link hidden md:inline ${active === l.id ? "text-ink" : "hover:text-ink"}`}
            >
              {l.label}
            </a>
          ))}
          <a href={REPO_URL} className="inline-flex items-center gap-1.5 hover:text-ink" target="_blank" rel="noreferrer">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="m8 7-5 5 5 5M16 7l5 5-5 5" /></svg>
            Code
          </a>
          <a href="#download" className="btn min-h-11 px-[18px]">Get Grammish</a>
        </nav>
      </div>
    </header>
  );
}
