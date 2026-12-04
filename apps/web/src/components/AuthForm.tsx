"use client";

import Link from "next/link";
import { FormEvent, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { api, tokenStore, User } from "@/lib/api";
import { ErrorText, Logo } from "./ui";

export function AuthForm({ mode }: { mode: "login" | "signup" }) {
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
      router.replace(next);
    } catch (err) {
      setError((err as Error).message);
      setBusy(false);
    }
  }

  const isSignup = mode === "signup";
  const otherHref = `${isSignup ? "/login" : "/signup"}${next !== "/dashboard" ? `?next=${encodeURIComponent(next)}` : ""}`;

  return (
    <main className="grid min-h-screen place-items-center px-6">
      <div className="w-full max-w-sm">
        <Logo className="mb-8 justify-center" />
        <div className="rounded-xl border border-line bg-white p-6">
          <h1 className="text-lg font-semibold">{isSignup ? "Create your account" : "Sign in"}</h1>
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
          {isSignup ? "Already have an account? " : "New to Grammish? "}
          <Link href={otherHref} className="text-brand hover:underline">{isSignup ? "Sign in" : "Create an account"}</Link>
        </p>
      </div>
    </main>
  );
}

/** Only allow same-site relative redirects. */
function safeNext(next: string | null) {
  return next && next.startsWith("/") && !next.startsWith("//") ? next : "/dashboard";
}
