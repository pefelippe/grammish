import type { CSSProperties, ReactNode } from "react";
import { Mark } from "@/components/ui";
import { ProviderPicker } from "@/components/ProviderPicker";
import { DownloadCta } from "@/components/landing/DownloadCta";
import { HeroDemo } from "@/components/landing/HeroDemo";
import { COLORS, Kind, KindLabel } from "@/components/landing/kinds";
import { SiteHeader } from "@/components/landing/SiteHeader";
import { ToneDemo } from "@/components/landing/ToneDemo";
import { REPO_URL } from "@/lib/site";

const KINDS: { kind: Kind; tint: string; from: string; to: string; why: string }[] = [
  { kind: "spelling", tint: "#FBEAF0", from: "definately", to: "definitely", why: "Typos and look-alike words like their, there and they’re." },
  { kind: "grammar", tint: "#FDF0E6", from: "She don’t agree", to: "She doesn’t agree", why: "Verb agreement, tenses, articles and prepositions." },
  { kind: "clarity", tint: "#E8F0FD", from: "due to the fact that", to: "because", why: "Shorter phrasing that keeps exactly what you meant." },
  { kind: "tone", tint: "#EFEAFD", from: "I need this ASAP.", to: "Could you send this by Friday?", why: "Friendlier or more formal, depending on who reads it." },
];

const APPS = ["Slack", "Microsoft Teams", "Outlook", "Word", "Chrome", "Edge", "Notion", "Notepad", "Gmail in the browser", "Jira"];

const icon = { width: 24, height: 24, viewBox: "0 0 24 24", fill: "none", stroke: "#9DB8EE", strokeWidth: 2, strokeLinecap: "round" as const, strokeLinejoin: "round" as const, "aria-hidden": true };

const PRIVACY: { icon: ReactNode; title: string; body: string }[] = [
  {
    icon: <svg {...icon}><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V7a4 4 0 0 1 8 0v4" /></svg>,
    title: "Never reads passwords",
    body: "Password fields and read-only pages are skipped. Only the field you’re typing in is read.",
  },
  {
    icon: <svg {...icon}><path d="M4 7h16M4 12h10M4 17h6" /><path d="m15 15 5 5M20 15l-5 5" /></svg>,
    title: "Your words aren’t stored",
    body: "Text goes to your AI provider for the check, then it’s gone. Grammish keeps counts, never content.",
  },
  {
    icon: <svg {...icon}><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" /></svg>,
    title: "Other languages stay put",
    body: "The app checks the language first and skips messages that aren’t in English. Very short snippets may still be checked.",
  },
  {
    icon: <svg {...icon}><path d="M9 5v14M15 5v14" /></svg>,
    title: "Pause in one click",
    body: "For 30 minutes, an hour, or until you’re ready. Nothing is read while paused.",
  },
];

const FAQ = [
  {
    q: "Is Grammish really free?",
    a: "Yes, completely. No account, no plans, no card. Download it, open it, start typing. The AI checks run on us, with a generous daily limit; add your own Claude, OpenAI or Gemini key in Settings to go past it.",
  },
  {
    q: "Which apps does it work in?",
    a: "Most Windows apps with a standard text field: Slack, Teams, Outlook, Word, Chrome, Edge and Notepad. Apps that draw their own text, like some games, terminals and remote desktops, can’t be read.",
  },
  {
    q: "What is sent, and what is stored?",
    a: "When you pause, the field you’re typing in goes to Grammish and the AI provider you chose; messages in another language are skipped before sending. Grammish records how many checks you ran and in which app, for your usage page, never the text.",
  },
  {
    q: "Can I use my own API key?",
    a: "Yes, if you want a specific model, no daily limit, or your own provider account. Paste the key in the app’s Settings. It stays on your computer and passes through Grammish to the provider without being stored.",
  },
  {
    q: "What do the tones do?",
    a: "Choose Neutral, Formal or Casual right in the app. Suggestions follow that tone, and Rewrite turns a whole message around in it, keeping your facts and length.",
  },
  {
    q: "Is it really open source?",
    a: "Yes. Every line is public: the desktop app, the API, the website and the exact instructions sent to the AI. Read it, run your own server, or send a fix.",
  },
  {
    q: "Does it work on Mac?",
    a: "Not yet. Windows comes first and macOS is in the works.",
  },
];

const OPEN = [
  { title: "See exactly what the AI is told", body: "The rules for checks and rewrites are plain text files you can read.", path: "services/api/prompts/" },
  { title: "See exactly what leaves your computer", body: "The app reads only the focused field and skips passwords and other languages.", path: "apps/desktop/src-tauri/src/" },
  { title: "Run it on your own server", body: "The API and website ship with Docker. Point the app at your own address.", path: "docker-compose.yml" },
];

