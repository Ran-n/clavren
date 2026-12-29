// The issue form's own fields: the customer, how many, the expiry, notes and whether they are test
// licences. All but the Test tick are remembered with the preferences until the keys are issued:
// how many once it is valid, the customer by ID only, notes unless they hold a key.

import { useState } from "react";
import { looksLikeKey } from "../shared/keys";
import type { IssueDraft } from "../shared/preferenceTypes";
import { MAX_BATCH } from "./licenceApi";
import type { CustomerChoice } from "./CustomerPicker";
import { useRememberedCustomer } from "./useRememberedCustomer";

/** Today as a date input's value (`YYYY-MM-DD`), in the browser's time zone. */
function today(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
}

/** A remembered expiry that has passed is dropped: it would issue keys that are already expired. */
const stillAhead = (date: string | undefined) => (date && date >= today() ? date : "");

const holdsKey = (text: string) => looksLikeKey(text) || text.split(/\s+/).some(looksLikeKey);

export function useIssueFields(draft: IssueDraft, onDraft: (change: Partial<IssueDraft>) => void) {
  const [customer, setCustomer] = useState<CustomerChoice>({ kind: "new", name: "", email: "" });
  const [quantity, setQuantity] = useState(draft.quantity ?? 1);
  const [expiry, setExpiry] = useState(stillAhead(draft.expires_at));
  const [notes, setNotes] = useState(draft.notes ?? "");
  const [test, setTest] = useState(false);
  const remembered = useRememberedCustomer(draft.customer, setCustomer);
  const noCustomer = customer.kind === "new" && customer.name === "" && customer.email === "";

  function changeQuantity(value: number) {
    setQuantity(value);
    // only a count the server accepts is remembered
    if (Number.isInteger(value) && value >= 1 && value <= MAX_BATCH) onDraft({ quantity: value });
  }
  function changeExpiry(value: string) {
    setExpiry(value);
    onDraft({ expires_at: value || undefined });
  }
  function changeCustomer(choice: CustomerChoice) {
    setCustomer(choice);
    onDraft({ customer: choice.kind === "existing" ? choice.customer.id : undefined });
  }
  function changeNotes(value: string) {
    setNotes(value);
    // a key typed into the notes is never saved anywhere but on the licence itself
    onDraft({ notes: value && !holdsKey(value) ? value : undefined });
  }

  return {
    customer,
    setCustomer: changeCustomer,
    /** The customer chosen last time isn't in the field: still on its way, or it couldn't be loaded. */
    missingCustomer: noCustomer && remembered !== "settled" ? remembered : null,
    quantity, changeQuantity, expiry, changeExpiry, notes, setNotes: changeNotes, test, setTest };
}
