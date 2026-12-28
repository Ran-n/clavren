// A purchase's secret, kept in this browser between paying and coming back, with the language the
// buyer's address chose. The payment provider sends the buyer back to
// `/buy/status?purchase=<id>`, an address with neither, so the secret never reaches the provider;
// the page finds both here by the purchase's ID.

const PREFIX = "clavren.purchase.";

/** `lang` is `null` when the browser's own language was used. */
export type Kept = { secret: string; lang: string | null };

/** Keeps `purchase`'s secret; `false` when the browser refuses to store it (private modes). */
export function keepSecret(purchase: string, value: Kept): boolean {
  try {
    window.localStorage.setItem(`${PREFIX}${purchase}`, JSON.stringify(value));
    return true;
  } catch (failure) {
    console.warn("the purchase's secret couldn't be kept in this browser", failure);
    return false;
  }
}

/** Up to 0.8.0 the secret was stored alone. It is base64url, so it never starts with a brace. */
function parse(stored: string): Kept {
  if (!stored.startsWith("{")) return { secret: stored, lang: null };
  const { secret, lang } = JSON.parse(stored) as Partial<Kept>;
  return { secret: secret ?? "", lang: lang ?? null };
}

/** What was kept for `purchase`, or `null`. */
export function kept(purchase: string): Kept | null {
  try {
    const stored = window.localStorage.getItem(`${PREFIX}${purchase}`);
    return stored === null ? null : parse(stored);
  } catch (failure) {
    console.warn("the purchase kept in this browser couldn't be read", failure);
    return null;
  }
}
