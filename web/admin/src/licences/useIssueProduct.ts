// The product an issue is for: the one chosen, else the one remembered (while it is still active),
// else the first active product.

import { useEffect, useState } from "react";
import type { IssueDraft } from "../shared/preferenceTypes";
import type { Product } from "../shared/types";

export function useIssueProduct({
  products,
  productsLoaded,
  draft,
  onDraft,
}: {
  products: Product[];
  productsLoaded: boolean;
  draft: IssueDraft;
  onDraft: (change: Partial<IssueDraft>) => void;
}) {
  const active = products.filter((product) => product.is_active);
  const [product, setProduct] = useState("");
  // a remembered product that was deleted or deactivated since is no choice any more
  const remembered = active.some((option) => option.id === draft.product) ? draft.product : undefined;
  useEffect(() => {
    if (productsLoaded && draft.product && !remembered) onDraft({ product: undefined });
  }, [productsLoaded, draft.product, remembered, onDraft]);

  const chosenProduct = product || remembered || active[0]?.id || "";
  function chooseProduct(id: string) {
    setProduct(id);
    onDraft({ product: id });
  }
  return { active, chosenProduct, chooseProduct };
}
