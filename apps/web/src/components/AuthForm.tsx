"use client";

import { FormEvent, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { api, tokenStore, User } from "@/lib/api";
import { sessionChanged } from "@/lib/auth";
import { ErrorText, Logo } from "./ui";

/** Sign-in for the admin panel. The app itself has no accounts. */
export function AuthForm() {
  const [mode, setMode] = useState<"login" | "signup">("login");
  const router = useRouter();
  const params = useSearchParams();
  const next = safeNext(params.get("next"));
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function onSubmit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const form = new FormData(e.currentTarget);
    setBusy(true);
    setError("");
    try {
      const res = await api<{ token: string; user: User }>(`/v1/auth/${mode}`, {
        method: "POST",
        body: Object.fromEntries(form.entries()),
      });
      tokenStore.set(res.token);
      sessionChanged();
      router.replace(next);
    } catch (err) {
      setError((err as Error).message);
      setBusy(false);
    }
  }

  const isSignup = mode === "signup";

  return (
    <main className="grid min-h-screen place-items-center px-6">
      <div className="w-full max-w-sm">
        <Logo className="mb-8 justify-center" />
        <div className="rounded-2xl border border-line bg-white p-6">
          <h1 className="font-display text-2xl font-semibold">{isSignup ? "Set up an admin account" : "Admin sign in"}</h1>
          <p className="mt-1 text-sm text-ink-soft">
            {isSignup ? "Only emails listed in GRAMMISH_ADMIN_EMAILS can create one." : "For the people who run Grammish. The app needs no account."}
          </p>
          <form onSubmit={onSubmit} className="mt-5 space-y-4">
            {isSignup && (
              <div>
                <label className="label" htmlFor="name">Name</label>
                <input id="name" name="name" className="input" autoComplete="name" />
              </div>
            )}
            <div>
              <label className="label" htmlFor="email">Email</label>
              <input id="email" name="email" type="email" required className="input" autoComplete="email" />
            </div>
            <div>
              <label className="label" htmlFor="password">Password</label>
              <input
                id="password" name="password" type="password" required minLength={8} className="input"
                autoComplete={isSignup ? "new-password" : "current-password"}
              />
              {isSignup && <p className="mt-1 text-xs text-muted">At least 8 characters.</p>}
            </div>
            <ErrorText>{error}</ErrorText>
            <button className="btn w-full" disabled={busy}>
              {busy ? "Please wait…" : isSignup ? "Create account" : "Sign in"}
            </button>
          </form>
        </div>
        <p className="mt-4 text-center text-sm text-muted">
          {isSignup ? "Already set up? " : "First time running Grammish? "}
          <button type="button" onClick={() => { setMode(isSignup ? "login" : "signup"); setError(""); }} className="text-brand hover:underline">
            {isSignup ? "Sign in" : "Set up an admin account"}
          </button>
        </p>
      </div>
    </main>
  );
}

/** Only allow same-site relative redirects. */
function safeNext(next: string | null) {
  return next && next.startsWith("/") && !next.startsWith("//") ? next : "/admin";
}
