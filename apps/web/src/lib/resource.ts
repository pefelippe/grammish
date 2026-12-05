// A tiny promise cache for `use()`: the same key returns the same promise,
// so a component can suspend on data without fetching in an effect.
// Promises here never reject; they resolve to a Loaded value.

export type Loaded<T> = { ok: true; value: T } | { ok: false; error: string };

const cache = new Map<string, Promise<Loaded<unknown>>>();

export function resource<T>(key: string, load: () => Promise<T>): Promise<Loaded<T>> {
  let p = cache.get(key) as Promise<Loaded<T>> | undefined;
  if (!p) {
    p = load().then(
      (value) => ({ ok: true as const, value }),
      (e: unknown) => ({ ok: false as const, error: e instanceof Error ? e.message : String(e) }),
    );
    cache.set(key, p);
  }
  return p;
}

/** Drops a cached value, so the next read fetches it again. */
export function invalidate(key: string) {
  cache.delete(key);
}
