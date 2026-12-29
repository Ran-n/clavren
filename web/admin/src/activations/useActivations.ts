// The activations list: the filters (kept in the table's preferences), the rows for them, and a
// computer's revoke, which asks first (the revoke is the row's own confirmation).

import { useState } from "react";
import { api } from "../shared/api";
import { useDebounced } from "../shared/hooks";
import { DEFAULT_PAGE_SIZE, usePagedList } from "../shared/paging";
import { useTablePreferences } from "../shared/preferences";
import { query } from "../shared/query";
import { useOpenQuestion } from "../shared/useOpenQuestion";
import type { Activation } from "../shared/types";
import { useDropDeletedProducts, useProducts } from "../licences/useProducts";

const EXPAND = "licence.product,licence.customer";
const PRODUCT_FILTERS = ["product"] as const;

export function useActivations() {
  const [table, setTable] = useTablePreferences("activations");
  const [search, setSearch] = useState(table.search ?? "");
  const [error, setError] = useState<unknown>(null);
  const { open: revoking, show: setRevoking, answer } = useOpenQuestion<string>(setError);
  const { products, loaded: productsLoaded, error: productsError } = useProducts();
  const q = useDebounced(search);
  const state = table.filters?.state ?? "active";
  const product = table.filters?.product ?? "";
  const kind = table.filters?.test ?? "";
  const pageSize = table.page_size ?? DEFAULT_PAGE_SIZE;
  const paged = usePagedList<Activation>(`/activations${query({ state: state === "all" ? undefined : state, product, test: kind, q, expand: EXPAND })}`, pageSize);

  function setFilter(name: string, value: string) {
    setTable({ filters: { ...table.filters, state, [name]: value } });
  }
  function changeSearch(value: string) {
    setSearch(value);
    setTable({ search: value || undefined });
  }
  useDropDeletedProducts(table.filters, PRODUCT_FILTERS, { products, loaded: productsLoaded }, (changes) =>
    setTable({ filters: { ...table.filters, state, ...changes } }),
  );
  const revoke = (id: string) =>
    answer(async () => {
      setError(null);
      await api("POST", `/activations/${id}/revoke`, {});
      paged.reload();
    });

  return { table, setTable, search, changeSearch, state, product, kind, pageSize, products, productsError, error, paged, revoking, setRevoking, setFilter, revoke };
}

export type ActivationsView = ReturnType<typeof useActivations>;
