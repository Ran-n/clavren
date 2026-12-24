// A product's logo in its row of the products table: added, replaced or removed in place. The file
// is drawn here first, so one that a browser can't show is refused before it is sent.

import { useRef } from "react";
import { Button } from "../shared/components/Button";
import type { Product } from "../shared/types";
import { useProductLogo } from "./useProductLogo";

/** The logo as the admin API serves it; a new one has a new address. */
function logoAddress(product: Product): string {
  return `/api/admin/products/${product.id}/logo?v=${encodeURIComponent(product.updated_at)}`;
}

type Props = { product: Product; onSave: (product: Product, svg: string | null) => Promise<void> };

export function ProductPicture({ product, onSave }: Props) {
  const file = useRef<HTMLInputElement>(null);
  const { busy, error, choose, remove } = useProductLogo((svg) => onSave(product, svg));
  return (
    <span className="product-picture">
      <span className="button-row">
        {product.has_logo && <img className="product-picture__image" src={logoAddress(product)} alt={`${product.name}'s logo`} />}
        <Button size="small" variant="quiet" busy={busy} onClick={() => file.current?.click()}>
          {product.has_logo ? "Replace logo" : "Add a logo"}
        </Button>
        {product.has_logo && (
          <Button size="small" variant="quiet" disabled={busy} onClick={() => void remove()}>
            Remove logo
          </Button>
        )}
        <input
          ref={file}
          type="file"
          accept=".svg,image/svg+xml"
          hidden
          aria-label={`Logo file for ${product.name}`}
          onChange={(event) => {
            const chosen = event.target.files?.[0];
            event.target.value = ""; // so choosing the same file again counts as a change
            if (chosen) void choose(chosen);
          }}
        />
      </span>
      {error && (
        <span className="inline-error" role="alert">
          {error}
        </span>
      )}
    </span>
  );
}
