import type { Metadata } from "next";
import Link from "next/link";
import { AlertIcon, DownloadIcon, HomeIcon } from "@/components/landing/icons";
import { Logo } from "@/components/ui";
import { REPO_URL, WINDOWS_URL } from "@/lib/site";

export const metadata: Metadata = { title: "Page not found" };

const option =
  "flex items-center gap-3.5 rounded-[10px] border border-line bg-white px-[18px] py-3.5 text-base text-ink transition-colors hover:border-brand hover:bg-brand-tint";
const icon = "grid size-9 shrink-0 place-items-center rounded-lg bg-brand-tint text-brand";

export default function NotFound() {
  return (
    <div className="flex min-h-screen flex-col bg-white">
      <header className="px-6 py-[22px] md:px-10">
        <Logo className="text-[21px]" />
      </header>
      <main className="flex flex-1 flex-col items-center gap-5 px-6 pb-24 pt-16 text-center">
        <svg width="180" height="90" viewBox="0 0 180 90" aria-hidden="true">
          <path d="M14 58q19-26 38 0t38 0t38 0t38 0" fill="none" stroke="#d8d8d8" strokeWidth="10" strokeLinecap="round" />
          <path d="M76 22l28 28M104 22L76 50" fill="none" stroke="#ee1437" strokeWidth="8" strokeLinecap="round" />
        </svg>
        <p className="text-[13px] font-semibold text-muted">Error 404</p>
        <h1 className="max-w-[760px] font-display text-[38px] font-bold leading-[1.08] tracking-[-0.01em] text-headline md:text-[48px]">
          This page has a typo we can&rsquo;t fix
        </h1>
        <p className="max-w-[600px] text-lg leading-relaxed text-ink-soft">
          The link may be old, or the page has moved. One of these should get you back on track:
        </p>
        <nav className="mt-3 flex w-full max-w-[420px] flex-col gap-2.5 text-left" aria-label="Where to go">
          <Link href="/" className={option}><span className={icon}><HomeIcon /></span>Go to the homepage<span className="flex-1" /><span className="text-brand" aria-hidden="true">→</span></Link>
          <a href={WINDOWS_URL} className={option}><span className={icon}><DownloadIcon /></span>Download Grammish<span className="flex-1" /><span className="text-brand" aria-hidden="true">→</span></a>
          <a href={`${REPO_URL}/issues/new`} target="_blank" rel="noreferrer" className={option}><span className={icon}><AlertIcon /></span>Report a broken link on GitHub<span className="flex-1" /><span className="text-brand" aria-hidden="true">→</span></a>
        </nav>
      </main>
    </div>
  );
}
