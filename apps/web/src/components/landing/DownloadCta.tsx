"use client";

import { usePlatform, type Platform } from "@/lib/browser";
import { DownloadIcon } from "./icons";
import { PillLink } from "./Section";

export const WINDOWS_URL = process.env.NEXT_PUBLIC_DOWNLOAD_WINDOWS_URL || "https://github.com/pefelippe/grammish/releases/latest/download/Grammish-Setup-x64.exe";

const NOTE: Record<Platform, string> = {
  windows: "Free. No account. Windows 10 and 11. macOS is next.",
  "": "Free. No account. Windows 10 and 11. macOS is next.",
  mac: "The Mac app is in the works. For now, Grammish runs on Windows.",
  linux: "Grammish is on Windows for now; macOS is next.",
  mobile: "Grammish runs on your Windows computer. Open this page there to download it.",
};

/** The download button, an optional second link, and a note that adapts to the visitor's system. */
export function DownloadCta({ secondary, note = true }: { secondary?: { href: string; label: string }; note?: boolean }) {
  const platform = usePlatform();
  return (
    <div className="flex flex-col items-center">
      <div className="flex flex-wrap justify-center gap-3.5">
        <PillLink href={WINDOWS_URL} primary>
          <DownloadIcon /> Download for Windows
        </PillLink>
        {secondary && <PillLink href={secondary.href}>{secondary.label}</PillLink>}
      </div>
      {note && <p className="mt-[18px] text-sm text-muted">{NOTE[platform]}</p>}
    </div>
  );
}
