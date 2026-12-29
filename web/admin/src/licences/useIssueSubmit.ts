// Sending the issue, and the keys it returns: they are copied to the clipboard as they arrive.
// Copying them is not audited: the issue already is, and the keys came in its answer.

import { useState, type FormEvent } from "react";
import { api } from "../shared/api";
import { copyFailure, copyText } from "../shared/components/Copy";
import { fromDateInput } from "../shared/format";
import { useFailure } from "../shared/lateFailures";
import { keysText, type Copied, type Issued } from "./IssuedKeys";
import { customerBody } from "./licenceApi";
import type { useIssueFields } from "./useIssueFields";
import type { useIssuePrice } from "./useIssuePrice";

type Handlers = { setIssued: (issued: Issued) => void; setCopied: (copied: Copied) => void; onIssued: () => void };

/** Sends the issue. The copy starts before the answer is awaited, while the press still counts as the user's. */
async function issue<Body>(body: Body, { setIssued, setCopied, onIssued }: Handlers): Promise<void> {
  const request = api<Issued>("POST", "/licences", body);
  // a failed request is shown by the error notice alone, so its copy failure is dropped
  const copying = copyText(request.then(keysText)).then(
    (): Copied => "copied",
    (failure: unknown): Copied => ({ failed: copyFailure(failure) }),
  );
  setIssued(await request);
  onIssued(); // the keys stay on screen, but a later visit starts with the panel closed
  setCopied(await copying);
}

type Options = {
  chosenProduct: string;
  fields: ReturnType<typeof useIssueFields>;
  price: ReturnType<typeof useIssuePrice>;
  onIssued: () => void;
  onMore: () => void;
};

export function useIssueSubmit({ chosenProduct, fields, price, onIssued, onMore }: Options) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const fail = useFailure(setError);
  const [issued, setIssued] = useState<Issued | null>(null);
  const [copied, setCopied] = useState<Copied>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    setCopied(null);
    try {
      // a price that doesn't parse is shown by the field itself, and nothing is sent
      if (typeof price.parsed === "string") return;
      const body = {
        product: chosenProduct,
        customer: customerBody(fields.customer),
        quantity: fields.quantity,
        expires_at: fromDateInput(fields.expiry) ?? undefined,
        internal_notes: fields.notes.trim() || undefined,
        test: fields.test || undefined,
        price: fields.test ? undefined : price.parsed,
      };
      await issue(body, { setIssued, setCopied, onIssued });
    } catch (failure) {
      fail(failure);
    } finally {
      setBusy(false);
    }
  }

  return {
    busy,
    error,
    issued,
    copied,
    submit,
    more: () => {
      setIssued(null);
      onMore();
    },
  };
}
