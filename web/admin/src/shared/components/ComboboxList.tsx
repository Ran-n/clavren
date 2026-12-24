// The combobox's popup: the choices, one per row, and under them the status line (loading, the
// failure with Retry, or the empty message).

import type { ReactNode } from "react";
import { describe } from "../errors";
import type { ComboboxProps, ComboboxView } from "./useCombobox";

/** The line under the choices: a failure with Retry, "Loading…", or what to say when there are no rows. */
export function statusOf<T>({ error, loading, rows, noun, onRetry, empty }: ComboboxProps<T>): ReactNode {
  if (error) {
    return (
      <>
        Couldn't load {noun}. {describe(error)}{" "}
        <button type="button" className="link-button" onClick={onRetry}>
          Retry
        </button>
      </>
    );
  }
  if (loading) return rows.length === 0 ? "Loading…" : "Loading more…";
  return rows.length === 0 ? empty : null;
}

export function ComboboxList({ view, label, status }: { view: ComboboxView; label: string; status: ReactNode }) {
  const { id, popup, choices, active, optionId, setHighlight, onScroll } = view;
  return (
    <div className="combobox__popup" ref={popup} onScroll={onScroll}>
      <ul className="combobox__list" role="listbox" id={`${id}-list`} aria-label={label}>
        {choices.map((choice, index) => (
          <li
            key={choice.key}
            id={optionId(index)}
            role="option"
            aria-selected={index === active}
            className={`combobox__option ${index === active ? "is-active" : ""}`}
            onPointerDown={(event) => event.preventDefault()}
            onPointerEnter={() => setHighlight(index)}
            onClick={choice.pick}
          >
            {choice.content}
          </li>
        ))}
      </ul>
      {status && (
        <p className="combobox__status" role="status">
          {status}
        </p>
      )}
    </div>
  );
}
