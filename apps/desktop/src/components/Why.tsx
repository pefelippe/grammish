import { Suspense, use, useState } from "react";
import { useT } from "../i18n";
import { explanationFor, type Result } from "../lib/commands";

/** The explanation when the check brought one; else a button that asks for it. */
export function Why({ explanation, original, replacement, sentence }: { explanation: string; original: string; replacement: string; sentence: string }) {
  const t = useT();
  const [asked, setAsked] = useState<Promise<Result<string>> | null>(null);
  if (explanation) return <p className="why">{explanation}</p>;
  if (!asked) {
    return (
      <button className="link-btn why-btn" onClick={() => setAsked(explanationFor(original, replacement, sentence))}>
        {t.whyAsk}
      </button>
    );
  }
  return (
    <Suspense fallback={<p className="why muted">{t.whyLoading}</p>}>
      <Answer result={asked} />
    </Suspense>
  );
}

function Answer({ result }: { result: Promise<Result<string>> }) {
  const r = use(result);
  return r.ok ? <p className="why">{r.value}</p> : <p className="error-text">{r.error}</p>;
}
