// Reads an API key out of whatever the person pasted: a bare key, or lines
// from a .env file. Only the provider and the key leave this function.

const ENV_VARS: Record<string, string> = {
  ANTHROPIC_API_KEY: "anthropic",
  OPENAI_API_KEY: "openai",
  GEMINI_API_KEY: "gemini",
  GOOGLE_API_KEY: "gemini",
};

export interface FoundKey {
  provider: string;
  key: string;
}

/** The first provider key in `text`, or null when there is none it can place. */
export function parseKeyPaste(text: string): FoundKey | null {
  for (const line of text.split(/\r?\n/)) {
    const m = line.match(/^\s*(?:export\s+)?([A-Z_]+)\s*=\s*(.*)$/);
    const provider = m && ENV_VARS[m[1]];
    if (!provider) continue;
    const key = m[2].replace(/\s+#.*$/, "").trim().replace(/^(["'])(.*)\1$/, "$2").trim();
    if (key) return { provider, key };
  }
  const bare = text.trim();
  if (!bare || /\s/.test(bare)) return null;
  const provider = bare.startsWith("sk-ant-") ? "anthropic" : bare.startsWith("AIza") ? "gemini" : bare.startsWith("sk-") ? "openai" : "";
  return provider ? { provider, key: bare } : null;
}

/**
 * A key for `provider` when the text can't be placed by its prefix: one
 * token, no spaces, long enough to be a key. Anything else (a sentence
 * pasted by mistake) is not a key.
 */
export function plainKeyFor(provider: string, text: string): FoundKey | null {
  const key = text.trim();
  if (!provider || provider === "local" || !/^[A-Za-z0-9_\-.]{20,}$/.test(key)) return null;
  return { provider, key };
}
