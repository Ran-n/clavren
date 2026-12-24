// The Issue panel's remembered customer, loaded by ID when the panel opens. One deleted since is
// simply not there: the field starts empty.

import { useEffect } from "react";
import { ApiError, get } from "../shared/api";
import type { Customer } from "../shared/types";
import { warnOnce } from "../shared/warnOnce";
import type { CustomerChoice } from "./CustomerPicker";

export function useRememberedCustomer(id: string | undefined, choose: (choice: CustomerChoice) => void) {
  useEffect(() => {
    if (!id) return;
    let current = true;
    get<Customer>(`/customers/${encodeURIComponent(id)}`).then(
      (customer) => {
        if (current) choose({ kind: "existing", customer });
      },
      (error: unknown) => {
        if (error instanceof ApiError && error.code === "not_found") return;
        warnOnce("remembered-customer", "The Issue panel's remembered customer couldn't be loaded", error);
      },
    );
    return () => {
      current = false;
    };
    // only the customer remembered when the panel opened: a later pick isn't loaded again
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
}
