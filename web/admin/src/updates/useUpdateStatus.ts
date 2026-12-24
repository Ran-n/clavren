// The updater's state for the dashboard: the last answer to `GET /updates`, a check on demand, and
// an update followed to its end. Polling ends when the provider unmounts (signing out).

import { useCallback, useEffect, useMemo, useState } from "react";
import { api } from "../shared/api";
import type { Updates } from "../shared/types";
import { useCheckNow } from "./useCheckNow";
import { useInstallFollow } from "./useInstallFollow";
import type { CheckProgress, Installing } from "./updatePolling";
import { takeUpdatedTo } from "./updateStorage";
import { useUpdatesLoad } from "./useUpdatesLoad";

export type UpdateStatus = {
  /** The last answer, kept when a later request fails. */
  updates: Updates | null;
  /** Why the last request failed; cleared by the next answer. */
  error: unknown;
  /** Asks again after a failure. */
  retry: () => void;
  check: CheckProgress;
  checkNow: () => Promise<void>;
  installing: Installing | null;
  install: (version: string, skipBackup: boolean) => Promise<void>;
  /** The version this server was just updated to, shown once after the reload. */
  updatedTo: string | null;
};

/** The running update, if the last answer says one is still going. */
function runningVersion(answer: Updates): string | null {
  return answer.update?.state === "running" ? answer.update.version : null;
}

export function useUpdateStatus(): UpdateStatus {
  const [updatedTo] = useState(takeUpdatedTo);
  const { updates, error, setError, load, fail, alive } = useUpdatesLoad();
  const { installing, follow } = useInstallFollow(load, fail, alive);
  const { check, checkNow } = useCheckNow(updates, load, fail, alive);

  const retry = useCallback(() => {
    setError(null);
    load().catch(fail);
  }, [load, fail, setError]);

  const install = useCallback(
    async (version: string, skipBackup: boolean) => {
      await api("POST", "/updates/install", { version, skip_backup: skipBackup });
      void follow(version);
    },
    [follow],
  );

  useEffect(() => {
    alive.current = true;
    load().then((answer) => {
      const running = runningVersion(answer);
      if (running) void follow(running);
    }, fail);
    return () => {
      alive.current = false;
    };
  }, [load, follow, fail, alive]);

  return useMemo(
    () => ({ updates, error, retry, check, checkNow, installing, install, updatedTo }),
    [updates, error, retry, check, checkNow, installing, install, updatedTo],
  );
}
