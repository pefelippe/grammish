import { Mark } from "@/components/ui";
import { REPO_URL, WINDOWS_URL } from "@/lib/site";
import { wrap } from "../Section";

const link = "text-ink-soft hover:text-brand";

export function Footer() {
  return (
    <footer className="border-t border-rule">
      <div className={`${wrap} grid gap-7 py-12 text-sm [grid-template-columns:repeat(auto-fit,minmax(180px,1fr))]`}>
        <div className="flex flex-col gap-2.5">
          <span className="flex items-center gap-2"><Mark className="size-6" /><b className="text-lg tracking-[-0.03em]">Grammish</b></span>
          <span className="text-xs text-muted">Free and open source. MIT license.</span>
        </div>
        <nav className="flex flex-col gap-2" aria-label="Get Grammish">
          <b>Get Grammish</b>
          <a href={WINDOWS_URL} className={link}>Download for Windows</a>
          <a href={`${REPO_URL}/releases`} target="_blank" rel="noreferrer" className={link}>All releases</a>
          <span className="text-xs text-muted">macOS: coming next</span>
        </nav>
        <nav className="flex flex-col gap-2" aria-label="Learn more">
          <b>Learn more</b>
          <a href="#features" className={link}>Features</a>
          <a href="#ai" className={link}>AI models</a>
          <a href="#privacy" className={link}>Privacy</a>
          <a href="#faq" className={link}>FAQ</a>
        </nav>
        <nav className="flex flex-col gap-2" aria-label="Open source">
          <b>Open source</b>
          <a href={REPO_URL} target="_blank" rel="noreferrer" className={link}>GitHub</a>
          <a href={`${REPO_URL}/issues/new`} target="_blank" rel="noreferrer" className={link}>Report a bug</a>
          <a href={`${REPO_URL}/blob/main/LICENSE`} target="_blank" rel="noreferrer" className={link}>License</a>
        </nav>
      </div>
    </footer>
  );
}
