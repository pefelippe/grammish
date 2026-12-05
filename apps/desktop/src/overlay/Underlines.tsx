import { useMarks } from "../lib/overlay";

/**
 * The click-through window over the field: a wavy line under each
 * suggestion's words. Positions come in physical pixels; CSS pixels divide
 * by the screen's scale, so it stays right on any monitor.
 */
export function Underlines() {
  const marks = useMarks();
  const dpr = window.devicePixelRatio || 1;
  return (
    <div className="underlines" aria-hidden="true">
      {marks.flatMap((m) =>
        m.rects.map((r, i) => (
          <span
            key={`${m.id}-${i}`}
            className={`squiggle ${m.kind}`}
            style={{ left: r.x / dpr, top: (r.y + r.h) / dpr - 3, width: r.w / dpr }}
          />
        )),
      )}
    </div>
  );
}
