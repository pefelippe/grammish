"use client";

import { FormEvent, useEffect, useState } from "react";
import {
  AdminProvider, AdminUser, api, compact, PROVIDER_LABEL, ProviderBreakdown, ProviderName, UsageDay, usd,
} from "@/lib/api";
import { useRequireUser } from "@/lib/auth";
import { AppHeader, Card, DailyBars, ErrorText, Spinner, Stat } from "@/components/ui";

export default function Admin() {
  const { user, loading } = useRequireUser({ admin: true });
  if (loading || !user) return <><AppHeader user={user} /><Spinner /></>;
  return (
    <>
      <AppHeader user={user} />
      <main className="mx-auto max-w-5xl space-y-6 px-6 py-8">
        <h1 className="text-2xl font-bold tracking-tight">Admin</h1>
        <UsageOverview />
        <ProvidersCard />
        <UsersCard currentUserId={user.id} />
      </main>
    </>
  );
}

function UsageOverview() {
  const [data, setData] = useState<{ days: UsageDay[]; total: UsageDay; by_provider: ProviderBreakdown[] } | null>(null);
  useEffect(() => { api<typeof data>("/v1/admin/usage").then(setData); }, []);
  if (!data) return null;
  return (
    <Card title="Usage" description="All users, last 30 days. Cost is estimated from the provider prices below; checks on users' own keys cost $0.">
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
                <td>{b.byok ? "User's" : "Service"}</td>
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
  const [providers, setProviders] = useState<AdminProvider[]>([]);
  const [def, setDef] = useState<ProviderName>("anthropic");
  const [error, setError] = useState("");

  const apply = (r: { providers: AdminProvider[]; default_provider: ProviderName }) => {
    setProviders(r.providers);
    setDef(r.default_provider);
  };
  useEffect(() => { api<Parameters<typeof apply>[0]>("/v1/admin/providers").then(apply); }, []);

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
          <ProviderRow key={p.name} p={p} isDefault={p.name === def} onUpdate={(b) => update(p.name, b)} onMakeDefault={() => makeDefault(p.name)} />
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

  useEffect(() => {
    setModel(p.default_model);
    setInPrice(String(p.input_price));
    setOutPrice(String(p.output_price));
  }, [p]);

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
          {!isDefault && p.enabled && <button className="btn-ghost" onClick={onMakeDefault}>Make default</button>}
          <label className="flex items-center gap-2 text-sm">
            <input type="checkbox" checked={p.enabled} onChange={(e) => onUpdate({ enabled: e.target.checked })} />
            Enabled
          </label>
        </div>
      </div>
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

function UsersCard({ currentUserId }: { currentUserId: number }) {
  const [users, setUsers] = useState<AdminUser[]>([]);
  const load = () => api<{ users: AdminUser[] }>("/v1/admin/users").then((r) => setUsers(r.users));
  useEffect(() => { load(); }, []);

  async function setRole(id: number, role: "user" | "admin") {
    await api(`/v1/admin/users/${id}/role`, { method: "PUT", body: { role } });
    await load();
  }

  return (
    <Card title="Users" description={`${users.length} accounts. Checks and cost over the last 30 days.`}>
      <div className="overflow-x-auto">
        <table className="table">
          <thead>
            <tr><th>Email</th><th>Name</th><th>Joined</th><th>Checks</th><th>Cost</th><th>Role</th></tr>
          </thead>
          <tbody>
            {users.map((u) => (
              <tr key={u.id}>
                <td>{u.email}</td>
                <td>{u.name || "—"}</td>
                <td>{new Date(u.created_at).toLocaleDateString()}</td>
                <td>{compact(u.checks_30d)}</td>
                <td>{usd(u.cost_30d)}</td>
                <td>
                  <select
                    className="rounded border border-line bg-white px-2 py-1 text-sm"
                    value={u.role} disabled={u.id === currentUserId}
                    onChange={(e) => setRole(u.id, e.target.value as "user" | "admin")}
                  >
                    <option value="user">user</option>
                    <option value="admin">admin</option>
                  </select>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </Card>
  );
}
