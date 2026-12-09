import { Suspense, use, useState } from "react";
import { useT } from "../i18n";
import { IconTranslate, IconX } from "../components/icons";
import type { Result } from "../lib/commands";
import { closeSelection, expandSelection, replaceSelection, resultKey, showCard, useSelection } from "../lib/overlay";
import { useSettings } from "../lib/settings";
import type { RewriteResult } from "../lib/types";

/** By selected text: "Review" and "Translate" buttons, then a card with the result. */
export function SelectionCard() {
  const t = useT();
  const { view, kind, to, results, error, replacing } = useSelection();
  if (!view) return null;

  if (view.mode === "chip") {
    return (
      <div className="sel-chip-wrap">
        <div className="sel-chips">
          <button className="sel-chip" onClick={() => expandSelection("review")}>
            <span aria-hidden="true">✦</span> {t.review}
          </button>
          <button className="sel-chip" onClick={() => expandSelection("translate")}>
            <IconTranslate /> {t.translate}
          </button>
        </div>
      </div>
    );
  }
  const result = results[resultKey(kind, to)];
  return (
    <div className="popover sel-card" role="dialog" aria-label={kind === "review" ? t.review : t.translate}>
      <div className="pop-head">
        <div className="segmented mini" role="tablist">
          <button role="tab" aria-selected={kind === "review"} className={kind === "review" ? "on" : ""} onClick={() => showCard("review")}>{t.review}</button>
          <button role="tab" aria-selected={kind === "translate"} className={kind === "translate" ? "on" : ""} onClick={() => showCard("translate", to)}>{t.translate}</button>
        </div>
        <span className="sel-what"><ToneLabel /></span>
        <button className="pop-close" onClick={closeSelection} title={t.close} aria-label={t.close}><IconX /></button>
      </div>
      {result && (
        <Suspense key={resultKey(kind, to)} fallback={<p className="sel-text muted">{kind === "review" ? t.rewriting : t.translating}</p>}>
          <Rewritten result={result} original={view.text} replacing={replacing} translating={kind === "translate"} />
        </Suspense>
      )}
      {error && <p className="error-text">{error}</p>}
    </div>
  );
}

function ToneLabel() {
  const t = useT();
  const { settings } = useSettings();
  return <>{t.tones[settings.tone]}</>;
}

function Rewritten({ result, original, replacing, translating }: { result: Promise<Result<RewriteResult>>; original: string; replacing: boolean; translating: boolean }) {
  const t = useT();
  const r = use(result);
  const [copied, setCopied] = useState(false);
  if (!r.ok) return <p className="error-text">{r.error}</p>;
  const { rewrite, summary, from, to } = r.value;
  const same = rewrite.trim() === original.trim();

  async function copy(text: string) {
    await navigator.clipboard.writeText(text);
    setCopied(true);
  }

  return (
    <>
      {translating && to && <p className="sel-dir">{t.langName[from === "auto" ? (to === "en" ? "pt-BR" : "en") : from]} → {t.langName[to]}</p>}
      <p className="sel-text">{rewrite}</p>
      {same ? <p className="why">{t.reviewNothing}</p> : summary && <p className="why sel-summary">{summary}</p>}
      <div className="sel-actions">
        {!same && (
          <button className="btn small" onClick={() => replaceSelection(rewrite)} disabled={replacing}>
            {replacing ? t.applying : t.replace}
          </button>
        )}
        <button className="link-btn" onClick={() => void copy(rewrite)}>{copied ? t.copied : t.copy}</button>
        {translating && to && (
          <>
            <span className="spacer" />
            <button className="link-btn soft" onClick={() => showCard("translate", to === "en" ? "pt-BR" : "en")}>
              {t.translateTo(t.langName[to === "en" ? "pt-BR" : "en"])}
            </button>
          </>
        )}
      </div>
    </>
  );
}
