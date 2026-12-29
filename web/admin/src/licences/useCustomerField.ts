// The licence's customer field's state: whether it is being edited, the customer picked, and the
// saving of that choice (picking the customer the licence already has saves nothing).

import { useState } from "react";
import { useFocusOnClose } from "../shared/hooks";
import { useFailure } from "../shared/lateFailures";
import { expanded, type Licence } from "../shared/types";
import type { CustomerChoice } from "./CustomerPicker";
import { customerBody, updateLicence, type CustomerBody } from "./licenceApi";

const NOTHING_CHOSEN: CustomerChoice = { kind: "new", name: "", email: "" };

export function useCustomerField(licence: Licence, onChange: (licence: Licence) => void) {
  const customer = expanded(licence.customer);
  const [editing, setEditing] = useState(false);
  const [choice, setChoice] = useState<CustomerChoice>(NOTHING_CHOSEN);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const fail = useFailure(setError);
  const field = useFocusOnClose<HTMLSpanElement>(editing);

  function start() {
    setChoice(NOTHING_CHOSEN);
    setError(null);
    setEditing(true);
  }
  async function save(body: CustomerBody) {
    // the customer it has already (or none, when it has none): nothing to save
    if (body === (customer?.id ?? null)) return setEditing(false);
    setBusy(true);
    setError(null);
    try {
      onChange(await updateLicence(licence.id, { customer: body }));
      setEditing(false);
    } catch (failure) {
      fail(failure); // the editor stays open with what was typed
    } finally {
      setBusy(false);
    }
  }

  return {
    customer,
    editing,
    choice,
    setChoice,
    body: customerBody(choice),
    busy,
    error,
    field,
    start,
    save,
    close: () => setEditing(false),
  };
}

export type CustomerFieldView = ReturnType<typeof useCustomerField>;
