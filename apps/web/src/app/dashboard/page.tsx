"use client";

import { FormEvent, useEffect, useState } from "react";
import {
  api, ApiKeyInfo, compact, PROVIDER_LABEL, ProviderInfo, ProviderName, Settings, UsageDay, usd,
} from "@/lib/api";
import { useRequireUser } from "@/lib/auth";
import { AppHeader, Card, DailyBars, ErrorText, Spinner, Stat } from "@/components/ui";

const WINDOWS_URL = process.env.NEXT_PUBLIC_DOWNLOAD_WINDOWS_URL ?? "https://github.com/pefelippe/grammish/releases/latest";

export default function Dashboard() {
  const { user, settings, loading } = useRequireUser();
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [defaultProvider, setDefaultProvider] = useState<ProviderName>("anthropic");

  useEffect(() => {
    if (!user) return;
    api<{ providers: ProviderInfo[]; default_provider: ProviderName }>("/v1/providers").then((r) => {
      setProviders(r.providers);
      setDefaultProvider(r.default_provider);
    });
  }, [user]);

  if (loading || !user || !settings) return <><AppHeader user={user} /><Spinner /></>;

  return (
    <>
      <AppHeader user={user} />
      <main className="mx-auto max-w-5xl space-y-6 px-6 py-8">
        <h1 className="text-2xl font-bold tracking-tight">Hi{user.name ? `, ${user.name}` : ""}</h1>
        <Card
          title="Get the desktop app"
          description="Install Grammish, open it and click “Sign in”. Your browser will ask you to confirm the connection."
          actions={<a href={WINDOWS_URL} className="btn">Download for Windows</a>}
        >
          <p className="text-sm text-muted">macOS version coming soon.</p>
        </Card>
        <ProviderCard settings={settings} providers={providers} defaultProvider={defaultProvider} />
        <KeysCard providers={providers} />
        <UsageCard />
      </main>
    </>
  );
}

function ProviderCard({ settings, providers, defaultProvider }: {
  settings: Settings;
  providers: ProviderInfo[];
  defaultProvider: ProviderName;
}) {
  const [provider, setProvider] = useState<ProviderName | "">(settings.provider);
  const [model, setModel] = useState(settings.model);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  const effective = provider || defaultProvider;
  const defaultModel = providers.find((p) => p.name === effective)?.default_model ?? "";

  async function save(e: FormEvent) {
    e.preventDefault();
    setError("");
    setStatus("");
    try {
      await api("/v1/me/settings", { method: "PUT", body: { provider, model: provider ? model : "" } });
      setStatus("Saved. The app uses it on the next check.");
    } catch (err) {
      setError((err as Error).message);
    }
  }

  return (
    <Card title="AI provider" description="Which AI checks your writing.">
      <form onSubmit={save} className="grid gap-4 sm:grid-cols-[1fr_1fr_auto] sm:items-end">
        <div>
          <label className="label" htmlFor="provider">Provider</label>
          <select
            id="provider" className="input" value={provider}
            onChange={(e) => { setProvider(e.target.value as ProviderName | ""); setModel(""); }}
          >
            <option value="">Default ({PROVIDER_LABEL[defaultProvider]})</option>
            {providers.map((p) => <option key={p.name} value={p.name}>{PROVIDER_LABEL[p.name]}</option>)}
          </select>
        </div>
        <div>
          <label className="label" htmlFor="model">Model</label>
          <input
            id="model" className="input" value={model} disabled={!provider}
            placeholder={defaultModel ? `Default: ${defaultModel}` : "Default model"}
            onChange={(e) => setModel(e.target.value)}
          />
        </div>
        <button className="btn">Save</button>
      </form>
      <div className="mt-3">
        <ErrorText>{error}</ErrorText>
        {status && <p className="text-sm text-green-700">{status}</p>}
      </div>
    </Card>
  );
}

function KeysCard({ providers }: { providers: ProviderInfo[] }) {
  const [keys, setKeys] = useState<ApiKeyInfo[]>([]);
  const [error, setError] = useState("");

  const load = () => api<{ keys: ApiKeyInfo[] }>("/v1/me/api-keys").then((r) => setKeys(r.keys));
  useEffect(() => { load(); }, []);

  async function saveKey(provider: ProviderName, key: string) {
    setError("");
    try {
      await api(`/v1/me/api-keys/${provider}`, { method: "PUT", body: { key } });
      await load();
    } catch (err) {
      setError((err as Error).message);
    }
  }

  async function removeKey(provider: ProviderName) {
    await api(`/v1/me/api-keys/${provider}`, { method: "DELETE" });
    await load();
  }

  return (
    <Card
      title="Your own API keys (optional)"
      description="Add a key to pay the provider directly. Without one, checks use the Grammish service. Keys are stored encrypted."
    >
      <div className="divide-y divide-line">
        {providers.map((p) => (
          <KeyRow
            key={p.name} provider={p.name} info={keys.find((k) => k.provider === p.name)}
            onSave={(k) => saveKey(p.name, k)} onRemove={() => removeKey(p.name)}
          />
        ))}
      </div>
      <ErrorText>{error}</ErrorText>
    </Card>
  );
}

function KeyRow({ provider, info, onSave, onRemove }: {
  provider: ProviderName;
  info?: ApiKeyInfo;
  onSave: (key: string) => Promise<void>;
  onRemove: () => Promise<void>;
}) {
  const [value, setValue] = useState("");
  return (
    <div className="flex flex-wrap items-center gap-3 py-3">
      <div className="w-44 text-sm font-medium">{PROVIDER_LABEL[provider]}</div>
      {info ? (
        <>
          <span className="flex-1 font-mono text-sm text-muted">•••• {info.last4}</span>
          <button className="btn-secondary" onClick={onRemove}>Remove</button>
        </>
      ) : (
        <form
          className="flex flex-1 gap-2"
          onSubmit={async (e) => { e.preventDefault(); await onSave(value); setValue(""); }}
        >
          <input
            className="input font-mono" type="password" placeholder="Paste API key" value={value}
            onChange={(e) => setValue(e.target.value)} autoComplete="off"
          />
          <button className="btn-secondary" disabled={!value}>Add</button>
        </form>
      )}
    </div>
  );
}

function UsageCard() {
  const [days, setDays] = useState<UsageDay[]>([]);
  const [total, setTotal] = useState<UsageDay | null>(null);
  useEffect(() => {
    api<{ days: UsageDay[]; total: UsageDay }>("/v1/me/usage").then((r) => { setDays(r.days); setTotal(r.total); });
  }, []);
  return (
    <Card title="Usage" description="Last 30 days. Cost covers checks billed to the Grammish service, not your own keys.">
      {total && (
        <div className="mb-5 grid grid-cols-2 gap-3 sm:grid-cols-4">
          <Stat label="Checks" value={compact(total.checks)} />
          <Stat label="Input tokens" value={compact(total.input_tokens)} />
          <Stat label="Output tokens" value={compact(total.output_tokens)} />
          <Stat label="Cost" value={usd(total.cost_usd)} />
        </div>
      )}
      <DailyBars days={days} />
    </Card>
  );
}
