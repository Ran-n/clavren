// The questions a product's row can ask before it acts (deactivate, delete, a lower offline limit,
// a shorter or removed trial, stop selling online), with the warning each one shows. A delete's warning says how many licences and computers it hits.

import { inUseWarning, offlineLimit, plural } from "../shared/errors";
import { formatTrial } from "../shared/trialTime";
import type { Product } from "../shared/types";

export type Usage = { licences: number; in_use: number };
export type Pending =
  | { id: string; action: "deactivate" }
  | { id: string; action: "delete"; usage: Usage }
  | { id: string; action: "offline"; days: number }
  | { id: string; action: "shorten_trial"; minutes: number }
  | { id: string; action: "stop_trial" }
  | { id: string; action: "stop_selling" }
  | null;

export const CONFIRM_LABELS = { deactivate: "Deactivate", delete: "Delete", offline: "Limit", shorten_trial: "Shorten", stop_trial: "Stop trial", stop_selling: "Stop selling" } as const;

/** The question a new trial needs: none when computers only get more time. */
export function trialQuestion(product: Product, minutes: number | null): Pending {
  if (product.trial_minutes === null) return null;
  if (minutes === null) return { id: product.id, action: "stop_trial" };
  return minutes < product.trial_minutes ? { id: product.id, action: "shorten_trial", minutes } : null;
}

function deleteMessage(product: Product, usage: Usage): string {
  const { licences, in_use } = usage;
  if (licences === 0) return `Delete ${product.name}?`;
  return `Delete ${product.name} and its ${plural(licences, "licence")}? ${inUseWarning(in_use)}The keys, the licences and their history are deleted. This can't be undone.`;
}

export function questionMessage(product: Product, pending: NonNullable<Pending>): string {
  if (pending.action === "deactivate") return `Deactivate ${product.name}? Every computer using it locks at its next check.${offlineLimit(product)} No new licences can be issued for it.`;
  if (pending.action === "stop_selling") return `Stop selling ${product.name} online? Its buy page will say it isn't available; purchases already paid keep their keys.`;
  if (pending.action === "offline") return `Limit ${product.name} to ${plural(pending.days, "day")} offline? Each computer gets the new limit at its next check online; until then it keeps the one it has.`;
  if (pending.action === "shorten_trial") return `Shorten the trial of ${product.name} to ${formatTrial(pending.minutes)}? Computers already trying it get the new limit the next time they connect; those past it must enter a key.`;
  if (pending.action === "stop_trial") return `Stop the trial of ${product.name}? Computers already trying it must enter a key the next time they connect.`;
  return deleteMessage(product, pending.usage);
}
