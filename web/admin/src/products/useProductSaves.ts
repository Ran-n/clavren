// Saving one field of a product: changes to the same product go one after another, and each answer
// replaces the row on screen. A failed save is shown on the page as an error.

import { useState } from "react";
import { api } from "../shared/api";
import { inTurn } from "../shared/inTurn";
import { useFailure } from "../shared/lateFailures";
import type { Price, Product } from "../shared/types";
import type { Field } from "./columns";
import type { PagedList } from "../shared/paging";

export type ProductField = Field | "is_active" | "accepts_applications" | "sells_online" | "offline_days" | "trial_minutes" | "price";

export function useProductSaves(paged: PagedList<Product>) {
  const [error, setError] = useState<unknown>(null);
  const fail = useFailure(setError);

  async function save(product: Product, field: ProductField, value: string | boolean | number | Price | null) {
    const changed = await inTurn(product.id, () => api<Product>("PATCH", `/products/${product.id}`, { [field]: value }));
    paged.replace(changed, (existing) => existing.id === changed.id);
  }
  /** Its logo's SVG; `null` removes it. */
  async function saveLogo(product: Product, svg: string | null) {
    const path = `/products/${product.id}/logo`;
    const changed = await inTurn(product.id, () => (svg === null ? api<Product>("DELETE", path) : api<Product>("PUT", path, { svg })));
    paged.replace(changed, (existing) => existing.id === changed.id);
  }
  function setActive(product: Product, isActive: boolean) {
    setError(null);
    save(product, "is_active", isActive).catch(fail);
  }
  function setApplications(product: Product, open: boolean) {
    setError(null);
    save(product, "accepts_applications", open).catch(fail);
  }

  function startSelling(product: Product) {
    setError(null);
    save(product, "sells_online", true).catch(fail);
  }

  return { error, setError, save, saveLogo, setActive, setApplications, startSelling };
}
