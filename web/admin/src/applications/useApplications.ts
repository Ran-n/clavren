// The applications page's list: the filters (kept in the table's preferences), the rows for them,
// and the selection. A product deleted meanwhile drops out of the product filter.

import { useState } from "react";
import { useDebounced } from "../shared/hooks";
import { DEFAULT_PAGE_SIZE, usePagedList } from "../shared/paging";
import { useTablePreferences } from "../shared/preferences";
import { useSelection } from "../shared/selection";
import { useDropDeletedProducts, useProducts } from "../licences/useProducts";
import { listPath, type Application } from "./applicationApi";

const PRODUCT_FILTERS = ["product"] as const;

export function useApplications() {
  const [table, setTable] = useTablePreferences("applications");
  const [search, setSearch] = useState(table.search ?? "");
  const { products, loaded: productsLoaded, error: productsError } = useProducts();
  const q = useDebounced(search);
  const state = table.filters?.state ?? "pending";
  const product = table.filters?.product ?? "";
  const pageSize = table.page_size ?? DEFAULT_PAGE_SIZE;
  const filters = { state, product, q };
  const path = listPath(filters);
  const paged = usePagedList<Application>(path, pageSize);
  const selection = useSelection(path);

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

  return { table, setTable, search, changeSearch, state, product, pageSize, filters, products, productsError, setFilter, paged, selection };
}

export type ApplicationsView = ReturnType<typeof useApplications>;
