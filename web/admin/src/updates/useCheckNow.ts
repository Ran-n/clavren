// "Check now" for the updater: asks the server for a fresh check, then polls until the check's
// time changes (or gives up and says it is slow). Stops when the provider unmounts.

import { useCallback, useState, type RefObject } from "react";
import { api } from "../shared/api";
import type { Updates } from "../shared/types";
import { CHECK_GIVE_UP_MS, CHECK_POLL_MS, wait, type CheckProgress } from "./updatePolling";

/** Polls `load` until the last check's time differs from `before`; "slow" when it takes too long. */
async function pollCheck(
  before: string | null,
  load: () => Promise<Updates>,
  onFailure: (failure: unknown) => void,
  alive: RefObject<boolean>,
): Promise<CheckProgress> {
  const giveUpAt = Date.now() + CHECK_GIVE_UP_MS;
  while (alive.current && Date.now() < giveUpAt) {
    await wait(CHECK_POLL_MS);
    if (!alive.current) return "idle";
    try {
      const answer = await load();
      if ((answer.last_check?.checked_at ?? null) !== before) return "idle";
    } catch (failure) {
      onFailure(failure);
      return "idle";
    }
  }
  return alive.current ? "slow" : "idle";
}

export function useCheckNow(
  updates: Updates | null,
  load: () => Promise<Updates>,
  onFailure: (failure: unknown) => void,
  alive: RefObject<boolean>,
) {
  const [check, setCheck] = useState<CheckProgress>("idle");

  const checkNow = useCallback(async () => {
    const before = updates?.last_check?.checked_at ?? null;
    setCheck("asking"); // busy from the click on: a second click sends no second check
    try {
      await api("POST", "/updates/check");
    } catch (failure) {
      setCheck("idle");
      throw failure;
    }
    setCheck("waiting");
    const progress = await pollCheck(before, load, onFailure, alive);
    if (alive.current) setCheck(progress);
  }, [updates, load, onFailure, alive]);

  return { check, checkNow };
}
