// The licences list for the current filters: its rows, paged, and the selection the bulk bar acts on.

import { usePagedList } from "../shared/paging";
import { useSelection } from "../shared/selection";
import type { Licence } from "../shared/types";
import { listPath, type LicenceFilters } from "./licenceApi";

export function useLicenceList(filters: LicenceFilters, order: string, pageSize: number) {
  const path = listPath(filters, order);
  const paged = usePagedList<Licence>(path, pageSize);
  const selection = useSelection(path);
  const replace = (licence: Licence) => paged.replace(licence, (existing) => existing.id === licence.id);
  return { paged, selection, replace };
}

export type LicenceListView = ReturnType<typeof useLicenceList>;
