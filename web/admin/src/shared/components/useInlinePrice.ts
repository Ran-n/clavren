// The inline price's state: the amount and currency while they are edited, the save in flight, and
// the reason a save failed. A price that comes back unchanged is not saved again.

import { useRef, useState } from "react";
import { describe } from "../errors";
import { parsePrice, priceText } from "../format";
import { useFocusOnClose } from "../hooks";
import { useFailure } from "../lateFailures";
import type { Price } from "../types";

export type PriceDraft = { amount: string; currency: string };

type Options = {
  price: Price | null;
  /** Saves the new price, `null` for none. Rejects to keep the field open with the reason. */
  onSave: (price: Price | null) => Promise<void>;
  /** The currency a price starts in when there is none yet. */
  fallback: string;
};

export function useInlinePrice({ price, onSave, fallback }: Options) {
  const [draft, setDraft] = useState<PriceDraft | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fail = useFailure((failure) => setError(describe(failure)));
  const finishing = useRef(false);
  const trigger = useFocusOnClose<HTMLButtonElement>(draft !== null);

  function start() {
    setDraft({ amount: priceText(price), currency: price?.currency ?? fallback });
    setError(null);
    finishing.current = false;
  }
  function cancel() {
    if (saving) return;
    finishing.current = true;
    setDraft(null);
    setError(null);
  }
  async function commit() {
    if (draft === null || finishing.current) return;
    const parsed = parsePrice(draft.amount, draft.currency);
    if (typeof parsed === "string") return setError(parsed);
    if (parsed?.amount === price?.amount && parsed?.currency === price?.currency) return cancel();
    finishing.current = true;
    setSaving(true);
    try {
      await onSave(parsed);
      setDraft(null);
      setError(null);
    } catch (failure) {
      fail(failure);
      finishing.current = false;
    } finally {
      setSaving(false);
    }
  }

  return { draft, setDraft, saving, error, trigger, start, cancel, commit };
}

export type InlinePriceView = ReturnType<typeof useInlinePrice>;
