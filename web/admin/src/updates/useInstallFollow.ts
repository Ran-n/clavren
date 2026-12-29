// Follows an update to its end: polls `GET /updates` until the server runs the new version (then
// reloads the dashboard's files) or the update stops running (the notice says why). Connection
// errors while the server restarts are expected and shown as such.

import { useCallback, useRef, useState, type RefObject } from "react";
import type { Updates } from "../shared/types";
import { INSTALL_GIVE_UP_MS, INSTALL_POLL_MS, INSTALL_SLOW_MS, INSTALL_SLOW_POLL_MS, isRestarting, wait, type Installing } from "./updatePolling";
import { rememberUpdatedTo } from "./updateStorage";

/** One answer while an update runs: "restarting" when the server is not answering yet. */
type Step = Updates | "restarting";

type Poll = {
  fetchUpdates: () => Promise<Updates>;
  onFailure: (failure: unknown) => void;
  alive: RefObject<boolean>;
  setInstalling: (installing: Installing | null) => void;
};

/** What an answer means for the update being followed: true while it still runs (keep polling). */
function judge(version: string, answer: Updates, setInstalling: (installing: Installing | null) => void): boolean {
  if (answer.running_version === version) {
    rememberUpdatedTo(version);
    window.location.reload(); // the new release's dashboard files
    return false;
  }
  if (answer.update?.state !== "running") {
    setInstalling(null); // failed: the notice shows why, with the button again
    return false;
  }
  setInstalling({ version, phase: "running" });
  return true;
}

/** One answer, or "restarting" while the server is down; null when the polling must stop. */
async function fetchStep(version: string, poll: Poll): Promise<Step | null> {
  try {
    return await poll.fetchUpdates();
  } catch (failure) {
    if (!poll.alive.current) return null;
    if (isRestarting(failure)) {
      poll.setInstalling({ version, phase: "restarting" }); // expected while the server restarts
      return "restarting";
    }
    // the server answers, but not about the update: say why instead of "restarting"
    poll.onFailure(failure);
    poll.setInstalling(null);
    return null;
  }
}

/** Asks every few seconds until the update is done or has failed, less often once it takes long. */
async function pollUntilSettled(version: string, followed: Poll): Promise<void> {
  const startedAt = Date.now();
  const lasts = (limit: number) => Date.now() - startedAt > limit;
  // once it is slow the notice goes on saying so, until the update ends
  const setInstalling = (now: Installing | null) => followed.setInstalling(now && lasts(INSTALL_SLOW_MS) ? { version, phase: "slow" } : now);
  const poll = { ...followed, setInstalling };
  while (poll.alive.current && !lasts(INSTALL_GIVE_UP_MS)) {
    await wait(lasts(INSTALL_SLOW_MS) ? INSTALL_SLOW_POLL_MS : INSTALL_POLL_MS);
    if (!poll.alive.current) return;
    const step = await fetchStep(version, poll);
    if (step === null) return;
    if (step === "restarting") continue;
    if (!poll.alive.current || !judge(version, step, poll.setInstalling)) return;
  }
}

export function useInstallFollow(fetchUpdates: () => Promise<Updates>, onFailure: (failure: unknown) => void, alive: RefObject<boolean>) {
  const [installing, setInstalling] = useState<Installing | null>(null);
  const polling = useRef(false);

  const follow = useCallback(
    async (version: string) => {
      if (polling.current) return;
      polling.current = true;
      setInstalling({ version, phase: "running" });
      try {
        await pollUntilSettled(version, { fetchUpdates, onFailure, alive, setInstalling });
      } finally {
        polling.current = false;
      }
    },
    [fetchUpdates, onFailure, alive],
  );

  return { installing, follow };
}
