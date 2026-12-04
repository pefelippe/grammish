import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";

type Kind = "spelling" | "grammar" | "clarity" | "tone";

interface Suggestion {
  id: number;
  start: number;
  end: number;
  original: string;
  replacement: string;
  type: Kind;
  explanation: string;
}

interface SuggestionsEvent {
  app: string;
  text: string;
  suggestions: Suggestion[];
  elapsed_ms: number;
}

interface StatusEvent {
  state: "watching" | "checking" | "error" | "unsupported";
  message: string;
}

const KIND_LABEL: Record<Kind, string> = {
  spelling: "Spelling",
  grammar: "Grammar",
  clarity: "Clarity",
  tone: "Tone",
};

export function App() {
  const [status, setStatus] = useState<StatusEvent>({ state: "watching", message: "" });
  const [result, setResult] = useState<SuggestionsEvent | null>(null);
  const [paused, setPaused] = useState(false);
  const [copied, setCopied] = useState<number | null>(null);

  useEffect(() => {
    const unlisten = [
      listen<StatusEvent>("status", (e) => setStatus(e.payload)),
      listen<SuggestionsEvent>("suggestions", (e) => setResult(e.payload)),
    ];
    return () => unlisten.forEach((p) => p.then((off) => off()));
  }, []);

  async function togglePause() {
    const next = !paused;
    await invoke("set_paused", { value: next });
    setPaused(next);
  }

  async function copy(s: Suggestion) {
    await navigator.clipboard.writeText(s.replacement);
    setCopied(s.id);
    setTimeout(() => setCopied(null), 1200);
  }

  const suggestions = result?.suggestions ?? [];

  return (
    <main>
      <header>
        <h1>Grammish</h1>
        <button className="ghost" onClick={togglePause}>
          {paused ? "Resume" : "Pause"}
        </button>
      </header>

      <p className={`status ${status.state}`}>{statusText(status, paused)}</p>

      {result && (
        <p className="meta">
          {result.app || "unknown app"} · {suggestions.length} suggestion
          {suggestions.length === 1 ? "" : "s"} · {result.elapsed_ms} ms
        </p>
      )}

      {result && suggestions.length === 0 && <p className="empty">Looks good.</p>}

      <ul>
        {suggestions.map((s) => (
          <li key={s.id} className={`card ${s.type}`}>
            <span className="kind">{KIND_LABEL[s.type]}</span>
            <p className="diff">
              <del>{s.original}</del> → <ins>{s.replacement}</ins>
            </p>
            <p className="why">{s.explanation}</p>
            <button onClick={() => copy(s)}>{copied === s.id ? "Copied" : "Copy fix"}</button>
          </li>
        ))}
      </ul>
    </main>
  );
}

function statusText(s: StatusEvent, paused: boolean): string {
  if (paused) return "Paused";
  switch (s.state) {
    case "watching":
      return "Watching what you type";
    case "checking":
      return `Checking${s.message ? ` (${s.message})` : ""}…`;
    case "error":
      return `Error: ${s.message}`;
    case "unsupported":
      return s.message;
  }
}
