// The notes above the table when a customer's licences are the only ones shown, or the only ones
// hidden, with the links that undo it.

import type { LicenceFilterView } from "./useLicenceFilters";

export function CustomerChips({ view }: { view: LicenceFilterView }) {
  const { setFilter, setFilters } = view;
  const customerFilter = view.table.filters?.customer;
  const hiddenCustomer = view.table.filters?.not_customer;
  return (
    <>
      {customerFilter && (
        <p className="filter-chip">
          Showing one customer's licences.{" "}
          <button type="button" className="link-button" onClick={() => setFilter("customer", "")}>
            Show every customer
          </button>{" "}
          <button type="button" className="link-button" onClick={() => setFilters({ customer: "", not_customer: customerFilter })}>
            Hide this customer instead
          </button>
        </p>
      )}
      {hiddenCustomer && (
        <p className="filter-chip">
          Hiding one customer's licences.{" "}
          <button type="button" className="link-button" onClick={() => setFilter("not_customer", "")}>
            Show every customer
          </button>
        </p>
      )}
    </>
  );
}
