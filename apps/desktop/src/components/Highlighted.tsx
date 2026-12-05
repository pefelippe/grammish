import type { ReactNode } from "react";
import type { Suggestion } from "../lib/types";

const WINDOW = 360; // characters shown around the suggestions in long texts
const MARGIN = 80;

/** The checked text with wavy underlines; long texts are cut around the suggestions. */
export function Highlighted({ text, suggestions }: { text: string; suggestions: Suggestion[] }) {
  const sorted = [...suggestions].sort((a, b) => a.start - b.start);
  let from = 0;
  let to = text.length;
  if (text.length > WINDOW && sorted.length) {
    from = Math.max(0, sorted[0].start - MARGIN);
    to = Math.min(text.length, Math.max(sorted[sorted.length - 1].end + MARGIN, from + WINDOW));
  }
  const parts: ReactNode[] = [];
  let cursor = from;
  for (const s of sorted) {
    if (s.start < cursor || s.end > to) continue;
    parts.push(text.slice(cursor, s.start));
    parts.push(<span key={s.id} className={`wave ${s.type}`}>{text.slice(s.start, s.end)}</span>);
    cursor = s.end;
  }
  parts.push(text.slice(cursor, to));
  return <p className="snippet-text">{from > 0 && "… "}{parts}{to < text.length && " …"}</p>;
}
