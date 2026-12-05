import { Suspense, use, useState } from "react";
import { useT } from "../i18n";
import { commands, settle, type Result } from "../lib/commands";
import type { DebugInfo } from "../lib/types";

/** What the AI did lately, without any text: for when something seems off. */
export function DebugPanel() {
  const t = useT();
  const [info, setInfo] = useState<Promise<Result<DebugInfo>> | null>(null);
  return (
    <details className="debug" onToggle={(e) => (e.currentTarget.open ? setInfo(settle(commands.debugInfo())) : setInfo(null))}>
      <summary className="eyebrow">{t.diagnostics}</summary>
      {info && (
        <Suspense fallback={<p className="hint">{t.loading}</p>}>
          <Info info={info} />
        </Suspense>
      )}
    </details>
  );
}

function Info({ info }: { info: Promise<Result<DebugInfo>> }) {
  const t = useT();
  const r = use(info);
  if (!r.ok) return <p className="error-text">{r.error}</p>;
  const d = r.value;
  return (
    <div className="debug-body">
      <p className="hint mono">
        {d.engine ? `${d.engine.engine} · ${d.engine.model} · ${d.engine.health}${d.engine.remote ? " · cloud" : ""}` : t.noEngine}
      </p>
      <table className="debug-table">
        <thead><tr><th>{t.task}</th><th>{t.outcome}</th><th>n</th><th>avg ms</th><th>max ms</th></tr></thead>
        <tbody>
          {d.summary.map(([task, outcome, n, avg, max]) => (
            <tr key={task + outcome}><td>{task}</td><td>{outcome}</td><td>{n}</td><td>{avg}</td><td>{max}</td></tr>
          ))}
        </tbody>
      </table>
      <p className="hint">{t.lastCalls}</p>
      <ul className="debug-list mono">
        {d.recent.slice(0, 10).map((c) => (
          <li key={c.at_ms + c.task + c.ms}>{new Date(c.at_ms).toLocaleTimeString()} {c.task} {c.ms}ms {c.prompt_tokens}+{c.completion_tokens} tok {c.outcome}</li>
        ))}
      </ul>
      <p className="hint">{t.logsAt} <span className="mono">{d.log_dir}</span></p>
    </div>
  );
}
