// A trial's length, stored as whole minutes: how the dashboard writes it ("1 h 30 min") and reads
// what is typed back, and the split into hours and minutes the public pages word in their language.

export const MAX_TRIAL_MINUTES = 60_000;
export const TRIAL_REFUSED = "Enter a time such as 2 h or 90 min, up to 1,000 h.";

/** Hours (`1h`, `1,000 h`), minutes (`90`, `90 min`) or both, in that order. */
const TYPED = /^(?:(\d+|\d{1,3}(?:,\d{3})+)\s*h)?\s*(?:(\d+)\s*(?:min)?)?$/i;

export function splitMinutes(minutes: number): { hours: number; minutes: number } {
  return { hours: Math.floor(minutes / 60), minutes: minutes % 60 };
}

/** `90` → `1 h 30 min`. */
export function formatTrial(total: number): string {
  const { hours, minutes } = splitMinutes(total);
  const parts = [];
  if (hours > 0) parts.push(`${hours.toLocaleString("en-GB")} h`);
  if (minutes > 0) parts.push(`${minutes} min`);
  return parts.join(" ");
}

/** The minutes typed, `null` for no trial (nothing typed), `undefined` when the text isn't a
 * time from 1 minute to 1,000 hours. */
export function parseTrial(text: string): number | null | undefined {
  const trimmed = text.trim();
  if (trimmed === "") return null;
  const match = TYPED.exec(trimmed);
  if (!match) return undefined;
  const total = Number(match[1]?.replaceAll(",", "") ?? 0) * 60 + Number(match[2] ?? 0);
  return total >= 1 && total <= MAX_TRIAL_MINUTES ? total : undefined;
}
