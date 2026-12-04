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
  state: "watching" | "checking" | "error" | "unsupported" | "signed_out";
  message: string;
}

interface Account {
  signed_in: boolean;
  email: string | null;
}

const KIND_LABEL: Record<Kind, string> = {
  spelling: "Spelling",
  grammar: "Grammar",
  clarity: "Clarity",
  tone: "Tone",
};

export function App() {
  const [account, setAccount] = useState<Account | null>(null);
  const [accountError, setAccountError] = useState("");

  const loadAccount = () =>
    invoke<Account>("get_account")
      .then((a) => { setAccount(a); setAccountError(""); })
      .catch((e) => setAccountError(String(e)));

  useEffect(() => {
    loadAccount();
    const off = listen("auth", () => loadAccount());
    return () => { off.then((f) => f()); };
  }, []);

  if (accountError && !account) {
    return (
      <main>
        <h1>Grammish</h1>
        <p className="status error">{accountError}</p>
        <button onClick={loadAccount}>Retry</button>
      </main>
    );
  }
  if (!account) return <main><p className="status">Loading…</p></main>;
  if (!account.signed_in) return <SignIn />;
  return <Checker email={account.email ?? ""} />;
}

function SignIn() {
  const [code, setCode] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    const off = listen<string>("auth_error", (e) => { setCode(""); setError(e.payload); });
    return () => { off.then((f) => f()); };
  }, []);

  async function start() {
    setError("");
    try {
      setCode(await invoke<string>("sign_in"));
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <main className="signin">
      <h1>Grammish</h1>
      <p>Sign in to start checking your English in any app.</p>
      {code ? (
        <>
          <p>Your browser opened. Confirm this code there:</p>
          <p className="code">{code}</p>
          <p className="status">Waiting for confirmation…</p>
          <button className="ghost" onClick={start}>Open the browser again</button>
        </>
      ) : (
        <button onClick={start}>Sign in with the browser</button>
      )}
      {error && <p className="status error">{error}</p>}
    </main>
  );
}

function Checker({ email }: { email: string }) {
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
        <div>
          <button className="ghost" onClick={togglePause}>
            {paused ? "Resume" : "Pause"}
          </button>
          <button className="ghost" onClick={() => invoke("sign_out")} title={email}>
            Sign out
          </button>
        </div>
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
    case "signed_out":
      return "Signed out";
  }
}
