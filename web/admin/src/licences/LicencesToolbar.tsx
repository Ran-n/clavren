// The licences page's search boxes, filter selects, order and column picker.

import { LICENCE_STATE_OPTIONS } from "../shared/components/Badge";
import { ColumnPicker, FilterSelect, onlyOrExcept, SearchBox, Toolbar } from "../shared/components/ListControls";
import type { licenceColumns } from "./columns";
import type { LicenceFilterView } from "./useLicenceFilters";

const EXPIRY_OPTIONS = [
  { value: "permanent", label: "Permanent" },
  { value: "expiring", label: "Expiring within 30 days" },
  { value: "expired", label: "Expired" },
];
const ORDER_OPTIONS = [
  { value: "newest", label: "Newest first" },
  { value: "expiry", label: "Expiring soonest" },
];

const exceptLowercase = (option: { label: string }) => `Except ${option.label.toLowerCase()}`;
const STATE = onlyOrExcept("state", "Any state", LICENCE_STATE_OPTIONS.slice(1), exceptLowercase);
const EXPIRY = onlyOrExcept("expiry", "Any expiry", EXPIRY_OPTIONS, exceptLowercase);
const KIND = onlyOrExcept("test", "Any licence", [{ value: "true", label: "Test licences" }], exceptLowercase);

export function LicencesToolbar({ view, columns }: { view: LicenceFilterView; columns: ReturnType<typeof licenceColumns> }) {
  const { table, setTable, search, setSearch, hide, setHide, order, shown, products, setFilters } = view;
  const productFilter = onlyOrExcept(
    "product",
    "Any product",
    products.map((product) => ({ value: product.id, label: product.name })),
    (option) => `Except ${option.label}`,
  );
  return (
    <Toolbar>
      <SearchBox label="Search by key, customer or licence ID" value={search} onChange={setSearch} />
      <SearchBox label="Hide key, customer or licence ID" value={hide} onChange={setHide} />
      <FilterSelect label="Product" value={productFilter.read(shown)} options={productFilter.options} onChange={(value) => setFilters(productFilter.write(value))} />
      <FilterSelect label="State" value={STATE.read(shown)} options={STATE.options} onChange={(value) => setFilters(STATE.write(value))} />
      <FilterSelect label="Expiry" value={EXPIRY.read(shown)} options={EXPIRY.options} onChange={(value) => setFilters(EXPIRY.write(value))} />
      <FilterSelect label="Kind" value={KIND.read(shown)} options={KIND.options} onChange={(value) => setFilters(KIND.write(value))} />
      <FilterSelect label="Order" value={order} options={ORDER_OPTIONS} onChange={(value) => setTable({ order: value })} />
      <ColumnPicker columns={columns} visible={table.columns} onChange={(columns) => setTable({ columns })} />
    </Toolbar>
  );
}
