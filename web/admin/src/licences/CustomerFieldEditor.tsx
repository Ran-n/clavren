// The customer editor that replaces a licence's customer line: the picker, with Save, Cancel and
// (when there is one) Remove customer. Escape cancels, unless a save is running.

import type { KeyboardEvent } from "react";
import { Button } from "../shared/components/Button";
import { ErrorNotice } from "../shared/components/Notice";
import { CustomerPicker } from "./CustomerPicker";
import type { CustomerFieldView } from "./useCustomerField";

export function CustomerFieldEditor({ view }: { view: CustomerFieldView }) {
  const { customer, choice, setChoice, body, busy, error, save, close } = view;

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape" && !busy) close();
  }

  return (
    <div className="customer-editor" role="group" aria-label="Customer" onKeyDown={onKeyDown}>
      <CustomerPicker choice={choice} onChange={setChoice} />
      <span className="button-row">
        <Button size="small" variant="primary" busy={busy} disabledReason={body === undefined ? "Pick or type a customer" : null} onClick={() => void save(body ?? null)}>
          Save
        </Button>
        <Button size="small" onClick={close} disabled={busy}>
          Cancel
        </Button>
        {customer && (
          <Button size="small" variant="quiet" onClick={() => void save(null)} disabled={busy}>
            Remove customer
          </Button>
        )}
      </span>
      <ErrorNotice error={error} />
    </div>
  );
}
