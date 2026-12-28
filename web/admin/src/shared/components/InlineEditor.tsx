// The field an inline text turns into while it is edited: Enter saves (Ctrl+Enter in a multi-line
// field, where Enter is a new line), Escape cancels, and leaving the field saves.
// A date typed halfway is refused: the browser gives it as empty, which would clear the value.

import { useRef, type KeyboardEvent } from "react";
import type { InlineTextView } from "./useInlineText";

const UNFINISHED = "Enter a whole date, or clear the field.";

type Props = {
  view: InlineTextView;
  draft: string;
  label: string;
  multiline?: boolean;
  type: "text" | "email" | "date";
  maxLength?: number;
};

export function InlineEditor({ view, draft, label, multiline, type, maxLength }: Props) {
  const { saving, error, setDraft, cancel, commit } = view;
  const input = useRef<HTMLInputElement>(null);
  const save = () => void commit(input.current?.validity.badInput ? UNFINISHED : null);

  function onKeyDown(event: KeyboardEvent<HTMLInputElement | HTMLTextAreaElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if (event.key === "Enter" && (!multiline || event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      save();
    }
  }

  const shared = {
    "aria-label": label,
    "aria-invalid": error ? true : undefined,
    value: draft,
    readOnly: saving, // not disabled, which would take the keyboard away
    autoFocus: true,
    maxLength,
    onKeyDown,
    onBlur: save,
    className: "inline-input",
  };
  return (
    <span className="inline-editor">
      {multiline ? (
        <textarea {...shared} rows={6} onChange={(event) => setDraft(event.target.value)} />
      ) : (
        <input {...shared} ref={input} type={type} onChange={(event) => setDraft(event.target.value)} />
      )}
      {saving && <span className="inline-editor__status">Saving…</span>}
      {multiline && !saving && <span className="inline-editor__hint">Ctrl+Enter saves, Escape cancels</span>}
      {error && (
        <span className="inline-editor__error" role="alert">
          {error}
        </span>
      )}
    </span>
  );
}
