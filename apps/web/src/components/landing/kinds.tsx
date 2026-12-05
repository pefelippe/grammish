export const COLORS = {
  spelling: "var(--color-spelling)",
  grammar: "var(--color-grammar)",
  clarity: "var(--color-clarity)",
  tone: "var(--color-tone)",
} as const;

export type Kind = keyof typeof COLORS;

/** Small uppercase label in the kind's color. */
export function KindLabel({ kind, className = "text-[13px]" }: { kind: Kind; className?: string }) {
  return (
    <span className={`font-semibold uppercase tracking-[0.08em] ${className}`} style={{ color: COLORS[kind] }}>
      {kind}
    </span>
  );
}
