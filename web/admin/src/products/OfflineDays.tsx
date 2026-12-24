// A product's offline limit, edited where it is shown: click the badge, type a whole number of
// days, then Enter or leaving the field saves and Escape cancels, as every inline value does. A
// number outside 2 to 3,650 is refused in place and nothing is saved.

import { useId, type KeyboardEvent } from "react";
import { Badge } from "../shared/components/Badge";
import { plural } from "../shared/errors";
import { useOfflineDays } from "./useOfflineDays";

type Props = {
  days: number;
  /** Saves (or asks to confirm) the new limit. Rejects to keep the field open with the reason. */
  onSave: (days: number) => Promise<void>;
};

export function OfflineDays({ days, onSave }: Props) {
  const valueId = useId();
  const view = useOfflineDays({ days, onSave });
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
      <button ref={trigger} type="button" className="inline-value" onClick={start} aria-label="Edit days offline" aria-describedby={valueId}>
        <span id={valueId}>
          <Badge tone="neutral">{plural(days, "day")}</Badge>
        </span>
      </button>
    );
  }
  return (
    <span className="inline-editor">
      <input
        className="inline-input inline-input--days"
        aria-label="days offline"
        aria-invalid={error ? true : undefined}
        inputMode="numeric"
        value={draft}
        disabled={saving}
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
