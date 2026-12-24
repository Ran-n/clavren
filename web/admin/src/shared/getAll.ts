// Every row of a list, page after page: the one place the dashboard walks a cursor.

import { get } from "./api";
import type { Page } from "./types";

/** The most rows a list answers at once. */
const LARGEST_PAGE = 100;

/**
 * Every row of the list at `path` (which holds its filters), page after page. Stops once more
 * than `atMost` rows came, for callers that refuse more than that anyway.
 */
export async function getAll<T>(path: string, atMost = Number.POSITIVE_INFINITY): Promise<T[]> {
  const rows: T[] = [];
  let after: string | null = null;
  do {
    const cursor: string = after ? `&after=${encodeURIComponent(after)}` : "";
    const page: Page<T> = await get(`${path}${path.includes("?") ? "&" : "?"}limit=${LARGEST_PAGE}${cursor}`);
    rows.push(...page.data);
    after = page.next_cursor;
  } while (after && rows.length <= atMost);
  return rows;
}
