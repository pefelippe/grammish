import { Suspense, use, useState } from "react";
import { useT } from "../i18n";
import { IconX } from "../components/icons";
import type { Result } from "../lib/commands";
import { closeSelection, expandSelection, replaceSelection, useSelection } from "../lib/overlay";
import { useSettings } from "../lib/settings";
import type { RewriteResult } from "../lib/types";

/** By selected text: a "Review" button, then a card with the rewrite. */
export function SelectionCard() {
  const t = useT();
  const { view, rewrite, error, replacing } = useSelection();
  if (!view) return null;

  if (view.mode === "chip") {
    return (
      <div className="sel-chip-wrap">
        <button className="sel-chip" onClick={expandSelection}>
          <span aria-hidden="true">✦</span> {t.review}
        </button>
      </div>
    );
  }
  return (
    <div className="popover sel-card" role="dialog" aria-label={t.review}>
      <div className="pop-head">
        <span className="kind tone"><ToneLabel /></span>
        <button className="pop-close" onClick={closeSelection} title={t.close} aria-label={t.close}><IconX /></button>
      </div>
      {rewrite && (
        <Suspense fallback={<p className="sel-text muted">{t.rewriting}</p>}>
          <Rewritten result={rewrite} original={view.text} replacing={replacing} />
        </Suspense>
      )}
      {error && <p className="error-text">{error}</p>}
    </div>
  );
}

function ToneLabel() {
  const t = useT();
  const { settings } = useSettings();
  return <>{t.review} · {t.tones[settings.tone]}</>;
}

function Rewritten({ result, original, replacing }: { result: Promise<Result<RewriteResult>>; original: string; replacing: boolean }) {
  const t = useT();
  const r = use(result);
  const [copied, setCopied] = useState(false);
  if (!r.ok) return <p className="error-text">{r.error}</p>;
  const same = r.value.rewrite.trim() === original.trim();

  async function copy(text: string) {
    await navigator.clipboard.writeText(text);
    setCopied(true);
  }

  return (
    <>
      <p className="sel-text">{r.value.rewrite}</p>
      {same ? <p className="why">{t.reviewNothing}</p> : r.value.summary && <p className="why sel-summary">{r.value.summary}</p>}
      <div className="sel-actions">
        {!same && (
          <button className="btn small" onClick={() => replaceSelection(r.value.rewrite)} disabled={replacing}>
            {replacing ? t.applying : t.replace}
          </button>
        )}
        <button className="link-btn" onClick={() => void copy(r.value.rewrite)}>{copied ? t.copied : t.copy}</button>
      </div>
    </>
  );
}
