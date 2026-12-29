// Products: edit in place, create in a new first row, activate and deactivate (with a warning:
// every computer using it locks at its next check), see their licences, delete, with their
// licences (counted by the server first; with licences, the code must be typed to confirm). A new
// product's test licence key is shown until the page is left or the notice dismissed. Licence
// applications are opened and closed per product, and so is selling online (once a payment
// provider is set up and the product has a price above 0; stopping asks first). Each product's key
// page (how to get a key, in its How to get a key text, and the form when open) has a link to
// copy, open or closed, and so does its buy page while it sells. Each product's offline limit is
// edited in place; fewer days asks first, as it locks computers sooner. So is its trial without a
// key; a shorter one or none asks first.

import { Button } from "../shared/components/Button";
import { FilterSelect, Pager, Toolbar } from "../shared/components/ListControls";
import { ErrorNotice } from "../shared/components/Notice";
import { useTitle } from "../shared/hooks";
import { TestLicenceNotice } from "./TestLicenceNotice";
import { ProductsTable } from "./ProductsTable";
import { useNewProduct } from "./useNewProduct";
import { useProductList } from "./useProductList";
import { useProductQuestion } from "./useProductQuestion";
import { useProductSaves } from "./useProductSaves";

const ACTIVE_OPTIONS = [
  { value: "", label: "Every product" },
  { value: "true", label: "Active" },
  { value: "false", label: "Inactive" },
];

export function ProductsPage() {
  useTitle("Products");
  const view = useProductList();
  const saves = useProductSaves(view.paged);
  const question = useProductQuestion({ save: saves.save, reload: view.paged.reload, setError: saves.setError });
  const newProduct = useNewProduct(view.paged.reload);

  return (
    <section className="page">
      <h1>Products</h1>
      <Button variant="primary" size="large" className="page__primary" onClick={newProduct.start} disabledReason={newProduct.adding ? "Fill in the new row first" : null}>
        New product
      </Button>
      <Toolbar>
        <FilterSelect label="Show" value={view.active} options={ACTIVE_OPTIONS} onChange={(value) => view.setTable({ filters: { active: value } })} />
      </Toolbar>
      {newProduct.created && <TestLicenceNotice product={newProduct.created} onDismiss={newProduct.dismiss} />}
      <ErrorNotice error={saves.error ?? view.paged.error} />
      <ProductsTable paged={view.paged} saves={saves} question={question} newProduct={newProduct} />
      <Pager list={view.paged} size={{ rows: view.pageSize, onChange: (rows) => view.setTable({ page_size: rows }) }} />
    </section>
  );
}
