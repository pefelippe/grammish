"use client";

import { usePlatform, type Platform } from "@/lib/browser";
import { REPO_URL, WINDOWS_URL } from "@/lib/site";
import { GitHubIcon } from "./icons";
import { ButtonLink, Free } from "./Section";

const NOTE: Record<Platform, string> = {
  windows: "No account. No subscription. Windows 10 and 11, macOS next.",
  "": "No account. No subscription. Windows 10 and 11, macOS next.",
  mac: "The Mac app is in the works. For now, Grammish runs on Windows.",
  linux: "Grammish is on Windows for now; macOS is next.",
  mobile: "Grammish runs on your Windows computer. Open this page there to download it.",
};

/** The download button, the GitHub link, and a note that adapts to the visitor's system. */
export function DownloadCta({ big = false, align = "center" }: { big?: boolean; align?: "center" | "start" }) {
  const platform = usePlatform();
  const size = big ? "min-h-[58px] w-full max-w-[340px] text-base" : "";
  return (
    <div className={`flex flex-col ${align === "center" ? "items-center" : "items-start"}`}>
      <div className={`flex w-full flex-wrap gap-3.5 ${align === "center" ? "justify-center" : ""}`}>
        <ButtonLink href={WINDOWS_URL} primary className={size}>
          Download for Windows <Free /> <span aria-hidden="true">→</span>
        </ButtonLink>
        <ButtonLink href={REPO_URL} target="_blank" rel="noreferrer" className={size}>
          <GitHubIcon /> Open source on GitHub
        </ButtonLink>
      </div>
      <p className="mt-4 text-[13px] text-muted">{NOTE[platform]}</p>
    </div>
  );
}
