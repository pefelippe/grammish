export const COLORS = {
  spelling: "var(--color-spelling)",
  grammar: "var(--color-grammar)",
  clarity: "var(--color-clarity)",
  tone: "var(--color-tone)",
} as const;

export type Kind = keyof typeof COLORS;

export function KindLabel({ kind }: { kind: Kind }) {
  return (
    <span className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.08em]" style={{ color: COLORS[kind] }}>
      <span className="size-[7px] rounded-full" style={{ background: COLORS[kind] }} />
      {kind}
    </span>
  );
}
