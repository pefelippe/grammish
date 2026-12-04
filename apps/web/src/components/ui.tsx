"use client";

import Link from "next/link";
import { ReactNode } from "react";
import { signOut } from "@/lib/auth";
import { User } from "@/lib/api";

/** The Grammish mark: a check over a suggestion underline. Same drawing as app/icon.svg. */
export function Mark({ className = "" }: { className?: string }) {
  return (
    <svg viewBox="0 0 64 64" className={className} aria-hidden="true">
      <rect width="64" height="64" rx="15" fill="#1D5FD6" />
      <path d="M19 25.5l8.5 8.5L45 16.5" fill="none" stroke="#fff" strokeWidth="6.5" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M14 46.5q4.5-5.5 9 0t9 0t9 0t9 0" fill="none" stroke="#fff" strokeWidth="4.5" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function Logo({ className = "" }: { className?: string }) {
  return (
    <Link href="/" className={`flex items-center gap-2 font-semibold tracking-tight ${className}`}>
      <Mark className="size-7" />
      Grammish
    </Link>
  );
}

export function AppHeader({ user }: { user: User | null }) {
  return (
    <header className="border-b border-line bg-white">
      <div className="mx-auto flex h-14 max-w-5xl items-center justify-between px-6">
        <div className="flex items-center gap-6">
          <Logo />
          <nav className="flex gap-4 text-sm text-muted">
            <Link href="/admin" className="hover:text-ink">Admin</Link>
          </nav>
        </div>
        {user && (
          <div className="flex items-center gap-3 text-sm">
            <span className="text-muted">{user.email}</span>
            <button onClick={signOut} className="btn-ghost">Sign out</button>
          </div>
        )}
      </div>
    </header>
  );
}

export function Card({ title, description, children, actions }: {
  title: string;
  description?: string;
  children: ReactNode;
  actions?: ReactNode;
}) {
  return (
    <section className="rounded-2xl border border-line bg-white p-6">
      <div className="mb-4 flex items-start justify-between gap-4">
        <div>
          <h2 className="font-display text-xl font-semibold">{title}</h2>
          {description && <p className="mt-1 text-sm text-muted">{description}</p>}
        </div>
        {actions}
      </div>
      {children}
    </section>
  );
}

export function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg border border-line px-4 py-3">
      <div className="text-xs uppercase tracking-wide text-muted">{label}</div>
      <div className="mt-1 font-display text-2xl font-semibold tabular-nums">{value}</div>
    </div>
  );
}

export function ErrorText({ children }: { children: ReactNode }) {
  if (!children) return null;
  return <p className="text-sm text-red-600">{children}</p>;
}

export function Spinner() {
  return <div className="p-10 text-center text-sm text-muted">Loading…</div>;
}

/** Small bar chart of checks per day; no chart library needed. */
export function DailyBars({ days }: { days: { day: string; checks: number }[] }) {
  if (days.length === 0) return <p className="text-sm text-muted">No checks in the last 30 days.</p>;
  const max = Math.max(...days.map((d) => d.checks));
  return (
    <div className="flex h-28 items-end gap-1" role="img" aria-label="Checks per day">
      {days.map((d) => (
        <div key={d.day} className="group relative flex-1">
          <div className="rounded-t bg-brand/80 group-hover:bg-brand" style={{ height: `${Math.max(4, (d.checks / max) * 112)}px` }} />
          <div className="pointer-events-none absolute bottom-full left-1/2 mb-1 hidden -translate-x-1/2 whitespace-nowrap rounded bg-ink px-2 py-1 text-xs text-white group-hover:block">
            {d.day}: {d.checks}
          </div>
        </div>
      ))}
    </div>
  );
}
