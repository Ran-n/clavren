// The purchases page's list: the state filter and the search (kept in the table's preferences, so
// they're remembered), and the rows for them.

import { useState } from "react";
import { useDebounced } from "../shared/hooks";
import { DEFAULT_PAGE_SIZE, usePagedList } from "../shared/paging";
import { useTablePreferences } from "../shared/preferences";
import { listPath, type Purchase } from "./purchaseApi";

export function usePurchases() {
  const [table, setTable] = useTablePreferences("purchases");
  const [search, setSearch] = useState(table.search ?? "");
  const q = useDebounced(search);
  const state = table.filters?.state ?? "all";
  const pageSize = table.page_size ?? DEFAULT_PAGE_SIZE;
  const paged = usePagedList<Purchase>(listPath({ state, q }), pageSize);

  function setState(value: string) {
    setTable({ filters: { ...table.filters, state: value } });
  }
  function changeSearch(value: string) {
    setSearch(value);
    setTable({ search: value || undefined });
  }

  return { table, setTable, search, changeSearch, state, setState, pageSize, paged };
}

export type PurchasesView = ReturnType<typeof usePurchases>;
