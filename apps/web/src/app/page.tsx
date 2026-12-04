import Link from "next/link";
import { Logo } from "@/components/ui";

const WINDOWS_URL = process.env.NEXT_PUBLIC_DOWNLOAD_WINDOWS_URL ?? "https://github.com/pefelippe/grammish/releases/latest";
const MAC_URL = process.env.NEXT_PUBLIC_DOWNLOAD_MAC_URL ?? "";

const FEATURES = [
  {
    title: "Works in every app",
    body: "Slack, Teams, Outlook, Word, Notepad, your browser. Grammish reads the field you are typing in, so there is nothing to paste and no plugin per app.",
  },
  {
    title: "Pick your AI",
    body: "Run checks on Claude, OpenAI or Gemini, and choose the model. Switch any time from your dashboard.",
  },
  {
    title: "Bring your own key",
    body: "Use the included service, or plug in your own provider API key and pay the provider directly.",
  },
  {
    title: "Private by design",
    body: "Password fields are never read, checks only run on English text, and one click pauses everything.",
  },
];

const STEPS = [
  { n: "1", title: "Install", body: "Download the app for your computer and open it." },
  { n: "2", title: "Sign in", body: "The app opens your browser once to connect your account." },
  { n: "3", title: "Just type", body: "Stop typing for a second and suggestions show up in the Grammish panel." },
];

export default function Landing() {
  return (
    <div className="bg-white">
      <header className="mx-auto flex h-16 max-w-6xl items-center justify-between px-6">
        <Logo />
        <nav className="flex items-center gap-2 text-sm">
          <Link href="/login" className="btn-ghost">Sign in</Link>
          <Link href="/signup" className="btn">Get started</Link>
        </nav>
      </header>

      <section className="mx-auto grid max-w-6xl items-center gap-12 px-6 pb-20 pt-12 md:grid-cols-2">
        <div>
          <p className="mb-4 inline-block rounded-full bg-brand/10 px-3 py-1 text-xs font-medium text-brand">
            AI writing assistant for Windows · macOS soon
          </p>
          <h1 className="text-4xl font-bold leading-tight tracking-tight md:text-5xl">
            Write better English in every app you use.
          </h1>
          <p className="mt-5 text-lg text-muted">
            Grammish watches what you type, then suggests fixes for spelling, grammar, clarity and tone, powered by
            the AI model you choose.
          </p>
          <div className="mt-8 flex flex-wrap gap-3" id="download">
            <a href={WINDOWS_URL} className="btn px-5 py-3 text-base">Download for Windows</a>
            {MAC_URL ? (
              <a href={MAC_URL} className="btn-secondary px-5 py-3 text-base">Download for macOS</a>
            ) : (
              <span className="btn-secondary cursor-default px-5 py-3 text-base opacity-60">macOS coming soon</span>
            )}
          </div>
          <p className="mt-3 text-sm text-muted">
            Free account required. <Link href="/signup" className="text-brand hover:underline">Create one</Link>.
          </p>
        </div>

        <PanelMock />
      </section>

      <section className="border-t border-line bg-canvas">
        <div className="mx-auto grid max-w-6xl gap-6 px-6 py-20 sm:grid-cols-2 lg:grid-cols-4">
          {FEATURES.map((f) => (
            <div key={f.title}>
              <h3 className="font-semibold">{f.title}</h3>
              <p className="mt-2 text-sm leading-relaxed text-muted">{f.body}</p>
            </div>
          ))}
        </div>
      </section>

      <section className="mx-auto max-w-6xl px-6 py-20">
        <h2 className="text-2xl font-bold tracking-tight">How it works</h2>
        <div className="mt-8 grid gap-6 md:grid-cols-3">
          {STEPS.map((s) => (
            <div key={s.n} className="rounded-xl border border-line p-6">
              <span className="grid size-8 place-items-center rounded-full bg-brand text-sm font-semibold text-white">{s.n}</span>
              <h3 className="mt-4 font-semibold">{s.title}</h3>
              <p className="mt-1 text-sm text-muted">{s.body}</p>
            </div>
          ))}
        </div>
      </section>

      <footer className="border-t border-line">
        <div className="mx-auto flex max-w-6xl items-center justify-between px-6 py-8 text-sm text-muted">
          <span>© {new Date().getFullYear()} Grammish</span>
          <div className="flex gap-4">
            <Link href="/login" className="hover:text-ink">Sign in</Link>
            <a href="#download" className="hover:text-ink">Download</a>
          </div>
        </div>
      </footer>
    </div>
  );
}

/** Static picture of the desktop panel, to show what the product does. */
function PanelMock() {
  const items = [
    { kind: "Grammar", color: "#e8590c", from: "I has", to: "I have", why: "Use “have” with “I”." },
    { kind: "Spelling", color: "#d6336c", from: "recieve", to: "receive", why: "Common misspelling." },
    { kind: "Tone", color: "#7048e8", from: "Send it now.", to: "Could you send it today?", why: "Sounds friendlier to a client." },
  ];
  return (
    <div className="relative">
      <div className="rounded-2xl border border-line bg-canvas p-5 shadow-xl shadow-brand/5">
        <div className="mb-3 rounded-lg border border-line bg-white p-4 text-sm leading-relaxed">
          Hi Anna, <span className="underline decoration-[#e8590c] decoration-wavy">I has</span> checked the contract and
          will <span className="underline decoration-[#d6336c] decoration-wavy">recieve</span> the files tomorrow.{" "}
          <span className="underline decoration-[#7048e8] decoration-wavy">Send it now.</span>
        </div>
        <div className="space-y-2">
          {items.map((i) => (
            <div key={i.kind} className="rounded-lg border border-line bg-white p-3" style={{ borderLeft: `3px solid ${i.color}` }}>
              <div className="text-[11px] font-semibold uppercase" style={{ color: i.color }}>{i.kind}</div>
              <div className="text-sm">
                <span className="text-muted line-through">{i.from}</span> → <b>{i.to}</b>
              </div>
              <div className="text-xs text-muted">{i.why}</div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
