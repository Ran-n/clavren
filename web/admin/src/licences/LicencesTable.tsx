// The licences table: the visible columns, one row per licence, and what to say when there are none.

import { DataTable } from "../shared/components/DataTable";
import type { licenceColumns } from "./columns";
import type { LicenceListView } from "./useLicenceList";
import type { LicenceFilterView } from "./useLicenceFilters";

export function LicencesTable({ view, list, columns }: { view: LicenceFilterView; list: LicenceListView; columns: ReturnType<typeof licenceColumns> }) {
  const { paged, selection } = list;
  const { table, search, hide, shown } = view;
  return (
    <DataTable
      label="Licences"
      rows={paged.rows}
      columns={columns}
      visible={table.columns}
      rowKey={(licence) => licence.id}
      selection={selection}
      hasMore={Boolean(paged.next) || paged.hasPrevious}
      loading={paged.loading}
      error={paged.error}
      empty={search || hide || Object.values(shown).some(Boolean) ? "No licence matches." : "No licences yet: issue some above."}
    />
  );
}
