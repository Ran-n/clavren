// The trial's editing state: the time typed, the save in flight, and the reason a save failed.
// A time that can't be read or is out of range is refused in place, and a trial left as it was
// saves nothing.

import { useRef, useState } from "react";
import { describe } from "../shared/errors";
import { useFocusOnClose } from "../shared/hooks";
import { useFailure } from "../shared/lateFailures";
import { formatTrial, parseTrial, TRIAL_REFUSED } from "../shared/trialTime";

type Options = {
  minutes: number | null;
  /** Saves (or asks to confirm) the new trial, `null` for none. Rejects to keep the field open with the reason. */
  onSave: (minutes: number | null) => Promise<void>;
};

export function useTrialTime({ minutes, onSave }: Options) {
  const [draft, setDraft] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fail = useFailure((failure) => setError(describe(failure)));
  const finishing = useRef(false);
  const trigger = useFocusOnClose<HTMLButtonElement>(draft !== null);

  function start() {
    setDraft(minutes === null ? "" : formatTrial(minutes));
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
    const next = parseTrial(draft);
    if (next === undefined) return setError(TRIAL_REFUSED);
    if (next === minutes) return cancel();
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
