"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { RestoreRequiredError, type PreparedTransaction } from "@vaultkit-stellar/sdk";
import { describeError } from "./errors";
import { getInvoker } from "./sdk";
import { useWallet } from "./wallet";

export interface AsyncState<T> {
  data: T | undefined;
  error: string | null;
  loading: boolean;
  reload: () => void;
}

/** Runs `fn` when `deps` change; keeps the last data while reloading. */
export function useAsync<T>(fn: () => Promise<T>, deps: unknown[], options: { refreshMs?: number; enabled?: boolean } = {}): AsyncState<T> {
  const { refreshMs, enabled = true } = options;
  const [tick, setTick] = useState(0);
  const [result, setResult] = useState<{ key: string; data?: T; error: string | null }>({ key: "", error: null });
  const fnRef = useRef(fn);
  useEffect(() => {
    fnRef.current = fn;
  });
  // Identifies the request the current render wants; loading until a result for it arrives.
  const key = `${deps.map((d) => String(d)).join("|")}#${tick}`;

  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    fnRef
      .current()
      .then((data) => {
        if (!cancelled) setResult({ key, data, error: null });
      })
      .catch((e: unknown) => {
        if (!cancelled) setResult((r) => ({ key, data: r.data, error: describeError(e) }));
      });
    return () => {
      cancelled = true;
    };
  }, [key, enabled]);

  useEffect(() => {
    if (!refreshMs || !enabled) return;
    const id = setInterval(() => setTick((t) => t + 1), refreshMs);
    return () => clearInterval(id);
  }, [refreshMs, enabled]);

  const reload = useCallback(() => setTick((t) => t + 1), []);
  return { data: result.data, error: result.error, loading: enabled && result.key !== key, reload };
}

/** Current unix time in seconds, updated every `ms`. */
export function useNow(ms = 15_000): number {
  const [now, setNow] = useState(() => Math.floor(Date.now() / 1000));
  useEffect(() => {
    const id = setInterval(() => setNow(Math.floor(Date.now() / 1000)), ms);
    return () => clearInterval(id);
  }, [ms]);
  return now;
}

export type TxStatus =
  | { step: "idle" }
  | { step: "preparing" }
  | { step: "restoring" }
  | { step: "signing" }
  | { step: "submitting" }
  | { step: "done"; hash: string }
  | { step: "error"; message: string };

/**
 * One contract call per transaction: prepare (simulate), restore expired
 * storage if needed, sign in the wallet, submit and wait.
 */
export function useTransaction() {
  const { sign } = useWallet();
  const [status, setStatus] = useState<TxStatus>({ step: "idle" });

  const run = useCallback(
    async <T,>(prepare: () => Promise<PreparedTransaction<T> | string>): Promise<{ hash: string; result: T } | null> => {
      const invoker = getInvoker();
      try {
        setStatus({ step: "preparing" });
        let prepared: PreparedTransaction<T> | string;
        try {
          prepared = await prepare();
        } catch (e) {
          if (!(e instanceof RestoreRequiredError)) throw e;
          setStatus({ step: "restoring" });
          await invoker.submit(await sign(e.restoreXdr));
          setStatus({ step: "preparing" });
          prepared = await prepare();
        }
        setStatus({ step: "signing" });
        const signed = await sign(typeof prepared === "string" ? prepared : prepared.xdr);
        setStatus({ step: "submitting" });
        const res = await invoker.submit<T>(signed);
        setStatus({ step: "done", hash: res.hash });
        return { hash: res.hash, result: res.result };
      } catch (e) {
        setStatus({ step: "error", message: describeError(e) });
        return null;
      }
    },
    [sign],
  );

  const reset = useCallback(() => setStatus({ step: "idle" }), []);
  const busy = status.step === "preparing" || status.step === "restoring" || status.step === "signing" || status.step === "submitting";
  return { status, run, reset, busy };
}

/** Value that only updates after `ms` without changes. */
export function useDebounced<T>(value: T, ms = 400): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const id = setTimeout(() => setV(value), ms);
    return () => clearTimeout(id);
  }, [value, ms]);
  return v;
}
