// The products list: the "Show" filter (kept in the table's preferences) and the rows it pages through.

import { query } from "../shared/query";
import { DEFAULT_PAGE_SIZE, usePagedList } from "../shared/paging";
import { useTablePreferences } from "../shared/preferences";
import type { Product } from "../shared/types";

export function useProductList() {
  const [table, setTable] = useTablePreferences("products");
  const active = table.filters?.active ?? "";
  const pageSize = table.page_size ?? DEFAULT_PAGE_SIZE;
  const paged = usePagedList<Product>(`/products${query({ active })}`, pageSize);
  return { table, setTable, active, pageSize, paged };
}
