// A value edited where it is shown: click it, edit, then Enter or leaving the field saves and
// Escape cancels. In a multi-line field Enter is a new line and Ctrl+Enter saves. A failed save
// keeps the field open with the reason under it.

import { useId, type ReactNode } from "react";
import { InlineEditor } from "./InlineEditor";
import { useInlineText } from "./useInlineText";

type Props = {
  value: string | null;
  /** Saves the new value; `null` when the field was emptied. Rejects to keep the field open. */
  onSave: (value: string | null) => Promise<void>;
  label: string;
  placeholder?: string;
  multiline?: boolean;
  type?: "text" | "email" | "date";
  display?: ReactNode;
  maxLength?: number;
};

export function InlineText({ value, onSave, label, placeholder = "Add", multiline, type = "text", display, maxLength }: Props) {
  const valueId = useId();
  const view = useInlineText({ value, onSave });
  const { draft, trigger, start } = view;

  if (draft === null) {
    return (
      <button ref={trigger} type="button" className="inline-value" onClick={start} aria-label={`Edit ${label}`} aria-describedby={valueId}>
        {/* the label names the action; the value, shown inside, is read as its description */}
        <span id={valueId}>{value ? (display ?? value) : <span className="inline-value__placeholder">{placeholder}</span>}</span>
      </button>
    );
  }
  return <InlineEditor view={view} draft={draft} label={label} multiline={multiline} type={type} maxLength={maxLength} />;
}
