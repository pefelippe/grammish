import { useT } from "../i18n";
import { TONES, type Tone } from "../lib/types";

/** Segmented control for the writing tone. */
export function ToneSwitch({ value, onChange }: { value: Tone; onChange: (tone: Tone) => void }) {
  const t = useT();
  return (
    <div className="segmented" role="radiogroup" aria-label={t.writingTone}>
      {TONES.map((id) => (
        <button key={id} role="radio" aria-checked={value === id} className={value === id ? "on" : ""} onClick={() => onChange(id)}>
          {t.tones[id]}
        </button>
      ))}
    </div>
  );
}
