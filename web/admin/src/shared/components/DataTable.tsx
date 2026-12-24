// A table of records: the visible columns, optional row checkboxes with "select all matching",
// an optional editable first row for creating a record, and rows that can unfold below
// themselves (an inline confirmation, say). On a phone each row becomes a card, one field per line
// (responsive.css), so nothing scrolls sideways.

import { Fragment, type ReactNode } from "react";
import type { Selection } from "../selection";
import { DataTableHead } from "./DataTableHead";
import { DataTableRow } from "./DataTableRow";

export type Column<T> = {
  key: string;
  label: string;
  render: (row: T) => ReactNode;
  /** Can be hidden from the column picker. */
  optional?: boolean;
  /** Optional, and hidden until the column picker shows it. */
  hiddenByDefault?: boolean;
  className?: string;
};

type Props<T> = {
  rows: T[];
  columns: Column<T>[];
  /** The optional columns shown; all of them when not set. */
  visible?: string[];
  rowKey: (row: T) => string;
  label: string;
  selection?: Selection;
  hasMore?: boolean;
  firstRow?: ReactNode;
  below?: (row: T) => ReactNode;
  empty: ReactNode;
  loading: boolean;
  /** Why the rows couldn't be loaded; then the table says nothing about being empty. */
  error?: unknown;
};

export function shownColumns<T>(columns: Column<T>[], visible?: string[]): Column<T>[] {
  return columns.filter((column) => !column.optional || (visible ? visible.includes(column.key) : !column.hiddenByDefault));
}

export function DataTable<T>({ rows, columns, visible, rowKey, label, selection, hasMore, firstRow, below, empty, loading, error }: Props<T>) {
  const shown = shownColumns(columns, visible);
  const span = shown.length + (selection ? 1 : 0);
  const pageIds = rows.map(rowKey);
  const pageSelected = pageIds.length > 0 && pageIds.every((id) => selection?.has(id));
  return (
    <div className="table-wrap" aria-busy={loading || undefined}>
      {selection && pageSelected && hasMore && !selection.allMatching && (
        <p className="table-note">
          Every row on this page is selected.{" "}
          <button type="button" className="link-button" onClick={selection.selectAllMatching}>
            Select all that match the filter
          </button>
        </p>
      )}
      <table className={`table ${loading ? "is-loading" : ""}`} aria-label={label}>
        <DataTableHead shown={shown} selection={selection} pageIds={pageIds} pageSelected={Boolean(pageSelected)} />
        <tbody>
          {firstRow}
          {rows.map((row) => {
            const id = rowKey(row);
            const extra = below?.(row);
            return (
              <Fragment key={id}>
                <DataTableRow row={row} id={id} shown={shown} selection={selection} />
                {extra && (
                  <tr className="table__below">
                    <td colSpan={span}>{extra}</td>
                  </tr>
                )}
              </Fragment>
            );
          })}
          {!loading && !error && rows.length === 0 && (
            <tr>
              <td colSpan={span} className="table__empty">
                {empty}
              </td>
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}
