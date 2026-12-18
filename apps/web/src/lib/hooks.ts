"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import { api, ApiError } from "./api";

/** Fetch a resource, optionally polling. Keeps the previous data while refreshing. */
export function useApi<T>(path: string | null, opts?: { pollMs?: number }) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<ApiError | null>(null);
  const [loading, setLoading] = useState<boolean>(!!path);
  const ctrl = useRef<AbortController | null>(null);

  const load = useCallback(async () => {
    if (!path) return;
    ctrl.current?.abort();
    const c = new AbortController();
    ctrl.current = c;
    try {
      const d = await api<T>(path, { signal: c.signal });
      setData(d);
      setError(null);
    } catch (e) {
      if ((e as Error).name === "AbortError") return;
      setError(e instanceof ApiError ? e : new ApiError(0, "unknown", String(e)));
    } finally {
      if (!c.signal.aborted) setLoading(false);
    }
  }, [path]);

  useEffect(() => {
    setLoading(!!path);
    load();
    if (!opts?.pollMs || !path) return () => ctrl.current?.abort();
    const t = setInterval(() => {
      if (document.visibilityState === "visible") load();
    }, opts.pollMs);
    return () => {
      clearInterval(t);
      ctrl.current?.abort();
    };
  }, [path, opts?.pollMs, load]);

  return { data, error, loading, reload: load, setData };
}
