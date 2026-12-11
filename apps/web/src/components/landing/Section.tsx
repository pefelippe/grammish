import type { ReactNode } from "react";

// Layout pieces shared by the landing sections.

export const wrap = "mx-auto max-w-[1200px] px-6 md:px-10";

/** A landing section: centered column, revealed on scroll, offset for the sticky header. */
export function Section({ id, className = "", label, children }: { id?: string; className?: string; label?: string; children: ReactNode }) {
  return (
    <section id={id} aria-label={label} className={`${wrap} reveal scroll-mt-24 py-20 md:py-28 ${className}`}>
      {children}
    </section>
  );
}

export function Eyebrow({ className = "text-brand", children }: { className?: string; children: ReactNode }) {
  return <p className={`text-xs font-semibold ${className}`}>{children}</p>;
}

export function Heading({ className = "", children }: { className?: string; children: ReactNode }) {
  return (
    <h2 className={`font-display text-[32px] font-bold leading-[1.1] tracking-[-0.01em] text-headline md:text-[36px] ${className}`}>
      {children}
    </h2>
  );
}

export function Lead({ className = "", children }: { className?: string; children: ReactNode }) {
  return <p className={`mt-3.5 text-base leading-relaxed text-ink-soft ${className}`}>{children}</p>;
}

/** Button-shaped link, filled teal (primary) or outlined, with 6 px corners. */
export function ButtonLink({ href, primary = false, className = "", children, ...rest }: {
  href: string;
  primary?: boolean;
  className?: string;
  children: ReactNode;
  target?: string;
  rel?: string;
}) {
  const look = primary ? "bg-brand text-white hover:bg-brand-hover" : "border border-line bg-white text-ink hover:bg-ground";
  return (
    <a href={href} className={`inline-flex min-h-12 items-center justify-center gap-2 rounded-md px-6 text-[15px] font-semibold transition-colors ${look} ${className}`} {...rest}>
      {children}
    </a>
  );
}

/** "it's free", set lighter beside a download label. */
export function Free() {
  return <span className="font-normal italic opacity-85">it&rsquo;s free</span>;
}

export function Check() {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className="mt-0.5 shrink-0 text-brand">
      <circle cx="12" cy="12" r="9" /><path d="M8 12.5l2.5 2.5L16 9.5" />
    </svg>
  );
}
