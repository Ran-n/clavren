// One row of a DataTable: its checkbox when rows are selectable, then a cell per shown column.

import type { Selection } from "../selection";
import type { Column } from "./DataTable";

export function DataTableRow<T>({ row, id, shown, selection }: { row: T; id: string; shown: Column<T>[]; selection?: Selection }) {
  return (
    <tr className={selection?.has(id) ? "is-selected" : undefined}>
      {selection && (
        <td className="table__check">
          <input type="checkbox" aria-label="Select this row" checked={selection.has(id)} onChange={() => selection.toggle(id)} />
        </td>
      )}
      {shown.map((column) => (
        <td key={column.key} className={column.className} data-label={column.label}>
          {column.render(row)}
        </td>
      ))}
    </tr>
  );
}
