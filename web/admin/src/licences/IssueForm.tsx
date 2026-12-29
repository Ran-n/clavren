// The issue form: product, customer (an existing one, a new one typed in place, or none), how many,
// optional expiry and notes, the price per key (the product's, changeable; none for test licences),
// and whether they are test licences.

import type { ReactNode } from "react";
import { Button } from "../shared/components/Button";
import { ErrorNotice, Notice } from "../shared/components/Notice";
import { PriceInput } from "../shared/components/PriceField";
import { CustomerPicker } from "./CustomerPicker";
import { MAX_BATCH } from "./licenceApi";
import type { IssueFormView } from "./useIssueForm";

function PriceFieldRow({ form }: { form: IssueFormView }) {
  const { test, price } = form;
  return (
    <div className="field">
      <span className="field__label">Price per key (optional)</span>
      <PriceInput
        label="Price per key"
        amount={test ? "" : price.shown.amount}
        currency={price.shown.currency}
        disabled={test}
        title={test ? "Test licences aren't sold" : undefined}
        onAmount={price.setAmount}
        onCurrency={price.setCurrency}
      />
      {typeof price.parsed === "string" && (
        <span className="inline-error" role="alert">
          {price.parsed}
        </span>
      )}
    </div>
  );
}

export function IssueForm({ form, onClose }: { form: IssueFormView; onClose: () => void }): ReactNode {
  const { active, chosenProduct, productsError, productsLoaded, busy, error } = form;
  return (
    <form className="issue-form" onSubmit={(event) => void form.submit(event)}>
      <h2>Issue licences</h2>
      <label className="field">
        <span className="field__label">Product</span>
        <select value={chosenProduct} onChange={(event) => form.chooseProduct(event.target.value)} required>
          {active.length === 0 && (
            <option value="">
              {productsError ? "The products couldn't be loaded" : productsLoaded ? "No active product: add one on the Products page" : "Loading products…"}
            </option>
          )}
          {active.map((option) => (
            <option key={option.id} value={option.id}>
              {option.name}
            </option>
          ))}
        </select>
      </label>
      <CustomerPicker choice={form.customer} onChange={form.setCustomer} />
      {form.missingCustomer === "failed" && (
        <Notice tone="warning">Couldn't load the customer you chose last time. Pick them again, or the licences will be for nobody.</Notice>
      )}
      <label className="field field--narrow">
        <span className="field__label">How many</span>
        <input type="number" min={1} max={MAX_BATCH} value={form.quantity} onChange={(event) => form.changeQuantity(Number(event.target.value))} required />
      </label>
      <label className="field field--narrow">
        <span className="field__label">Expires (optional)</span>
        <input type="date" value={form.expiry} onChange={(event) => form.changeExpiry(event.target.value)} />
      </label>
      <label className="field">
        <span className="field__label">Notes (optional)</span>
        <input value={form.notes} maxLength={2000} onChange={(event) => form.setNotes(event.target.value)} />
      </label>
      <PriceFieldRow form={form} />
      <label className="field field--tick">
        <input type="checkbox" checked={form.test} onChange={(event) => form.setTest(event.target.checked)} />
        <span>Test licences: they work on any number of computers, and the Overview leaves them out</span>
      </label>
      <ErrorNotice error={error} />
      <div className="button-row">
        <Button type="submit" variant="primary" busy={busy} disabledReason={!chosenProduct ? "Add an active product first" : form.missingCustomer === "loading" ? "Loading the customer you chose last time" : null}>
          Issue
        </Button>
        <Button variant="quiet" onClick={onClose} disabled={busy}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
