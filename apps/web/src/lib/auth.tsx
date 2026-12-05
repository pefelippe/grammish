"use client";

import { ReactNode, Suspense, use, useSyncExternalStore } from "react";
import { redirect } from "next/navigation";
import { api, ApiError, tokenStore, User } from "./api";
import { invalidate, resource } from "./resource";

const ME = "me";

const Loading = () => <div className="p-10 text-center text-sm text-muted">Loading…</div>;

/** The saved token: undefined until hydrated (the server can't see localStorage), null when signed out. */
function useToken(): string | null | undefined {
  return useSyncExternalStore(
    (onChange) => {
      window.addEventListener("storage", onChange);
      return () => window.removeEventListener("storage", onChange);
    },
    () => tokenStore.get(),
    () => undefined,
  );
}

/** The signed-in admin, or null when the session is gone (the token is then cleared). */
async function fetchMe(): Promise<User | null> {
  try {
    return (await api<{ user: User }>("/v1/me")).user;
  } catch (e) {
    if (e instanceof ApiError && e.status === 401) {
      tokenStore.clear();
      return null;
    }
    throw e;
  }
}

function loginUrl() {
  return `/login?next=${encodeURIComponent(location.pathname + location.search)}`;
}

/**
 * Renders `children` with the signed-in admin. Without a valid session it
 * redirects to /login, coming back to the current page afterwards.
 */
export function RequireUser({ children }: { children: (user: User) => ReactNode }) {
  const token = useToken();
  if (token === undefined) return <Loading />;
  if (token === null) redirect(loginUrl());
  return (
    <Suspense fallback={<Loading />}>
      <LoadUser>{children}</LoadUser>
    </Suspense>
  );
}

function LoadUser({ children }: { children: (user: User) => ReactNode }) {
  const me = use(resource(ME, fetchMe));
  if (!me.ok) return <p className="p-10 text-center text-sm text-red-600">{me.error}</p>;
  if (!me.value) redirect(loginUrl());
  return children(me.value);
}

/** Call after signing in, so the next page loads the new session. */
export function sessionChanged() {
  invalidate(ME);
}

export async function signOut() {
  try {
    await api("/v1/auth/logout", { method: "POST" });
  } catch {
    // the session may already be gone
  }
  tokenStore.clear();
  location.href = "/";
}
