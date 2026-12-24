// The licences page's filters: the search and hide boxes, the filter selects and the order, all
// kept in the table's preferences so they're remembered. A filter naming a deleted product drops
// out; a link from another page sets them (useLicenceLinks).

import { useEffect, useState } from "react";
import { useDebounced } from "../shared/hooks";
import { DEFAULT_PAGE_SIZE } from "../shared/paging";
import { useTablePreferences } from "../shared/preferences";
import type { LicenceFilters } from "./licenceApi";
import { useLicenceLinks } from "./useLicenceLinks";
import { useDropDeletedProducts, useProducts } from "./useProducts";

export type SetTable = ReturnType<typeof useTablePreferences>[1];

const PRODUCT_FILTERS = ["product", "not_product"] as const;

export function useLicenceFilters() {
  const [table, setTable] = useTablePreferences("licences");
  const [search, setSearch] = useState(table.search ?? "");
  const [hide, setHide] = useState(table.filters?.not_q ?? "");
  const notice = useLicenceLinks({ setTable, setSearch, setHide });
  const { products, loaded: productsLoaded, error: productsError } = useProducts();
  const settledHide = useDebounced(hide);
  const q = useDebounced(search);
  const filters: LicenceFilters = { ...table.filters, q, not_q: settledHide };
  const order = table.order ?? "newest";
  const pageSize = table.page_size ?? DEFAULT_PAGE_SIZE;

  function setFilters(changes: Record<string, string>) {
    setTable({ filters: { ...table.filters, ...changes } });
  }
  const setFilter = (name: string, value: string) => setFilters({ [name]: value });

  useEffect(() => setTable({ search: filters.q || undefined }), [filters.q, setTable]);
  useDropDeletedProducts(table.filters, PRODUCT_FILTERS, { products, loaded: productsLoaded }, setFilters);
  // The hide text is a filter like the others, saved with them once typing settles.
  useEffect(() => {
    if ((table.filters?.not_q ?? "") !== settledHide) setFilters({ not_q: settledHide });
  }, [settledHide]);

  return {
    notice,
    table,
    setTable,
    search,
    setSearch,
    hide,
    setHide,
    filters,
    order,
    pageSize,
    setFilters,
    setFilter,
    products,
    productsLoaded,
    productsError,
    shown: table.filters ?? {},
  };
}

export type LicenceFilterView = ReturnType<typeof useLicenceFilters>;
