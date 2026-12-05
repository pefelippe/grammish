import type { ReactNode } from "react";

// Layout pieces shared by the landing sections.

export const wrap = "mx-auto max-w-[1120px] px-6";
export const card = "lift rounded-[20px] border border-line bg-white";
const eyebrowClass = "text-[13px] font-semibold uppercase tracking-[0.08em] text-brand";
const h2Class = "mt-3 font-display text-[44px] font-semibold leading-[1.1] tracking-[-0.015em]";
const leadClass = "mt-4 text-lg leading-relaxed text-ink-soft";

/** A landing section: centered column, revealed on scroll, offset for the sticky header when linked by id. */
export function Section({ id, className = "", label, children }: { id?: string; className?: string; label?: string; children: ReactNode }) {
  return (
    <section id={id} aria-label={label} className={`${wrap} reveal ${id ? "scroll-mt-20" : ""} ${className}`}>
      {children}
    </section>
  );
}

export function Eyebrow({ className = "", children }: { className?: string; children: ReactNode }) {
  return <div className={`${eyebrowClass} ${className}`}>{children}</div>;
}

export function Heading({ className = "", children }: { className?: string; children: ReactNode }) {
  return <h2 className={`${h2Class} ${className}`}>{children}</h2>;
}

export function Lead({ className = "", children }: { className?: string; children: ReactNode }) {
  return <p className={`${leadClass} ${className}`}>{children}</p>;
}
