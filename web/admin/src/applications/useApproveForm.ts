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

/** The applicant's existing customer, when one has their email, becomes the choice the form opened with. */
function useMatchingCustomer(application: Application, setCustomer: Dispatch<SetStateAction<CustomerChoice>>): void {
  useEffect(() => {
    let current = true;
    existingCustomer(application.email).then(
      // only while the choice is still the one the form opened with: the admin may have picked meanwhile
      (found) =>
        current &&
        found &&
        setCustomer((chosen) =>
          chosen.kind === "new" && chosen.name === application.name && chosen.email === application.email ? { kind: "existing", customer: found } : chosen,
        ),
      // no match found is the default: a new customer from the application
      () => undefined,
    );
    return () => {
      current = false;
    };
  }, [application.email, application.name, setCustomer]);
}

export function useApproveForm(application: Application, onApproved: (application: Application) => void) {
  const [customer, setCustomer] = useState<CustomerChoice>({ kind: "new", name: application.name, email: application.email });
  useMatchingCustomer(application, setCustomer);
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

  return { customer, setCustomer, expiry, setExpiry, notes, setNotes, amount, setAmount, priceCurrency, setCurrency, price, busy, error, submit };
}
