"use client";

import { Suspense, useState } from "react";
import { useSearchParams } from "next/navigation";
import { api } from "@/lib/api";
import { useRequireUser } from "@/lib/auth";
import { ErrorText, Logo, Spinner } from "@/components/ui";

/** The desktop app opens this page to connect itself to the account. */
export default function DevicePage() {
  return (
    <Suspense fallback={<Spinner />}>
      <ConnectDevice />
    </Suspense>
  );
}

function ConnectDevice() {
  const { user, loading } = useRequireUser();
  const params = useSearchParams();
  const [code, setCode] = useState(params.get("code") ?? "");
  const [state, setState] = useState<"idle" | "busy" | "done">("idle");
  const [error, setError] = useState("");

  if (loading || !user) return <Spinner />;

  async function approve() {
    setState("busy");
    setError("");
    try {
      await api("/v1/device/approve", { method: "POST", body: { user_code: code } });
      setState("done");
    } catch (err) {
      setError((err as Error).message);
      setState("idle");
    }
  }

  return (
    <main className="grid min-h-screen place-items-center px-6">
      <div className="w-full max-w-sm">
        <Logo className="mb-8 justify-center" />
        <div className="rounded-xl border border-line bg-white p-6 text-center">
          {state === "done" ? (
            <>
              <h1 className="text-lg font-semibold">App connected</h1>
              <p className="mt-2 text-sm text-muted">You can close this tab and go back to Grammish.</p>
            </>
          ) : (
            <>
              <h1 className="text-lg font-semibold">Connect the desktop app</h1>
              <p className="mt-2 text-sm text-muted">
                Check that this code matches the one shown in the Grammish app, then connect it to{" "}
                <b className="text-ink">{user.email}</b>.
              </p>
              <input
                className="input mt-5 text-center font-mono text-xl tracking-widest uppercase" value={code}
                onChange={(e) => setCode(e.target.value)} placeholder="XXXX-XXXX" aria-label="Code"
              />
              <div className="mt-3"><ErrorText>{error}</ErrorText></div>
              <button className="btn mt-4 w-full" onClick={approve} disabled={!code || state === "busy"}>
                {state === "busy" ? "Connecting…" : "Connect app"}
              </button>
            </>
          )}
        </div>
      </div>
    </main>
  );
}
