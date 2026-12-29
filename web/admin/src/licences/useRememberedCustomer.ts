// The Issue panel's remembered customer, loaded by ID when the panel opens. One deleted since is
// simply not there: the field starts empty.

import { useEffect, useState, type Dispatch, type SetStateAction } from "react";
import { ApiError, get } from "../shared/api";
import type { Customer } from "../shared/types";
import { warnOnce } from "../shared/warnOnce";
import type { CustomerChoice } from "./CustomerPicker";

/** How finding the remembered customer goes. */
export type Remembered = "loading" | "failed" | "settled";

const untouched = (choice: CustomerChoice) => choice.kind === "new" && choice.name === "" && choice.email === "";

export function useRememberedCustomer(id: string | undefined, setCustomer: Dispatch<SetStateAction<CustomerChoice>>): Remembered {
  const [state, setState] = useState<Remembered>(id ? "loading" : "settled");
  useEffect(() => {
    if (!id) return;
    let current = true;
    get<Customer>(`/customers/${encodeURIComponent(id)}`).then(
      (customer) => {
        if (!current) return;
        // the admin may have picked or typed someone else meanwhile
        setCustomer((choice) => (untouched(choice) ? { kind: "existing", customer } : choice));
        setState("settled");
      },
      (error: unknown) => {
        if (!current) return;
        const deleted = error instanceof ApiError && error.code === "not_found";
        if (!deleted) warnOnce("remembered-customer", "The Issue panel's remembered customer couldn't be loaded", error);
        setState(deleted ? "settled" : "failed");
      },
    );
    return () => {
      current = false;
    };
    // only the customer remembered when the panel opened: a later pick isn't loaded again
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  return state;
}
