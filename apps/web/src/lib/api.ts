// Typed client for the Grammish API. The session token lives in
// localStorage; the admin panel is fully client-rendered.

export const API_URL = process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:8787";

const TOKEN_KEY = "grammish_token";

export const tokenStore = {
  get: () => (typeof window === "undefined" ? null : localStorage.getItem(TOKEN_KEY)),
  set: (t: string) => localStorage.setItem(TOKEN_KEY, t),
  clear: () => localStorage.removeItem(TOKEN_KEY),
};

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

export async function api<T = unknown>(path: string, init: { method?: string; body?: unknown } = {}): Promise<T> {
  const headers: Record<string, string> = {};
  const token = tokenStore.get();
  if (token) headers.Authorization = `Bearer ${token}`;
  if (init.body !== undefined) headers["Content-Type"] = "application/json";

  let res: Response;
  try {
    res = await fetch(`${API_URL}${path}`, {
      method: init.method ?? "GET",
      headers,
      body: init.body === undefined ? undefined : JSON.stringify(init.body),
    });
  } catch {
    throw new ApiError(0, "Cannot reach the Grammish API.");
  }
  if (res.status === 204) return undefined as T;
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new ApiError(res.status, data.error ?? `Request failed (${res.status})`);
  return data as T;
}

// --- types (mirror services/api) ---

export type Role = "user" | "admin";
export type ProviderName = "anthropic" | "openai" | "gemini";

export interface User {
  id: number;
  email: string;
  name: string;
  role: Role;
  created_at: string;
}

export type Tone = "neutral" | "formal" | "casual";

export const TONES: { id: Tone; label: string; hint: string; example: string }[] = [
  { id: "neutral", label: "Neutral", hint: "Clear and plain. Tone is flagged only when something reads as rude.", example: "Can you send the invoice today?" },
  { id: "formal", label: "Formal", hint: "Professional and courteous, for clients and managers.", example: "Could you please send the invoice today?" },
  { id: "casual", label: "Casual", hint: "Friendly and relaxed, for teammates and chats.", example: "Hey, could you send the invoice today?" },
];

export interface ProviderTestResult {
  ok: boolean;
  model: string;
  elapsed_ms: number;
  error?: string;
  detail?: string;
  suggestions?: { original: string; replacement: string }[];
}

export interface UsageDay {
  day: string;
  checks: number;
  input_tokens: number;
  output_tokens: number;
  cost_usd: number;
}

export interface AdminProvider {
  name: ProviderName;
  enabled: boolean;
  default_model: string;
  has_key: boolean;
  key_last4: string;
  key_from_env: boolean;
  input_price: number;
  output_price: number;
  updated_at: string;
}

export interface ProviderBreakdown {
  provider: ProviderName;
  model: string;
  byok: boolean;
  checks: number;
  input_tokens: number;
  output_tokens: number;
  cost_usd: number;
  avg_latency_ms: number;
}

export const PROVIDER_LABEL: Record<ProviderName, string> = {
  anthropic: "Anthropic (Claude)",
  openai: "OpenAI",
  gemini: "Google Gemini",
};

export const ALL_PROVIDERS: ProviderName[] = ["anthropic", "openai", "gemini"];

export function usd(n: number) {
  return n < 1 ? `$${n.toFixed(4)}` : `$${n.toFixed(2)}`;
}

export function compact(n: number) {
  return Intl.NumberFormat("en", { notation: "compact" }).format(n);
}
