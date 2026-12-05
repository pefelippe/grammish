import { useState } from "react";
import { useT } from "../i18n";
import { commands } from "../lib/commands";
import type { RewriteResult, Tone } from "../lib/types";

/**
 * Rewrites the whole last text in the chosen tone, on demand. Mount it with
 * `key={text}` so a new text starts clean.
 */
export function RewriteBox({ text, app, tone }: { text: string; app: string; tone: Tone }) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const [out, setOut] = useState<(RewriteResult & { tone: Tone }) | null>(null);
  const [error, setError] = useState("");
  const [copied, setCopied] = useState(false);
  const label = t.tones[tone];

  async function run() {
    setBusy(true);
    setError("");
    setCopied(false);
    try {
      setOut({ ...(await commands.rewrite(text, app, tone)), tone });
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function copy(rewrite: string) {
    await navigator.clipboard.writeText(rewrite);
    setCopied(true);
  }

  // A rewrite in another tone is stale: offer a new one instead.
  if (out && out.tone === tone) {
    return (
      <div className="card rewrite">
        <span className="kind tone"><span className="dot" />{t.rewrite} · {label}</span>
        <p className="rewrite-text">{out.rewrite}</p>
        {out.summary && <p className="why">{out.summary}</p>}
        <div className="row">
          <button className="btn small" onClick={() => copy(out.rewrite)}>{copied ? t.copied : t.copyRewrite}</button>
          <button className="btn-ghost small push" onClick={() => setOut(null)}>{t.close}</button>
        </div>
      </div>
    );
  }
  return (
    <div className="rewrite-cta">
      <button className="btn-secondary wide" onClick={run} disabled={busy}>
        {busy ? t.rewriting : t.rewriteAs(label)}
      </button>
      {error && <p className="error-text">{error}</p>}
    </div>
  );
}
