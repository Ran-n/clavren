// The approve form's state: the licence's customer (the applicant's existing customer when one has
// their email), expiry, notes and price, and the submit that approves and issues the licence.

import { useEffect, useState, type Dispatch, type FormEvent, type SetStateAction } from "react";
import { api, get } from "../shared/api";
import { useDefaultCurrency } from "../shared/overviewFacts";
import { fromDateInput, parsePrice } from "../shared/format";
import { query } from "../shared/query";
import type { Customer, Page } from "../shared/types";
import type { CustomerChoice } from "../licences/CustomerPicker";
import { customerBody } from "../licences/licenceApi";
import { APPLICATION_EXPAND, type Application } from "./applicationApi";

/** The customer who already has the applicant's email, if any. */
async function existingCustomer(email: string): Promise<Customer | null> {
  const page = await get<Page<Customer>>(`/customers${query({ q: email, limit: 10 })}`);
  return page.data.find((customer) => customer.email?.toLowerCase() === email.toLowerCase()) ?? null;
}

/** The applicant's existing customer, when one has their email, becomes the choice the form opened with.
 * `true` when that couldn't be looked up. */
function useMatchingCustomer(application: Application, setCustomer: Dispatch<SetStateAction<CustomerChoice>>): boolean {
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let current = true;
    setFailed(false);
    existingCustomer(application.email).then(
      // only while the choice is still the one the form opened with: the admin may have picked meanwhile
      (found) =>
        current &&
        found &&
        setCustomer((chosen) =>
          chosen.kind === "new" && chosen.name === application.name && chosen.email === application.email ? { kind: "existing", customer: found } : chosen,
        ),
      // the form still works: it says so, and starts from a new customer
      (failure: unknown) => {
        console.warn("the applicant's existing customer couldn't be looked up", failure);
        if (current) setFailed(true);
      },
    );
    return () => {
      current = false;
    };
  }, [application.email, application.name, setCustomer]);
  return failed;
}

export function useApproveForm(application: Application, onApproved: (application: Application) => void) {
  const [customer, setCustomer] = useState<CustomerChoice>({ kind: "new", name: application.name, email: application.email });
  const lookupFailed = useMatchingCustomer(application, setCustomer);
  const [expiry, setExpiry] = useState("");
  const [notes, setNotes] = useState("");
  const fallbackCurrency = useDefaultCurrency();
  const [amount, setAmount] = useState("");
  const [currency, setCurrency] = useState<string | null>(null);
  const priceCurrency = currency ?? fallbackCurrency;
  const price = parsePrice(amount, priceCurrency);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (typeof price === "string") return;
    setBusy(true);
    setError(null);
    try {
      const body = { customer: customerBody(customer), expires_at: fromDateInput(expiry) ?? undefined, internal_notes: notes.trim() || undefined, price: price ?? undefined };
      onApproved(await api<Application>("POST", `/applications/${application.id}/approve?expand=${APPLICATION_EXPAND}`, body));
    } catch (failure) {
      setError(failure);
    } finally {
      setBusy(false);
    }
  }

  return { customer, setCustomer, lookupFailed, expiry, setExpiry, notes, setNotes, amount, setAmount, priceCurrency, setCurrency, price, busy, error, submit };
}
