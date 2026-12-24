// A licence's customer, edited in place: "Add customer" or "Change" swaps the line for the
// customer picker with Save and Cancel (Escape cancels); "Remove customer" unlinks the licence and
// keeps the customer, who may have other licences. A picker has no one value to save on Enter or
// on leaving it (a new customer is a name and an email), so this editor saves with its button;
// picking the customer the licence already has saves nothing. `compact` is the table-row form: the customer
// and a small "Edit" link that shows on hover, on focus, and always on a phone.

import { Button } from "../shared/components/Button";
import type { Licence } from "../shared/types";
import { CustomerFieldEditor } from "./CustomerFieldEditor";
import { useCustomerField, type CustomerFieldView } from "./useCustomerField";

type Props = { licence: Licence; onChange: (licence: Licence) => void; compact?: boolean };

/** The customer's name and email as the line shows them; "No customer" when there is none. */
function CustomerLine({ view, compact }: { view: CustomerFieldView; compact?: boolean }) {
  const { customer } = view;
  if (!customer) return <span className="muted">No customer</span>;
  if (compact) {
    return (
      <span className="stacked">
        <span>{customer.name}</span>
        {customer.email && <span className="muted">{customer.email}</span>}
      </span>
    );
  }
  return (
    <span>
      {customer.name}
      {customer.email && <span className="muted"> · {customer.email}</span>}
    </span>
  );
}

export function CustomerField({ licence, onChange, compact }: Props) {
  const view = useCustomerField(licence, onChange);
  if (view.editing) return <CustomerFieldEditor view={view} />;
  return (
    <span ref={view.field} className={compact ? "customer-field customer-field--compact" : "customer-field"}>
      <CustomerLine view={view} compact={compact} />
      {compact ? (
        <button type="button" className="link-button customer-field__edit" onClick={view.start} aria-label="Edit customer">
          Edit
        </button>
      ) : (
        <Button size="small" variant="quiet" onClick={view.start}>
          {view.customer ? "Change" : "Add customer"}
        </Button>
      )}
    </span>
  );
}
