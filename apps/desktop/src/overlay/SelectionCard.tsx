import { Suspense, use, useLayoutEffect, useRef, useState } from "react";
import { useT } from "../i18n";
import { IconTranslate, IconX } from "../components/icons";
import type { Result } from "../lib/commands";
import { closeSelection, expandSelection, fitSelection, replaceSelection, resultKey, setCardTone, showCard, useSelection } from "../lib/overlay";
import type { RewriteResult, Tone } from "../lib/types";

const TONES: Tone[] = ["neutral", "formal", "casual"];
const SHORT = { en: "EN", "pt-BR": "PT" } as const;

/**
 * By selected text: "Review" and "Translate" buttons, then a card that is
 * only as tall as its result. The head says what the card does (review, or
 * translate from → to, which swaps on click); the body is the result, with
 * the changed words marked; the foot acts on it, and holds the tone.
 */
export function SelectionCard() {
  const t = useT();
  const s = useSelection();
  const { view, kind, to, tone, results, error, replacing } = s;
  const card = useRef<HTMLDivElement>(null);
  const sent = useRef(0);

  // The window fits the card: its natural height, the result unscrolled.
  useLayoutEffect(() => {
    const el = card.current;
    if (!el) return;
    const measure = () => {
      const text = el.querySelector<HTMLElement>(".sel-text");
      const extra = text ? text.scrollHeight - text.clientHeight : 0;
      const height = Math.ceil(el.getBoundingClientRect().height + extra + 12);
      if (Math.abs(height - sent.current) > 1) {
        sent.current = height;
        fitSelection(height);
      }
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  });

  if (!view) return null;

  if (view.mode === "chip") {
    sent.current = 0;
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

  const key = resultKey(s);
  const result = results[key];
  const translating = kind === "translate";
  return (
    <div ref={card} className="popover sel-card" role="dialog" aria-label={translating ? t.translate : t.review}>
      <div className="pop-head">
        <div className="segmented mini" role="tablist">
          <button role="tab" aria-selected={!translating} className={translating ? "" : "on"} onClick={() => showCard("review")}>{t.review}</button>
          <button role="tab" aria-selected={translating} className={translating ? "on" : ""} onClick={() => showCard("translate", to)}>{t.translate}</button>
        </div>
        <span className="spacer" />
        {translating && result && (
          <Suspense fallback={null}>
            <Direction result={result} />
          </Suspense>
        )}
        <button className="pop-close" onClick={closeSelection} title={t.close} aria-label={t.close}><IconX /></button>
      </div>
      {result && (
        <Suspense key={key} fallback={<Loading label={translating ? t.translating : t.rewriting} />}>
          <Rewritten result={result} original={view.text} translating={translating} />
        </Suspense>
      )}
      {error && <p className="error-text">{error}</p>}
      <div className="sel-actions">
        <Suspense fallback={<span className="spacer" />}>{result && <Actions result={result} original={view.text} replacing={replacing} />}</Suspense>
        <select className="sel-tone" value={tone} onChange={(e) => setCardTone(e.target.value as Tone)} title={t.writingTone} aria-label={t.tone}>
          {TONES.map((x) => <option key={x} value={x}>{t.tones[x]}</option>)}
        </select>
      </div>
    </div>
  );
}

/** "PT → EN": the translation's direction; a click translates the other way. */
function Direction({ result }: { result: Promise<Result<RewriteResult>> }) {
  const t = useT();
  const r = use(result);
  if (!r.ok || !r.value.to) return null;
  const to = r.value.to;
  const back = to === "en" ? "pt-BR" : "en";
  return (
    <button className="sel-dir" onClick={() => showCard("translate", back)} title={t.translateTo(t.langName[back])}>
      {SHORT[back]} <span aria-hidden="true">→</span> {SHORT[to]} <span className="sel-swap" aria-hidden="true">⇄</span>
    </button>
  );
}

function Loading({ label }: { label: string }) {
  return (
    <div className="sel-loading" aria-label={label}>
      <span /><span /><span className="short" />
    </div>
  );
}

function Rewritten({ result, original, translating }: { result: Promise<Result<RewriteResult>>; original: string; translating: boolean }) {
  const t = useT();
  const r = use(result);
  if (!r.ok) return <p className="error-text">{r.error}</p>;
  const { rewrite, summary } = r.value;
  if (rewrite.trim() === original.trim()) return <p className="sel-ok">{t.reviewNothing}</p>;
  return (
    <>
      <p className="sel-text">{translating ? rewrite : <Changes before={original} after={rewrite} />}</p>
      {summary && <p className="sel-summary">{summary}</p>}
    </>
  );
}

/** Replace and Copy, once there is something new to put in. */
function Actions({ result, original, replacing }: { result: Promise<Result<RewriteResult>>; original: string; replacing: boolean }) {
  const t = useT();
  const r = use(result);
  const [copied, setCopied] = useState(false);
  if (!r.ok || r.value.rewrite.trim() === original.trim()) return <span className="spacer" />;
  const { rewrite } = r.value;
  return (
    <>
      <button className="btn small" onClick={() => replaceSelection(rewrite)} disabled={replacing}>
        {replacing ? t.applying : t.replace}
      </button>
      <button className="link-btn" onClick={() => void navigator.clipboard.writeText(rewrite).then(() => setCopied(true))}>
        {copied ? t.copied : t.copy}
      </button>
      <span className="spacer" />
    </>
  );
}

/** The rewrite, with the words that are not in the original marked. */
function Changes({ before, after }: { before: string; after: string }) {
  const a = before.split(/(\s+)/);
  const b = after.split(/(\s+)/);
  const n = a.length, m = b.length;
  if (n * m > 250_000) return <>{after}</>;
  // Longest common subsequence of words and spaces; selections are short.
  const lcs = Array.from({ length: n + 1 }, () => new Array<number>(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i--)
    for (let j = m - 1; j >= 0; j--)
      lcs[i][j] = a[i] === b[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);
  const added = new Array<boolean>(m).fill(true);
  for (let i = 0, j = 0; i < n && j < m; ) {
    if (a[i] === b[j]) { added[j] = false; i++; j++; }
    else if (lcs[i + 1][j] >= lcs[i][j + 1]) i++;
    else j++;
  }
  // Spaces are never marked alone, only between two marked words.
  const mark = b.map((w, j) => (w.trim() ? added[j] : j > 0 && added[j - 1] && added[j + 1] === true));
  const parts: { text: string; mark: boolean }[] = [];
  b.forEach((w, j) => {
    const last = parts[parts.length - 1];
    if (last && last.mark === mark[j]) last.text += w;
    else parts.push({ text: w, mark: mark[j] });
  });
  return <>{parts.map((p, k) => (p.mark ? <mark key={k} className="sel-ins">{p.text}</mark> : p.text))}</>;
}
