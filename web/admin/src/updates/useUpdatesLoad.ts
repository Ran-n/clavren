// The last answer to `GET /updates` and why the last request failed: the state the updater's other
// hooks read, and the one load that fills it.

import { useCallback, useRef, useState } from "react";
import { get } from "../shared/api";
import type { Updates } from "../shared/types";

export function useUpdatesLoad() {
  const [updates, setUpdates] = useState<Updates | null>(null);
  const [error, setError] = useState<unknown>(null);
  // Unmounting (signing out) ends every poll.
  const alive = useRef(true);

  const load = useCallback(async () => {
    const answer = await get<Updates>("/updates");
    if (!alive.current) return answer;
    setUpdates(answer);
    setError(null);
    return answer;
  }, []);

  const fail = useCallback((failure: unknown) => {
    if (alive.current) setError(failure);
  }, []);

  return { updates, error, setError, load, fail, alive };
}
