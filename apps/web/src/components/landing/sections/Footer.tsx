import { Mark } from "@/components/ui";
import { REPO_URL } from "@/lib/site";
import { wrap } from "../Section";

export function Footer() {
  return (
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
  );
}
