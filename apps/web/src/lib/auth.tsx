"use client";

import { useCallback, useEffect, useState } from "react";
import { usePathname, useRouter } from "next/navigation";
import { api, ApiError, Settings, tokenStore, User } from "./api";

interface MeState {
  user: User | null;
  settings: Settings | null;
  loading: boolean;
  reload: () => Promise<void>;
}

/**
 * Loads the signed-in user. Without a valid session it redirects to /login,
 * coming back to the current page afterwards.
 */
export function useRequireUser(opts: { admin?: boolean } = {}): MeState {
  const router = useRouter();
  const pathname = usePathname();
  const [user, setUser] = useState<User | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [loading, setLoading] = useState(true);

  const reload = useCallback(async () => {
    const goLogin = () => router.replace(`/login?next=${encodeURIComponent(location.pathname + location.search)}`);
    if (!tokenStore.get()) {
      goLogin();
      return;
    }
    try {
      const me = await api<{ user: User; settings: Settings }>("/v1/me");
      if (opts.admin && me.user.role !== "admin") {
        router.replace("/dashboard");
        return;
      }
      setUser(me.user);
      setSettings(me.settings);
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
  }, [router, opts.admin]);

  useEffect(() => {
    reload();
  }, [reload, pathname]);

  return { user, settings, loading, reload };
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
