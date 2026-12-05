import { Suspense, use, useState } from "react";
import { useT } from "../i18n";
import { commands, settle, type Result } from "../lib/commands";
import type { Personal } from "../lib/types";

/** The dictionary, the apps Grammish is off in, and muted suggestions. */
export function PersonalSection() {
  const [data, setData] = useState(() => settle(commands.personal()));
  const update = (p: Promise<Personal>) => setData(settle(p));
  return (
    <Suspense fallback={null}>
      <Loaded data={data} update={update} />
    </Suspense>
  );
}

function Loaded({ data, update }: { data: Promise<Result<Personal>>; update: (p: Promise<Personal>) => void }) {
  const t = useT();
  const r = use(data);
  const [word, setWord] = useState("");
  if (!r.ok) return <p className="error-text">{r.error}</p>;
  const p = r.value;
  function add() {
    if (!word.trim()) return;
    update(commands.addWord(word.trim()));
    setWord("");
  }
  return (
    <section className="section">
      <div>
        <h2 className="section-title">{t.yourWords}</h2>
        <p className="section-body">{t.yourWordsHint}</p>
      </div>
      <div className="row">
        <input className="input grow" value={word} placeholder={t.addWordPlaceholder} aria-label={t.addWordPlaceholder}
          onChange={(e) => setWord(e.target.value)} onKeyDown={(e) => e.key === "Enter" && add()} spellCheck={false} />
        <button className="btn-ghost" onClick={add}>+</button>
      </div>
      {p.words.length > 0 && (
        <ul className="chips">
          {p.words.map((w) => (
            <li key={w} className="chip">
              {w} <button className="chip-x" aria-label={`${t.remove} ${w}`} onClick={() => update(commands.removeWord(w))}>×</button>
            </li>
          ))}
        </ul>
      )}
      {p.apps_off.length > 0 && (
        <div>
          <span className="eyebrow">{t.appsOff}</span>
          <ul className="chips">
            {p.apps_off.map((a) => (
              <li key={a} className="chip">
                {a} <button className="link-btn small-text" onClick={() => update(commands.setAppOff(a, false))}>{t.turnOn}</button>
              </li>
            ))}
          </ul>
        </div>
      )}
      {p.muted.length > 0 && (
        <p className="hint">
          {t.mutedChanges(p.muted.length)} <button className="link-btn small-text" onClick={() => update(commands.forgetDismissed())}>{t.forgetMuted}</button>
        </p>
      )}
    </section>
  );
}
