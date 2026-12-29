// The offline limit's editing state: the days typed, the save in flight, and the reason a save
// failed. Days outside the range are refused in place, and a limit left as it was saves nothing.

import { useRef, useState } from "react";
import { describe } from "../shared/errors";
import { useFocusOnClose } from "../shared/hooks";
import { useFailure } from "../shared/lateFailures";

const MIN_OFFLINE_DAYS = 2;
const MAX_OFFLINE_DAYS = 3650;
const OUT_OF_RANGE = "Enter 2 to 3,650 days.";

/** The days typed, when they are a whole number in range. */
function parseOfflineDays(text: string): number | null {
  const trimmed = text.trim();
  if (!/^\d+$/.test(trimmed)) return null;
  const days = Number(trimmed);
  return days >= MIN_OFFLINE_DAYS && days <= MAX_OFFLINE_DAYS ? days : null;
}

type Options = {
  days: number;
  /** Saves (or asks to confirm) the new limit. Rejects to keep the field open with the reason. */
  onSave: (days: number) => Promise<void>;
};

export function useOfflineDays({ days, onSave }: Options) {
  const [draft, setDraft] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fail = useFailure((failure) => setError(describe(failure)));
  const finishing = useRef(false);
  const trigger = useFocusOnClose<HTMLButtonElement>(draft !== null);

  function start() {
    setDraft(String(days));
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
    const next = parseOfflineDays(draft);
    if (next === null) return setError(OUT_OF_RANGE);
    if (next === days) return cancel();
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

export type OfflineDaysView = ReturnType<typeof useOfflineDays>;
