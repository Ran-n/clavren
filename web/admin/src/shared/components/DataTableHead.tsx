// The header row of a DataTable: the "select every row on this page" box when rows are selectable,
// then the shown columns' labels.

import type { Selection } from "../selection";
import type { Column } from "./DataTable";

type Props<T> = {
  shown: Column<T>[];
  selection?: Selection;
  pageIds: string[];
  pageSelected: boolean;
};

export function DataTableHead<T>({ shown, selection, pageIds, pageSelected }: Props<T>) {
  return (
    <thead>
      <tr>
        {selection && (
          <th className="table__check">
            <input
              type="checkbox"
              aria-label="Select every row on this page"
              checked={pageSelected}
              onChange={(event) => selection.setPage(pageIds, event.target.checked)}
            />
          </th>
        )}
        {shown.map((column) => (
          <th key={column.key} scope="col" className={column.className}>
            {column.label}
          </th>
        ))}
      </tr>
    </thead>
  );
}
