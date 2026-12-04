"use client";

import { useEffect, useState } from "react";

export const WINDOWS_URL = process.env.NEXT_PUBLIC_DOWNLOAD_WINDOWS_URL || "https://github.com/pefelippe/grammish/releases/latest";

type Platform = "windows" | "mac" | "linux" | "mobile" | "";

function detect(): Platform {
  const ua = navigator.userAgent;
  if (/Android|iPhone|iPad|iPod|Mobile/i.test(ua)) return "mobile";
  if (/Windows/i.test(ua)) return "windows";
  if (/Macintosh|Mac OS X/i.test(ua)) return "mac";
  if (/Linux|CrOS/i.test(ua)) return "linux";
  return "";
}

const NOTE: Record<Platform, string> = {
  windows: "Free. No account. Windows 10 and 11.",
  "": "Free. No account. Windows 10 and 11.",
  mac: "The Mac app is in the works. For now, Grammish runs on Windows.",
  linux: "Grammish is on Windows for now; macOS is next.",
  mobile: "Grammish runs on your Windows computer. Open this page there to download it.",
};

const LaptopIcon = () => (
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="4" y="5" width="16" height="11" rx="2" /><path d="M2 19h20" /></svg>
);

const DownloadIcon = () => (
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M12 3v12" /><path d="m7 10 5 5 5-5" /><path d="M5 21h14" /></svg>
);

/** The download button, with a note that adapts to the visitor's system. */
export function DownloadCta({ dark = false }: { dark?: boolean }) {
  const [platform, setPlatform] = useState<Platform>("");
  useEffect(() => setPlatform(detect()), []);

  return (
    <div>
      <div className="flex flex-wrap gap-3">
      <a
        href={WINDOWS_URL}
        className={dark
          ? "inline-flex min-h-[52px] items-center gap-2 rounded-xl bg-white px-6 text-base font-semibold text-ink transition hover:bg-canvas"
          : "btn min-h-[52px] gap-2 rounded-xl px-6 text-base"}
      >
        <DownloadIcon /> Download for Windows
      </a>
      {/* No Mac build yet: shown so Mac visitors know it's coming. */}
      <button
        type="button" disabled aria-describedby="mac-soon"
        className={`inline-flex min-h-[52px] cursor-not-allowed items-center gap-2 rounded-xl border px-6 text-base font-semibold ${
          dark ? "border-white/30 text-white/70" : "border-line bg-white text-muted"
        }`}
      >
        <LaptopIcon /> macOS
        <span id="mac-soon" className={`rounded-full px-2 py-0.5 text-[11px] font-semibold uppercase tracking-[0.06em] ${dark ? "bg-white/15 text-white" : "bg-brand-tint text-brand"}`}>
          Coming soon
        </span>
      </button>
      </div>
      <p className={`mt-3 text-sm ${dark ? "text-[#DCE6FA]" : "text-muted"}`}>{NOTE[platform]}</p>
    </div>
  );
}
