"use client";

import { useCallback, useEffect, useState } from "react";
import { usePathname, useRouter } from "next/navigation";
import { api, ApiError, tokenStore, User } from "./api";

interface MeState {
  user: User | null;
  loading: boolean;
  reload: () => Promise<void>;
}

/**
 * Loads the signed-in admin. Without a valid session it redirects to /login,
 * coming back to the current page afterwards.
 */
export function useRequireUser(): MeState {
  const router = useRouter();
  const pathname = usePathname();
  const [user, setUser] = useState<User | null>(null);
  const [loading, setLoading] = useState(true);

  const reload = useCallback(async () => {
    const goLogin = () => router.replace(`/login?next=${encodeURIComponent(location.pathname + location.search)}`);
    if (!tokenStore.get()) {
      goLogin();
      return;
    }
    try {
      const me = await api<{ user: User }>("/v1/me");
      setUser(me.user);
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) {
        tokenStore.clear();
        goLogin();
        return;
      }
      throw e;
    } finally {
      setLoading(false);
    }
  }, [router]);

  useEffect(() => {
    reload();
  }, [reload, pathname]);

  return { user, loading, reload };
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
