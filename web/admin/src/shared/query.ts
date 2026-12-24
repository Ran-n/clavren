// The query string for a list's filters: only the values that are set.

type QueryValue = string | number | boolean | null | undefined;

/** `?a=1&b=2` from the values that are set; an empty string when none is. */
export function query(values: Record<string, QueryValue>): string {
  const params = new URLSearchParams();
  for (const [name, value] of Object.entries(values)) {
    if (value !== undefined && value !== null && value !== "") params.set(name, String(value));
  }
  const text = params.toString();
  return text ? `?${text}` : "";
}
