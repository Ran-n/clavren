// The price per key of an issue: the product's, until it is typed over. A typed price belongs to the
// product it was typed for; choosing another product shows that product's own.

import { useState } from "react";
import { useDefaultCurrency } from "../shared/overviewFacts";
import { parsePrice, priceText } from "../shared/format";
import type { Product } from "../shared/types";

type ShownPrice = { product: string; amount: string; currency: string };

export function useIssuePrice(active: Product[], chosenProduct: string, test: boolean) {
  const fallbackCurrency = useDefaultCurrency();
  // the price typed for the chosen product; refilled from the product when it changes
  const [price, setPrice] = useState<ShownPrice | null>(null);
  const productPrice = active.find((option) => option.id === chosenProduct)?.price ?? null;
  const shown: ShownPrice =
    price?.product === chosenProduct ? price : { product: chosenProduct, amount: priceText(productPrice), currency: productPrice?.currency ?? fallbackCurrency };
  const parsed = test ? null : parsePrice(shown.amount, shown.currency);

  return {
    shown,
    parsed,
    setAmount: (amount: string) => setPrice({ ...shown, amount }),
    setCurrency: (currency: string) => setPrice({ ...shown, currency }),
  };
}
