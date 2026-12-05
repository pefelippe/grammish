import { useState } from "react";
import { useT } from "../i18n";
import { Why } from "../components/Why";
import { commands } from "../lib/commands";
import { acceptSuggestion, dismissSuggestion, usePopover } from "../lib/overlay";

/** The card over the words: the fix, why, and Accept / Copy / Dismiss. */
export function Popover() {
  const t = useT();
  const { view, seq, error, applying } = usePopover();
  const [copied, setCopied] = useState(0);
  if (!view) return null;

  async function copy() {
    await navigator.clipboard.writeText(view!.replacement);
    setCopied(seq);
  }

  return (
    <div className="popover" role="dialog" aria-label={t.kinds[view.kind]}>
      <span className={`kind ${view.kind}`}>{t.kinds[view.kind]}</span>
      <div className="diff">
        <del>{view.original}</del> → <ins>{view.replacement || t.removeIt}</ins>
      </div>
      <Why key={seq} explanation={view.explanation} original={view.original} replacement={view.replacement} sentence={view.sentence} />
      {error && <p className="error-text">{error}</p>}
      <div className="row">
        <button className="btn small" onClick={() => acceptSuggestion(view.id)} disabled={applying}>
          {applying ? t.applying : t.accept}
        </button>
        <button className="btn-ghost small" onClick={() => void copy()}>{copied === seq ? t.copied : t.copy}</button>
        {view.kind === "spelling" && (
          <button className="btn-ghost small" onClick={() => { void commands.addWord(view.original); dismissSuggestion(view.id); }}>{t.addToDictionary}</button>
        )}
        <button className="btn-ghost small push" onClick={() => { void commands.recordDismiss(view.original, view.replacement); dismissSuggestion(view.id); }}>{t.dismiss}</button>
      </div>
    </div>
  );
}
