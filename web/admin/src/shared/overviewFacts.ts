// Facts about the server that several pages need from the Overview: the currency prices start in
// (`CLAVREN_CURRENCY`) and the payment methods buyers can pay with. Asked once per page load and
// shared; a failed answer is asked again by the next page that needs it.

import { useEffect, useState } from "react";
import { get } from "./api";
import type { Overview } from "./types";

type Facts = { defaultCurrency: string; paymentMethods: string[] };

let facts: Promise<Facts> | null = null;

function overviewFacts(): Promise<Facts> {
  facts ??= get<Overview>("/overview").then(
    (overview) => ({ defaultCurrency: overview.default_currency, paymentMethods: overview.payment_methods }),
    (failure: unknown) => {
      facts = null; // asked again next time
      throw failure;
    },
  );
  return facts;
}

/** One fact, `fallback` until it is known or when it can't be. */
function useFact<T>(pick: (facts: Facts) => T, fallback: T): T {
  const [value, setValue] = useState(fallback);
  useEffect(() => {
    let current = true;
    overviewFacts().then(
      (known) => current && setValue(pick(known)),
      // each fact is a convenience or a reason shown on a button: without it, the fallback stands
      (failure: unknown) => console.warn("the Overview couldn't be read for its facts", failure),
    );
    return () => {
      current = false;
    };
    // `pick` is a fixed accessor per caller
  }, []);
  return value;
}

/** The server's `CLAVREN_CURRENCY`; EUR until it is known. */
export const useDefaultCurrency = (): string => useFact((known) => known.defaultCurrency, "EUR");

/** The payment methods buyers can pay with; `null` until known, empty with no provider. */
export const usePaymentMethods = (): string[] | null => useFact<string[] | null>((known) => known.paymentMethods, null);
