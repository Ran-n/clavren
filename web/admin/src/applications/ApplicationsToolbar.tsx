// The applications page's filters and column picker: search, state, product and the columns.

import { ColumnPicker, FilterSelect, SearchBox, Toolbar } from "../shared/components/ListControls";
import type { Column } from "../shared/components/DataTable";
import type { Application } from "./applicationApi";
import type { ApplicationsView } from "./useApplications";

const STATE_OPTIONS = [
  { value: "pending", label: "Waiting" },
  { value: "approved", label: "Approved" },
  { value: "rejected", label: "Rejected" },
  { value: "all", label: "All" },
];

export function ApplicationsToolbar({ view, shown }: { view: ApplicationsView; shown: Column<Application>[] }) {
  const { table, setTable, search, changeSearch, state, product, products, setFilter } = view;
  return (
    <Toolbar>
      <SearchBox label="Search by name or email" value={search} onChange={changeSearch} />
      <FilterSelect label="State" value={state} options={STATE_OPTIONS} onChange={(value) => setFilter("state", value)} />
      <FilterSelect
        label="Product"
        value={product}
        onChange={(value) => setFilter("product", value)}
        options={[{ value: "", label: "Any product" }, ...products.map((option) => ({ value: option.id, label: option.name }))]}
      />
      <ColumnPicker columns={shown} visible={table.columns} onChange={(visible) => setTable({ columns: visible })} />
    </Toolbar>
  );
}
