// A link from another page (`?customer=…`) sets the licences' filters, and a deleted licence's
// page leaves `?deleted=1` for the notice; the address is then tidied up.

import { useEffect, useState } from "react";
import { navigate, useLocation } from "../shared/router";
import type { SetTable } from "./useLicenceFilters";

const LINKED_FILTERS = ["product", "customer", "not_customer", "state", "not_test"] as const;

/** The filters the address sets, by name; the ones it doesn't name are left out. */
function linkedFilters(params: URLSearchParams): Record<string, string> {
  return Object.fromEntries(LINKED_FILTERS.flatMap((name) => (params.get(name) ? [[name, params.get(name) as string]] : [])));
}

export function useLicenceLinks({ setTable, setSearch, setHide }: { setTable: SetTable; setSearch: (value: string) => void; setHide: (value: string) => void }) {
  const { search: params } = useLocation();
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    const linked = linkedFilters(params);
    const deleted = params.get("deleted") !== null;
    if (Object.keys(linked).length === 0 && !deleted) return;
    if (deleted) setNotice("Licence deleted.");
    if (Object.keys(linked).length > 0) {
      setTable({ filters: linked });
      setSearch("");
      setHide("");
    }
    navigate("/licences", { replace: true });
  }, [params, setTable]);

  return notice;
}
