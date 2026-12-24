// The applicant's status as the status page shows it: asked on open, asked again every two minutes
// while it is waiting, and on Check again. Only the latest question's answer is shown.

import { useCallback, useEffect, useRef, useState } from "react";
import { askStatus, type Status } from "./publicApi";

const ASK_AGAIN_MS = 2 * 60 * 1000;

export function useApplicationStatus(secret: string) {
  const [status, setStatus] = useState<Status | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  // the timer and Check again can ask at once: only the latest question's answer is shown
  const asked = useRef(0);
  const ask = useCallback(async () => {
    const asking = ++asked.current;
    setBusy(true);
    try {
      const answer = await askStatus(secret);
      if (asking !== asked.current) return;
      setStatus(answer);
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
  const waiting = status?.status === "pending";
  useEffect(() => {
    if (!waiting) return;
    const timer = window.setInterval(() => void ask(), ASK_AGAIN_MS);
    return () => window.clearInterval(timer);
  }, [waiting, ask]);

  return { status, error, busy, ask, waiting };
}
