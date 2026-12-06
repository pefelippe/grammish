import { useState } from "react";
import { useT } from "../i18n";
import { Why } from "../components/Why";
import { IconX } from "../components/icons";
import { commands } from "../lib/commands";
import { acceptSuggestion, dismissSuggestion, usePopover } from "../lib/overlay";

/**
 * The card over the words. The suggested words are the Accept button; the
 * original sits struck through beside them. Copy and Add to dictionary are
 * quiet links below, and the × dismisses.
 */
export function Popover() {
  const t = useT();
  const { view, seq, error, applying } = usePopover();
  const [copied, setCopied] = useState(0);
  if (!view) return null;

  async function copy() {
    await navigator.clipboard.writeText(view!.replacement);
    setCopied(seq);
  }
  const dismiss = () => { void commands.recordDismiss(view.original, view.replacement); dismissSuggestion(view.id); };

  return (
    <div className="popover" role="dialog" aria-label={t.kinds[view.kind]}>
      <div className="pop-head">
        <span className={`kind ${view.kind}`}>{t.kinds[view.kind]}</span>
        <button className="pop-close" onClick={dismiss} title={t.dismiss} aria-label={t.dismiss}><IconX /></button>
      </div>
      <div className="pop-fix">
        <button className="pop-accept" onClick={() => acceptSuggestion(view.id)} disabled={applying} title={t.accept}>
          {applying ? t.applying : view.replacement || t.removeIt}
        </button>
        <del className="pop-original">{view.original}</del>
      </div>
      {error && <p className="error-text">{error}</p>}
      <div className="pop-foot">
        <Why key={seq} explanation={view.explanation} original={view.original} replacement={view.replacement} sentence={view.sentence} />
        <span className="pop-links">
          <button className="link-btn" onClick={() => void copy()}>{copied === seq ? t.copied : t.copy}</button>
          {view.kind === "spelling" && (
            <button className="link-btn" onClick={() => { void commands.addWord(view.original); dismissSuggestion(view.id); }}>{t.addToDictionaryShort}</button>
          )}
        </span>
      </div>
    </div>
  );
}
