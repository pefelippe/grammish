"use client";

import { FormEvent, Suspense, use, useState } from "react";
import {
  AdminProvider, api, compact, PROVIDER_LABEL, ProviderBreakdown, ProviderName, ProviderTestResult, UsageDay, usd,
} from "@/lib/api";
import { RequireUser } from "@/lib/auth";
import { invalidate, resource } from "@/lib/resource";
import { AppHeader, Card, DailyBars, ErrorText, Spinner, Stat } from "@/components/ui";

interface Usage {
  days: UsageDay[];
  total: UsageDay;
  by_provider: ProviderBreakdown[];
  installs: { total: number; active_7d: number; new_7d: number };
}

interface ProvidersState {
  providers: AdminProvider[];
  default_provider: ProviderName;
}

const USAGE = "admin/usage";
const PROVIDERS = "admin/providers";

export default function Admin() {
  return (
    <RequireUser>
      {(user) => (
        <>
          <AppHeader user={user} />
          <main className="mx-auto max-w-5xl space-y-6 px-6 py-8">
            <h1 className="font-display text-3xl font-semibold tracking-tight">Admin</h1>
            <Suspense fallback={<Spinner />}>
              <UsageOverview />
            </Suspense>
            <Suspense fallback={<Spinner />}>
              <ProvidersCard />
            </Suspense>
          </main>
        </>
      )}
    </RequireUser>
  );
}

