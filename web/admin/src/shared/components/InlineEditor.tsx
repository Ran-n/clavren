// The field an inline text turns into while it is edited: Enter saves (Ctrl+Enter in a multi-line
// field, where Enter is a new line), Escape cancels, and leaving the field saves.

import type { KeyboardEvent } from "react";
import type { InlineTextView } from "./useInlineText";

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

  function onKeyDown(event: KeyboardEvent<HTMLInputElement | HTMLTextAreaElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if (event.key === "Enter" && (!multiline || event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      void commit();
    }
  }

  const shared = {
    "aria-label": label,
    "aria-invalid": error ? true : undefined,
    value: draft,
    disabled: saving,
    autoFocus: true,
    maxLength,
    onKeyDown,
    onBlur: () => void commit(),
    className: "inline-input",
  };
  return (
    <span className="inline-editor">
      {multiline ? (
        <textarea {...shared} rows={6} onChange={(event) => setDraft(event.target.value)} />
      ) : (
        <input {...shared} type={type} onChange={(event) => setDraft(event.target.value)} />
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
