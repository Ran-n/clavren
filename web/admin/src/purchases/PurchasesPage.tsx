// Purchases: every key sold online, newest first, with its state, product, customer, price and the
// licences it paid for. Read only: purchases are history. A paid purchase without keys (its
// product was deleted before the payment arrived) is flagged, as it needs a refund at the payment
// provider.

import { ColumnPicker, FilterSelect, Pager, SearchBox, Toolbar } from "../shared/components/ListControls";
import { DataTable } from "../shared/components/DataTable";
import { ErrorNotice } from "../shared/components/Notice";
import { useTitle } from "../shared/hooks";
import { columns } from "./columns";
import { usePurchases } from "./usePurchases";

const STATE_OPTIONS = [
  { value: "all", label: "All" },
  { value: "pending", label: "Pending" },
  { value: "paid", label: "Paid" },
  { value: "ended", label: "Ended" },
];

export function PurchasesPage() {
  useTitle("Purchases");
  const view = usePurchases();
  const shown = columns();
  const { paged, table, setTable } = view;
  return (
    <section className="page">
      <h1>Purchases</h1>
      <p className="muted">Keys bought online through the payment provider, for products that sell online (on the Products page).</p>
      <Toolbar>
        <SearchBox label="Search by customer name or email" value={view.search} onChange={view.changeSearch} />
        <FilterSelect label="State" value={view.state} options={STATE_OPTIONS} onChange={view.setState} />
        <ColumnPicker columns={shown} visible={table.columns} onChange={(visible) => setTable({ columns: visible })} />
      </Toolbar>
      <ErrorNotice error={paged.error} item="purchase" />
      <DataTable
        label="Purchases"
        rows={paged.rows}
        columns={shown}
        visible={table.columns}
        rowKey={(purchase) => purchase.id}
        loading={paged.loading}
        error={paged.error}
        empty={view.state === "all" && !view.search ? "No purchases yet." : "No purchase matches."}
      />
      <Pager list={paged} size={{ rows: view.pageSize, onChange: (rows) => setTable({ page_size: rows }) }} />
    </section>
  );
}