function UsageOverview() {
  const res = use(resource(USAGE, () => api<Usage>("/v1/admin/usage")));
  if (!res.ok) return <ErrorText>{res.error}</ErrorText>;
  const data = res.value;
  return (
    <Card title="Usage" description="Last 30 days. Cost is estimated from the provider prices below; calls made with people's own keys cost $0.">
      <div className="mb-3 grid grid-cols-3 gap-3">
        <Stat label="Installs" value={compact(data.installs.total)} />
        <Stat label="Active, last 7 days" value={compact(data.installs.active_7d)} />
        <Stat label="New, last 7 days" value={compact(data.installs.new_7d)} />
      </div>
      <div className="mb-5 grid grid-cols-2 gap-3 sm:grid-cols-4">
        <Stat label="Checks" value={compact(data.total.checks)} />
        <Stat label="Input tokens" value={compact(data.total.input_tokens)} />
        <Stat label="Output tokens" value={compact(data.total.output_tokens)} />
        <Stat label="Estimated cost" value={usd(data.total.cost_usd)} />
      </div>
      <DailyBars days={data.days} />
      {data.by_provider.length > 0 && (
        <table className="table mt-6">
          <thead>
            <tr><th>Provider</th><th>Model</th><th>Key</th><th>Checks</th><th>Tokens in / out</th><th>Avg latency</th><th>Cost</th></tr>
          </thead>
          <tbody>
            {data.by_provider.map((b) => (
              <tr key={`${b.provider}-${b.model}-${b.byok}`}>
                <td>{PROVIDER_LABEL[b.provider] ?? b.provider}</td>
                <td className="font-mono text-xs">{b.model}</td>
                <td>{b.byok ? "Own key" : "Service"}</td>
                <td>{compact(b.checks)}</td>
                <td>{compact(b.input_tokens)} / {compact(b.output_tokens)}</td>
                <td>{Math.round(b.avg_latency_ms)} ms</td>
                <td>{usd(b.cost_usd)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Card>
  );
}

function ProvidersCard() {
  const res = use(resource(PROVIDERS, () => api<ProvidersState>("/v1/admin/providers")));
  if (!res.ok) return <ErrorText>{res.error}</ErrorText>;
  return <ProvidersEditor initial={res.value} />;
}

function ProvidersEditor({ initial }: { initial: ProvidersState }) {
  const [providers, setProviders] = useState(initial.providers);
  const [def, setDef] = useState(initial.default_provider);
  const [error, setError] = useState("");

  const apply = (r: ProvidersState) => {
    invalidate(PROVIDERS); // the cached list is stale now
    setProviders(r.providers);
    setDef(r.default_provider);
  };

  async function update(name: ProviderName, body: Record<string, unknown>) {
    setError("");
    try {
      apply(await api(`/v1/admin/providers/${name}`, { method: "PUT", body }));
    } catch (err) {
      setError((err as Error).message);
    }
  }

  async function makeDefault(name: ProviderName) {
    setError("");
    try {
      await api("/v1/admin/default-provider", { method: "PUT", body: { provider: name } });
      invalidate(PROVIDERS);
      setDef(name);
    } catch (err) {
      setError((err as Error).message);
    }
  }

  return (
    <Card title="Providers" description="Enable providers, set the default model, the service API key, and prices (USD per 1M tokens) used for cost estimates.">
      <ErrorText>{error}</ErrorText>
      <div className="space-y-4">
        {providers.map((p) => (
          // updated_at changes on every save, so the row remounts with the saved values.
          <ProviderRow key={`${p.name}-${p.updated_at}`} p={p} isDefault={p.name === def} onUpdate={(b) => update(p.name, b)} onMakeDefault={() => makeDefault(p.name)} />
        ))}
      </div>
    </Card>
  );
}

function ProviderRow({ p, isDefault, onUpdate, onMakeDefault }: {
  p: AdminProvider;
  isDefault: boolean;
  onUpdate: (body: Record<string, unknown>) => Promise<void>;
  onMakeDefault: () => void;
}) {
  const [model, setModel] = useState(p.default_model);
  const [inPrice, setInPrice] = useState(String(p.input_price));
  const [outPrice, setOutPrice] = useState(String(p.output_price));
  const [key, setKey] = useState("");
  const [testing, setTesting] = useState(false);
  const [test, setTest] = useState<ProviderTestResult | null>(null);

  async function runTest() {
    setTesting(true);
    setTest(null);
    try {
      setTest(await api<ProviderTestResult>(`/v1/admin/providers/${p.name}/test`, { method: "POST" }));
    } catch (err) {
      setTest({ ok: false, model: p.default_model, elapsed_ms: 0, error: (err as Error).message });
    } finally {
      setTesting(false);
    }
  }

  async function save(e: FormEvent) {
    e.preventDefault();
    const body: Record<string, unknown> = {
      default_model: model,
      input_price: Number(inPrice) || 0,
      output_price: Number(outPrice) || 0,
    };
    if (key) body.api_key = key;
    await onUpdate(body);
    setKey("");
  }

  const keyStatus = p.has_key ? `•••• ${p.key_last4}` : p.key_from_env ? "from server environment" : "not set";

  return (
    <div className="rounded-lg border border-line p-4">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <span className="font-medium">{PROVIDER_LABEL[p.name]}</span>
          {isDefault && <span className="rounded-full bg-brand/10 px-2 py-0.5 text-xs text-brand">default</span>}
        </div>
        <div className="flex items-center gap-2">
          <button className="btn-ghost" onClick={runTest} disabled={testing}>{testing ? "Testing…" : "Test"}</button>
          {!isDefault && p.enabled && <button className="btn-ghost" onClick={onMakeDefault}>Make default</button>}
          <label className="flex items-center gap-2 text-sm">
            <input type="checkbox" checked={p.enabled} onChange={(e) => onUpdate({ enabled: e.target.checked })} />
            Enabled
          </label>
        </div>
      </div>
      {test && (
        <div className={`mb-3 rounded-lg px-3 py-2 text-sm ${test.ok ? "bg-green-50 text-green-800" : "bg-red-50 text-red-700"}`}>
          {test.ok
            ? `Working: ${test.model} answered in ${test.elapsed_ms} ms with ${test.suggestions?.length ?? 0} suggestions (${test.suggestions?.map((s) => `${s.original} → ${s.replacement}`).join(", ")}).`
            : `Not working: ${test.error}${test.detail ? ` — ${test.detail}` : ""}`}
        </div>
      )}
      <form onSubmit={save} className="grid gap-3 sm:grid-cols-[2fr_1fr_1fr]">
        <div>
          <label className="label">Default model</label>
          <input className="input font-mono" value={model} onChange={(e) => setModel(e.target.value)} />
        </div>
        <div>
          <label className="label">Input $/1M</label>
          <input className="input" inputMode="decimal" value={inPrice} onChange={(e) => setInPrice(e.target.value)} />
        </div>
        <div>
          <label className="label">Output $/1M</label>
          <input className="input" inputMode="decimal" value={outPrice} onChange={(e) => setOutPrice(e.target.value)} />
        </div>
        <div className="sm:col-span-2">
          <label className="label">Service API key <span className="font-normal text-muted">({keyStatus})</span></label>
          <input
            className="input font-mono" type="password" autoComplete="off" value={key}
            placeholder={p.has_key ? "Paste a new key to replace it" : "Paste API key"}
            onChange={(e) => setKey(e.target.value)}
          />
        </div>
        <div className="flex items-end gap-2">
          <button className="btn flex-1">Save</button>
          {p.has_key && (
            <button type="button" className="btn-secondary" onClick={() => onUpdate({ api_key: "" })}>Remove key</button>
          )}
        </div>
      </form>
    </div>
  );
}
