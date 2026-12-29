// The inline text's state: the draft while it is being edited, the save in flight, the reason a
// save failed, and what starting, cancelling and committing do to them.

import { useRef, useState } from "react";
import { describe } from "../errors";
import { useFocusOnClose } from "../hooks";
import { useFailure } from "../lateFailures";

type Options = {
  value: string | null;
  /** Saves the new value; `null` when the field was emptied. Rejects to keep the field open. */
  onSave: (value: string | null) => Promise<void>;
};

export function useInlineText({ value, onSave }: Options) {
  const [draft, setDraft] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fail = useFailure((failure) => setError(describe(failure)));
  const finishing = useRef(false);
  const trigger = useFocusOnClose<HTMLButtonElement>(draft !== null);

  function start() {
    setDraft(value ?? "");
    setError(null);
    finishing.current = false;
  }

  function cancel() {
    if (saving) return;
    finishing.current = true;
    setDraft(null);
    setError(null);
  }

  /** Saves the draft; `refusal` is why what the field holds can't be saved, if it can't. */
  async function commit(refusal: string | null = null) {
    if (draft === null || finishing.current) return;
    if (refusal) return setError(refusal);
    const next = draft.trim() === "" ? null : draft.trim();
    if (next === (value ?? null)) return cancel();
    finishing.current = true;
    setSaving(true);
    try {
      await onSave(next);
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

export type InlineTextView = ReturnType<typeof useInlineText>;
