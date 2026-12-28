// Approving an application, inline below its row: the licence's customer (the existing customer
// with the applicant's email, else a new one from their name and email, or anyone else picked),
// an optional expiry, notes and price (empty: an application is usually not a sale). Approving issues the licence; the applicant's application or
// status page collects the key by itself.

import type { KeyboardEvent } from "react";
import { Button } from "../shared/components/Button";
import { ErrorNotice, Notice } from "../shared/components/Notice";
import { PriceInput } from "../shared/components/PriceField";
import { CustomerPicker } from "../licences/CustomerPicker";
import type { Application } from "./applicationApi";
import { useApproveForm } from "./useApproveForm";

type Props = { application: Application; onApproved: (application: Application) => void; onCancel: () => void };

export function ApproveForm({ application, onApproved, onCancel }: Props) {
  const form = useApproveForm(application, onApproved);
  const { busy, price, priceCurrency, error } = form;

  function onKeyDown(event: KeyboardEvent<HTMLFormElement>) {
    if (event.key === "Escape" && !busy) onCancel();
  }

  return (
    <form className="approve-form" aria-label="Approve application" onSubmit={(event) => void form.submit(event)} onKeyDown={onKeyDown}>
      <CustomerPicker choice={form.customer} onChange={form.setCustomer} />
      {form.lookupFailed && form.customer.kind === "new" && (
        <Notice tone="warning">Couldn't check whether this applicant is already a customer. If they are, pick them from the list: a second customer with the same email is refused.</Notice>
      )}
      <label className="field field--narrow">
        <span className="field__label">Expires (optional)</span>
        <input type="date" value={form.expiry} onChange={(event) => form.setExpiry(event.target.value)} />
      </label>
      <label className="field">
        <span className="field__label">Notes (optional)</span>
        <input value={form.notes} maxLength={2000} onChange={(event) => form.setNotes(event.target.value)} />
      </label>
      <div className="field">
        <span className="field__label">Price per key (optional)</span>
        <PriceInput label="Price per key" amount={form.amount} currency={priceCurrency} onAmount={form.setAmount} onCurrency={form.setCurrency} />
        {typeof price === "string" && (
          <span className="inline-error" role="alert">
            {price}
          </span>
        )}
      </div>
      <p className="field__help">Approving issues one licence. The applicant collects its key from the application or their status page.</p>
      <ErrorNotice error={error} />
      <span className="button-row">
        <Button type="submit" variant="primary" size="small" busy={busy}>
          Approve and issue
        </Button>
        <Button size="small" onClick={onCancel} disabled={busy}>
          Cancel
        </Button>
      </span>
    </form>
  );
}
