"use client";

import Link from "next/link";

/** The Grammish mark: a check over a suggestion underline. Same drawing as app/icon.svg. */
export function Mark({ className = "" }: { className?: string }) {
  return (
    <svg viewBox="0 0 64 64" className={className} aria-hidden="true">
      <rect width="64" height="64" rx="16" fill="#027E6F" />
      <path d="M19 25.5l8.5 8.5L45 16.5" fill="none" stroke="#fff" strokeWidth="6.5" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M14 46.5q4.5-5.5 9 0t9 0t9 0t9 0" fill="none" stroke="#fff" strokeWidth="4.5" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function Logo({ className = "" }: { className?: string }) {
  return (
    <Link href="/" className={`flex items-center gap-2 font-bold tracking-[-0.03em] text-ink ${className}`}>
      <Mark className="size-7" />
      Grammish
    </Link>
  );
}
