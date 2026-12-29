// The updater's timing and the shapes it shares: how often to ask, when to give up, and what
// counts as the server restarting rather than failing.

import { ApiError } from "../shared/api";

/** Check now: the check runs on the server and usually takes a few seconds. */
export const CHECK_POLL_MS = 2_000;
export const CHECK_GIVE_UP_MS = 60_000;
/** An update: download, backup, install, restart. Connection errors while it restarts are normal. */
export const INSTALL_POLL_MS = 3_000;
/** Then the notice says it takes long, and the page asks less often. */
export const INSTALL_SLOW_MS = 5 * 60_000;
export const INSTALL_SLOW_POLL_MS = 15_000;
/** The server counts an update as failed after 20 minutes, so by then it has said how it went. */
export const INSTALL_GIVE_UP_MS = 21 * 60_000;

export type CheckProgress = "idle" | "asking" | "waiting" | "slow";

/** An update this page started or found running: where it is from the dashboard's point of view. */
export type Installing = { version: string; phase: "running" | "restarting" | "slow" };

/** What a server that is restarting (or the tunnel in front of it) answers: no answer, or a 5xx
 * without one of the API's own codes. Any other failure is a real one, to be shown. */
export function isRestarting(failure: unknown): boolean {
  return failure instanceof ApiError && (failure.code === "network" || failure.code === "internal_error" || failure.code === "unexpected");
}

export const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
