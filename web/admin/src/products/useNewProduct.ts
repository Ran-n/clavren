// The new-product row above the table: open until a product is created or the row is cancelled. The
// created product's test licence key is kept on screen until dismissed (or the page is left).

import { useState } from "react";
import type { CreatedProduct } from "./NewProductRow";

export function useNewProduct(reload: () => void) {
  const [adding, setAdding] = useState(false);
  const [created, setCreated] = useState<CreatedProduct | null>(null);

  return {
    adding,
    start: () => setAdding(true),
    cancel: () => setAdding(false),
    created,
    dismiss: () => setCreated(null),
    onCreated: (product: CreatedProduct) => {
      setAdding(false);
      setCreated(product);
      reload();
    },
  };
}
