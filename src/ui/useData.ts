import { useCallback, useEffect, useRef, useState } from "react";
import { useStore } from "../store";

/**
 * Loads data from the core and reloads it when background work finishes
 * (the store's dataVersion) or when `deps` change. Keeps the last good data
 * while reloading, so lists do not flash.
 */
export function useData<T>(load: () => Promise<T>, deps: unknown[] = []): { data: T | undefined; error: string | null; loading: boolean; reload(): void } {
  const version = useStore((s) => s.dataVersion);
  const [data, setData] = useState<T>();
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [tick, setTick] = useState(0);
  const fn = useRef(load);
  fn.current = load;
  useEffect(() => {
    let live = true;
    setLoading(true);
    fn.current()
      .then((d) => {
        if (!live) return;
        setData(d);
        setError(null);
      })
      .catch((e: Error) => live && setError(e.message))
      .finally(() => live && setLoading(false));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [version, tick, ...deps]);
  const reload = useCallback(() => setTick((x) => x + 1), []);
  return { data, error, loading, reload };
}

/** Runs an action, showing errors as a toast; returns true when it worked. */
export async function attempt(fn: () => Promise<unknown>, onError: (m: string) => void): Promise<boolean> {
  try {
    await fn();
    return true;
  } catch (e) {
    onError(e instanceof Error ? e.message : String(e));
    return false;
  }
}
