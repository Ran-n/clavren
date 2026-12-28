// The buy page's state: the product (its key page data, which says whether it sells online), how
// many keys, and paying, which keeps the purchase's secret in this browser and leaves for the
// payment provider's page.

import { useEffect, useState } from "react";
import { addressLocale } from "./i18n";
import { keepSecret } from "./purchaseSecrets";
import { loadKeyPage, startPurchase, type KeyPage } from "./publicApi";

export const MIN_KEYS = 1;
export const MAX_KEYS = 10;

/** `text` as a whole number of keys within 1 to 10, or `null`. */
export function keysFrom(text: string): number | null {
  if (!/^\d+$/.test(text.trim())) return null;
  const count = Number(text.trim());
  return count >= MIN_KEYS && count <= MAX_KEYS ? count : null;
}

export class StorageRefused extends Error {}

export function useBuyForm(code: string) {
  const [product, setProduct] = useState<KeyPage | null>(null);
  const [loadError, setLoadError] = useState<unknown>(null);
  const [quantity, setQuantity] = useState(String(MIN_KEYS));
  const [paying, setPaying] = useState(false);
  const [payError, setPayError] = useState<unknown>(null);

  useEffect(() => {
    loadKeyPage(code).then(setProduct, setLoadError);
  }, [code]);

  // Back from the payment provider may show this page as it was left, still paying
  useEffect(() => {
    const shown = (event: PageTransitionEvent) => event.persisted && setPaying(false);
    window.addEventListener("pageshow", shown);
    return () => window.removeEventListener("pageshow", shown);
  }, []);

  const count = keysFrom(quantity);

  function step(by: number) {
    const next = Math.min(MAX_KEYS, Math.max(MIN_KEYS, (count ?? MIN_KEYS) + by));
    setQuantity(String(next));
  }

  async function pay() {
    if (!product || count === null) return;
    setPaying(true);
    setPayError(null);
    try {
      const started = await startPurchase(product.code, count);
      if (!keepSecret(started.purchase, { secret: started.secret, lang: addressLocale() })) throw new StorageRefused();
      window.location.assign(started.checkout_url);
    } catch (failure) {
      setPayError(failure);
      setPaying(false);
    }
  }

  return { product, loadError, quantity, setQuantity, count, step, paying, payError, pay };
}

export type BuyFormView = ReturnType<typeof useBuyForm>;
