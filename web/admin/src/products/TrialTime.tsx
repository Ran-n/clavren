// A product's trial without a key, edited where it is shown: click it, type a time ("2 h",
// "90 min"; nothing for no trial), then Enter or leaving the field saves and Escape cancels, as
// every inline value does. What can't be read is refused in place and nothing is saved.

import { useId, type KeyboardEvent } from "react";
import { Badge } from "../shared/components/Badge";
import { formatTrial } from "../shared/trialTime";
import { useTrialTime } from "./useTrialTime";

type Props = {
  minutes: number | null;
  /** Saves (or asks to confirm) the new trial, `null` for none. Rejects to keep the field open with the reason. */
  onSave: (minutes: number | null) => Promise<void>;
};

export function TrialTime({ minutes, onSave }: Props) {
  const valueId = useId();
  const view = useTrialTime({ minutes, onSave });
  const { draft, saving, error, trigger, start, cancel, commit, setDraft } = view;

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if (event.key === "Enter") {
      event.preventDefault();
      void commit();
    }
  }

  if (draft === null) {
    return (
      <button ref={trigger} type="button" className="inline-value" onClick={start} aria-label="Edit trial" aria-describedby={valueId}>
        <span id={valueId}>
          {minutes ? <Badge tone="neutral">{formatTrial(minutes)}</Badge> : <span className="inline-value__placeholder">No trial</span>}
        </span>
      </button>
    );
  }
  return (
    <span className="inline-editor">
      <input
        className="inline-input inline-input--trial"
        aria-label="trial time"
        aria-invalid={error ? true : undefined}
        value={draft}
        placeholder="No trial"
        readOnly={saving}
        autoFocus
        onKeyDown={onKeyDown}
        onBlur={() => void commit()}
        onChange={(event) => setDraft(event.target.value)}
      />
      {saving && <span className="inline-editor__status">Saving…</span>}
      {error && (
        <span className="inline-editor__error" role="alert">
          {error}
        </span>
      )}
    </span>
  );
}
