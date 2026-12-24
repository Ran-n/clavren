// A purchase's secret, kept in this browser between paying and coming back. The payment provider
// sends the buyer back to `/buy/status?purchase=<id>`, an address without the secret, so the
// secret never reaches the provider; the page finds it here by the purchase's ID.

const PREFIX = "clavren.purchase.";

/** Keeps `secret` for `purchase`; `false` when the browser refuses to store it (private modes). */
export function keepSecret(purchase: string, secret: string): boolean {
  try {
    window.localStorage.setItem(`${PREFIX}${purchase}`, secret);
    return true;
  } catch (failure) {
    console.warn("the purchase's secret couldn't be kept in this browser", failure);
    return false;
  }
}

/** The secret kept for `purchase`, or `null`. */
export function keptSecret(purchase: string): string | null {
  try {
    return window.localStorage.getItem(`${PREFIX}${purchase}`);
  } catch (failure) {
    console.warn("this browser's storage couldn't be read", failure);
    return null;
  }
}
