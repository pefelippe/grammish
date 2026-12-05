import type { ReactNode } from "react";

// Layout pieces shared by the landing sections.

export const wrap = "mx-auto max-w-[1200px] px-6 md:px-10";

/** A landing section: centered column with generous space above, revealed on scroll, offset for the sticky header. */
export function Section({ id, className = "", label, children }: { id?: string; className?: string; label?: string; children: ReactNode }) {
  return (
    <section id={id} aria-label={label} className={`${wrap} reveal scroll-mt-24 pt-28 md:pt-[180px] ${className}`}>
      {children}
    </section>
  );
}

export function Eyebrow({ className = "text-brand", children }: { className?: string; children: ReactNode }) {
  return <p className={`text-sm tracking-[0.04em] ${className}`}>{children}</p>;
}

export function Heading({ className = "", children }: { className?: string; children: ReactNode }) {
  return (
    <h2 className={`mt-[18px] font-display text-[40px] font-normal leading-[1.1] tracking-[-0.015em] md:text-[48px] ${className}`}>
      {children}
    </h2>
  );
}

export function Lead({ className = "", children }: { className?: string; children: ReactNode }) {
  return <p className={`mt-[22px] leading-relaxed text-ink-soft ${className}`}>{children}</p>;
}

/** Pill link, filled (primary) or outlined. */
export function PillLink({ href, primary = false, className = "", children, ...rest }: {
  href: string;
  primary?: boolean;
  className?: string;
  children: ReactNode;
  target?: string;
  rel?: string;
}) {
  const look = primary
    ? "bg-brand text-white hover:bg-brand-hover"
    : "border border-[#DCD8CF] text-ink hover:border-ink";
  return (
    <a href={href} className={`inline-flex min-h-[54px] items-center gap-2.5 rounded-full px-7 text-base font-medium transition-colors ${look} ${className}`} {...rest}>
      {children}
    </a>
  );
}