const wrap = "mx-auto max-w-[1120px] px-6";
const eyebrow = "text-[13px] font-semibold uppercase tracking-[0.08em] text-brand";
const h2 = "mt-3 font-display text-[44px] font-semibold leading-[1.1] tracking-[-0.015em]";
const lead = "mt-4 text-lg leading-relaxed text-ink-soft";
const card = "lift rounded-[20px] border border-line bg-white";

const Check = ({ color = "currentColor" }: { color?: string }) => (
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="m5 12 5 5 9-10" /></svg>
);

function Step({ n, title, body, children }: { n: number; title: string; body: string; children: ReactNode }) {
  return (
    <article className={`${card} flex flex-col gap-[18px] p-6`}>
      <div className="flex h-32 flex-col justify-center gap-3 rounded-[14px] border border-line bg-canvas p-[18px]">{children}</div>
      <div className="flex items-baseline gap-3">
        <span className="font-display text-[22px] font-semibold text-brand">{n}</span>
        <h3 className="text-[19px] font-semibold">{title}</h3>
      </div>
      <p className="text-[15px] leading-relaxed text-ink-soft">{body}</p>
    </article>
  );
}

export default function Landing() {
  return (
    <div className="min-h-screen overflow-x-clip bg-canvas">
      <SiteHeader />

      {/* Hero */}
      <section id="top" className={`${wrap} flex flex-wrap items-center gap-16 pb-24 pt-[72px]`}>
        <div className="min-w-0 flex-1 basis-[440px]">
          <span className="inline-flex items-center gap-2 rounded-full border border-line bg-white py-1.5 pl-2 pr-3 text-[13px] font-medium text-ink-soft">
            <span className="pulse size-2 rounded-full bg-success" />
            Free · Open source · For Windows
          </span>
          <h1 className="mt-[22px] font-display text-5xl font-semibold leading-[1.03] tracking-[-0.025em] md:text-[60px]">
            Write English you’re sure of, in every app.
          </h1>
          <p className="mt-[22px] max-w-[500px] text-[19px] leading-relaxed text-ink-soft">
            Grammish quietly checks what you type in Slack, Outlook, Word and your browser, and suggests clear, correct
            English with a one-line reason. Free, open source and no account, with the AI of your choice.
          </p>
          <div className="mt-8">
            <DownloadCta />
          </div>
        </div>
        <HeroDemo />
      </section>

      {/* Apps strip */}
      <section aria-label="Apps Grammish works in" className="overflow-hidden border-y border-line bg-white py-[22px]">
        <div className="marquee text-[17px] font-medium text-ink-soft">
          {APPS.map((a) => <span key={a}>{a}</span>)}
          {APPS.map((a) => <span key={`${a}-2`} aria-hidden="true">{a}</span>)}
        </div>
      </section>

      {/* What it catches */}
      <section className={`${wrap} reveal pt-[120px]`}>
        <div className={eyebrow}>What it catches</div>
        <h2 className={`${h2} max-w-[640px]`}>More than a spell checker.</h2>
        <p className={`${lead} max-w-[600px]`}>Four kinds of help, each with a short reason, so every fix teaches you something.</p>
        <div className="mt-11 grid grid-cols-[repeat(auto-fit,minmax(250px,1fr))] gap-4">
          {KINDS.map((k) => (
            <article key={k.kind} className={`${card} group overflow-hidden`}>
              <div className="px-6 py-7 text-xl leading-normal" style={{ background: k.tint }}>
                <span className="wave" style={{ textDecorationColor: COLORS[k.kind] } as CSSProperties}>{k.from}</span>
                <br />
                <b className="inline-block transition-transform duration-300 group-hover:translate-x-1">{k.to}</b>
              </div>
              <div className="px-6 pb-6 pt-5">
                <KindLabel kind={k.kind} />
                <p className="mt-2.5 text-[15px] leading-normal text-ink-soft">{k.why}</p>
              </div>
            </article>
          ))}
        </div>
      </section>

      {/* How it works */}
      <section id="how" className={`${wrap} reveal scroll-mt-20 pt-[120px]`}>
        <div className={eyebrow}>How it works</div>
        <h2 className={h2}>Up and running in two minutes.</h2>
        <div className="mt-11 grid grid-cols-[repeat(auto-fit,minmax(280px,1fr))] gap-4">
          <Step n={1} title="Install the app" body="It lives in a slim panel beside your work and stays out of the way until it has something useful to say.">
            <div className="flex items-center gap-2.5 text-sm font-semibold"><Mark className="size-[22px]" />Installing Grammish</div>
            <div className="h-2 overflow-hidden rounded-full bg-line"><div className="bar-fill h-full w-full rounded-full bg-brand" /></div>
          </Step>
          <Step n={2} title="Make it yours" body="No account, no sign-in. Pick your tone and, if you like, your AI provider, right in the app.">
            <div className="grid grid-cols-3 gap-1 rounded-[10px] bg-[#efede8] p-1 text-center text-[13px] font-medium text-ink-soft">
              <span className="rounded-lg py-1.5">Neutral</span>
              <span className="tone-pick rounded-lg py-1.5">Formal</span>
              <span className="rounded-lg py-1.5">Casual</span>
            </div>
            <div className="flex items-center justify-between rounded-[10px] border border-line bg-white px-3 py-2 text-[13px]">
              <span className="text-ink-soft">AI provider</span><span className="font-semibold">Claude</span>
            </div>
          </Step>
          <Step n={3} title="Just write" body="Pause for a second and suggestions appear, in whatever app you’re using. Copy a fix or let it go.">
            <div className="text-[15px]">
              Thanks for <span className="wave loop-wave" style={{ textDecorationColor: COLORS.spelling }}>you’re</span> help<span className="demo-caret" />
            </div>
            <div className="loop-card self-start rounded-full border border-line bg-white px-2.5 py-1.5 text-[13px]">
              <span className="text-muted line-through">you’re</span> → <b>your</b>
            </div>
          </Step>
        </div>
      </section>

      {/* Tones */}
      <section id="tones" className={`${wrap} reveal flex scroll-mt-20 flex-wrap items-center gap-16 pt-[120px]`}>
        <div className="min-w-0 flex-1 basis-[380px]">
          <div className={`${eyebrow} !text-tone`}>Tones and Rewrite</div>
          <h2 className={h2}>Sound right to every reader.</h2>
          <p className={lead}>
            Pick Neutral, Formal or Casual. Suggestions follow your tone, and Rewrite turns a whole message around in one
            click, keeping your facts and your length.
          </p>
          <ul className="mt-6 flex flex-col gap-3 text-base">
            {["Formal for clients and managers", "Casual for teammates and chats", "Switch any time from the app panel"].map((t) => (
              <li key={t} className="flex items-center gap-2.5"><Check color="var(--color-tone)" />{t}</li>
            ))}
          </ul>
        </div>
        <ToneDemo />
      </section>

      {/* Choose your AI */}
      <section id="ai" className={`${wrap} reveal flex scroll-mt-20 flex-wrap-reverse items-center gap-16 pt-[120px]`}>
        <ProviderPicker />
        <div className="min-w-0 flex-1 basis-[380px]">
          <div className={eyebrow}>Choose your AI</div>
          <h2 className={h2}>Your AI, your call.</h2>
          <p className={lead}>
            Pick Claude, OpenAI or Gemini and the model you like. It runs on us at no cost, or you can bring your own API
            key if you prefer.
          </p>
        </div>
      </section>

      {/* Privacy */}
      <section id="privacy" className={`${wrap} reveal scroll-mt-20 pt-[120px]`}>
        <div className="rounded-[28px] bg-ink px-6 py-14 text-white sm:px-12">
          <div className="text-[13px] font-semibold uppercase tracking-[0.08em] text-[#9DB8EE]">Privacy</div>
          <h2 className={`${h2} max-w-[620px]`}>Private by design, not by promise.</h2>
          <p className="mt-4 max-w-[620px] text-lg leading-relaxed text-[#C9CCD3]">
            And you can check: <a href="#open-source" className="text-white underline underline-offset-4">the code is open</a>.
          </p>
          <div className="mt-10 grid grid-cols-[repeat(auto-fit,minmax(220px,1fr))] gap-4">
            {PRIVACY.map((p) => (
              <div key={p.title} className="rounded-[18px] border border-white/10 bg-white/5 p-[22px] transition-colors duration-200 hover:bg-white/[0.08]">
                {p.icon}
                <h3 className="mt-3.5 text-[17px] font-semibold">{p.title}</h3>
                <p className="mt-2 text-[15px] leading-normal text-[#C9CCD3]">{p.body}</p>
              </div>
            ))}
          </div>
        </div>
      </section>

      {/* Open source */}
      <section id="open-source" className={`${wrap} reveal scroll-mt-20 pt-[120px]`}>
        <div className="flex flex-wrap items-center gap-12 rounded-[28px] border border-line bg-white p-6 sm:p-12">
          <div className="min-w-0 flex-1 basis-[380px]">
            <div className={eyebrow}>Open source</div>
            <h2 className={h2}>Every line is public.</h2>
            <p className={lead}>
              Don’t take our word for any of this. The app, the server and the rules we give the AI are all on GitHub, for
              anyone to read, run or improve.
            </p>
            <a href={REPO_URL} target="_blank" rel="noreferrer" className="btn mt-7 min-h-12 gap-2 rounded-xl px-6 text-base">
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="m8 7-5 5 5 5M16 7l5 5-5 5" /></svg>
              View the code on GitHub
            </a>
          </div>
          <ul className="grid min-w-0 flex-1 basis-[380px] gap-3">
            {OPEN.map((o) => (
              <li key={o.title} className="lift flex gap-4 rounded-2xl border border-line bg-canvas p-5">
                <span className="mt-0.5 grid size-9 shrink-0 place-items-center rounded-full bg-brand-tint text-brand"><Check /></span>
                <span>
                  <span className="block font-semibold">{o.title}</span>
                  <span className="mt-1 block text-[15px] leading-normal text-ink-soft">{o.body}</span>
                  {o.path && <code className="mt-2 inline-block rounded-md bg-white px-2 py-0.5 font-mono text-[12px] text-ink-soft ring-1 ring-line">{o.path}</code>}
                </span>
              </li>
            ))}
          </ul>
        </div>
      </section>

      {/* FAQ */}
      <section id="faq" className={`${wrap} reveal flex scroll-mt-20 flex-wrap gap-12 pt-[120px]`}>
        <div className="min-w-0 flex-1 basis-[280px]">
          <div className={eyebrow}>FAQ</div>
          <h2 className={h2}>Questions, answered.</h2>
          <p className="mt-4 text-[17px] leading-relaxed text-ink-soft">
            No account, no catch: download, open, write.
          </p>
        </div>
        <div className="min-w-0 flex-[2_1_520px] divide-y divide-line border-y border-line">
          {FAQ.map((f) => (
            <details key={f.q} className="faq group">
              <summary className="flex cursor-pointer list-none items-center justify-between gap-6 py-[22px] text-lg font-semibold [&::-webkit-details-marker]:hidden">
                {f.q}
                <span className="grid size-[30px] shrink-0 place-items-center rounded-full border border-line text-ink-soft transition-transform duration-300 group-open:rotate-45" aria-hidden="true">
                  <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round"><path d="M12 5v14M5 12h14" /></svg>
                </span>
              </summary>
              <p className="pb-[22px] pr-12 text-base leading-relaxed text-ink-soft">{f.a}</p>
            </details>
          ))}
        </div>
      </section>

      {/* Final call to action */}
      <section id="download" className={`${wrap} reveal scroll-mt-20 py-[120px]`}>
        <div className="relative flex flex-wrap items-center justify-between gap-8 overflow-hidden rounded-[28px] bg-brand px-6 py-16 text-white sm:px-12">
          <svg viewBox="0 0 64 64" aria-hidden="true" className="pointer-events-none absolute -bottom-[90px] -right-[60px] size-80 opacity-[0.12]">
            <path d="M19 25.5l8.5 8.5L45 16.5" fill="none" stroke="#fff" strokeWidth="6.5" strokeLinecap="round" strokeLinejoin="round" />
            <path d="M14 46.5q4.5-5.5 9 0t9 0t9 0t9 0" fill="none" stroke="#fff" strokeWidth="4.5" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
          <div className="relative min-w-0 flex-1 basis-[400px]">
            <h2 className="font-display text-[40px] font-semibold leading-[1.08] tracking-[-0.015em] md:text-[48px]">Send your next message with confidence.</h2>
            <p className="mt-3.5 text-lg leading-relaxed text-[#DCE6FA]">Free and ready in two minutes. Windows today, macOS next.</p>
          </div>
          <div className="relative min-w-0 flex-1 basis-[360px] md:max-w-[460px]">
            <DownloadCta dark />
          </div>
        </div>
      </section>

      <footer className="border-t border-line">
        <div className={`${wrap} flex flex-wrap items-center justify-between gap-4 py-7 text-sm text-muted`}>
          <span className="flex items-center gap-2"><Mark className="size-5" />© {new Date().getFullYear()} Grammish</span>
          <div className="flex gap-5">
            <a href="#privacy" className="hover:text-ink">Privacy</a>
            <a href="#faq" className="hover:text-ink">FAQ</a>
            <a href={REPO_URL} target="_blank" rel="noreferrer" className="hover:text-ink">GitHub</a>
          </div>
        </div>
      </footer>
    </div>
  );
}
