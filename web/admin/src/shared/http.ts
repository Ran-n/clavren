// What both API clients (the dashboard's and the public form's) do with an answer: reach the
// server or say it couldn't, and read a refusal's JSON error, its Retry-After and its ids. Each
// client wraps the result in its own error type. Nothing here may import dashboard code: the
// public form's bundle uses it too.

/** A refusal as the server describes it, or as close as a broken answer allows. */
export type Failure = { code: string; message: string; ids: string[]; retryAfterSeconds?: number };

/** Thrown when the request never got an answer (offline, DNS, refused connection). */
export class Unreachable extends Error {}

/** `fetch`, with a network failure turned into [`Unreachable`]. */
export async function reach(url: string, init: RequestInit): Promise<Response> {
  try {
    return await fetch(url, init);
  } catch (cause) {
    throw new Unreachable("the server could not be reached", { cause });
  }
}

/** The answer's JSON, or null when it has none or isn't JSON (a proxy's HTML error page). */
export async function jsonOf<T>(response: Response): Promise<T | null> {
  return ((await response.json().catch(() => null)) as T | null) ?? null;
}

/** Seconds from a `Retry-After` header given in seconds; dates and nonsense give undefined. */
export function retryAfterOf(response: Response): number | undefined {
  const seconds = Number(response.headers.get("Retry-After"));
  return Number.isFinite(seconds) && seconds > 0 ? seconds : undefined;
}

type ErrorBody = { error?: unknown; message?: unknown; ids?: unknown };

/**
 * A refused answer's error. A body that isn't the server's JSON error (a proxy's 502 page, say)
 * still gives a code: `internal_error` from a 5xx status, `unexpected` from anything else.
 */
export async function failureOf(response: Response): Promise<Failure> {
  const body = await jsonOf<ErrorBody>(response);
  const code = typeof body?.error === "string" ? body.error : response.status >= 500 ? "internal_error" : "unexpected";
  return {
    code,
    message: typeof body?.message === "string" ? body.message : "",
    ids: Array.isArray(body?.ids) ? body.ids.filter((id): id is string => typeof id === "string") : [],
    retryAfterSeconds: retryAfterOf(response),
  };
}
