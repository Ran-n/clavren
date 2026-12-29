// The computers using licences: product, licence, customer, device, versions, dates and state.
// Revoking one here ends that computer's activation: the same as resetting its licence, except
// that a test licence's other computers go on.

import { FilterSelect, Pager, SearchBox, ColumnPicker, Toolbar } from "../shared/components/ListControls";
import { ErrorNotice } from "../shared/components/Notice";
import { useTitle } from "../shared/hooks";
import { activationColumns } from "./activationColumns";
import { ActivationsTable } from "./ActivationsTable";
import { useActivations } from "./useActivations";

const KIND_OPTIONS = [
  { value: "", label: "Any licence" },
  { value: "true", label: "Test licences" },
  { value: "false", label: "Except test licences" },
];
const STATE_OPTIONS = [
  { value: "active", label: "In use" },
  { value: "revoked", label: "Ended" },
  { value: "all", label: "All" },
];

export function ActivationsPage() {
  useTitle("Activations");
  const view = useActivations();
  const { table, setTable, search, changeSearch, state, product, kind, products, setFilter, productsError, paged, pageSize } = view;
  const shown = activationColumns(view.setRevoking);

  return (
    <section className="page">
      <h1>Activations</h1>
      <Toolbar>
        <SearchBox label="Search by computer, platform or version" value={search} onChange={changeSearch} />
        <FilterSelect label="State" value={state} options={STATE_OPTIONS} onChange={(value) => setFilter("state", value)} />
        <FilterSelect
          label="Product"
          value={product}
          onChange={(value) => setFilter("product", value)}
          options={[{ value: "", label: "Any product" }, ...products.map((option) => ({ value: option.id, label: option.name }))]}
        />
        <FilterSelect label="Kind" value={kind} options={KIND_OPTIONS} onChange={(value) => setFilter("test", value)} />
        <ColumnPicker columns={shown} visible={table.columns} onChange={(visible) => setTable({ columns: visible })} />
      </Toolbar>
      <ErrorNotice error={view.error ?? productsError ?? paged.error} />
      <ActivationsTable view={view} />
      <Pager list={paged} pageSize={pageSize} onPageSize={(size) => setTable({ page_size: size })} />
    </section>
  );
}
