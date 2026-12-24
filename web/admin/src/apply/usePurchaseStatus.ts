// A purchase as its page shows it: asked on open, then while it waits for the payment every
// 5 seconds for 2 minutes (the provider usually reports within seconds), then every minute; and
// on Check again. It stops asking once paid, ended or unknown. Only the latest answer is shown.

import { useCallback, useEffect, useRef, useState } from "react";
import { askPurchase, type Purchase } from "./publicApi";

export const QUICK_MS = 5 * 1000;
export const QUICK_TIMES = 24;
export const SLOW_MS = 60 * 1000;

/** How long to wait before asking again, after `asked` questions. */
export const nextWait = (asked: number) => (asked < QUICK_TIMES ? QUICK_MS : SLOW_MS);

export function usePurchaseStatus(secret: string) {
  const [purchase, setPurchase] = useState<Purchase | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const asked = useRef(0);
  const ask = useCallback(async () => {
    const asking = ++asked.current;
    setBusy(true);
    try {
      const answer = await askPurchase(secret);
      if (asking !== asked.current) return;
      setPurchase(answer);
      setError(null);
    } catch (failure) {
      if (asking === asked.current) setError(failure);
    } finally {
      if (asking === asked.current) setBusy(false);
    }
  }, [secret]);

  useEffect(() => {
    void ask();
  }, [ask]);
  const waiting = purchase?.status === "pending";
  useEffect(() => {
    if (!waiting) return;
    let timer = 0;
    let times = 0;
    let stopped = false;
    const again = () => {
      if (stopped) return;
      timer = window.setTimeout(() => {
        times += 1;
        void ask().finally(again);
      }, nextWait(times));
    };
    again();
    return () => {
      stopped = true;
      window.clearTimeout(timer);
    };
  }, [waiting, ask]);

  return { purchase, error, busy, ask, waiting };
}
