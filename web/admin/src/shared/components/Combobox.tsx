// A text field with a list of choices under it that loads more as it scrolls: typing narrows the
// list (the caller fetches), ↓/↑ move the highlight, Enter picks, Escape closes, Tab moves on, and
// a click outside closes it. An optional last row offers something besides the rows (e.g. "New
// customer"). Generic: what a row is and what it shows belong to the caller.

import { ComboboxList, statusOf } from "./ComboboxList";
import { useCombobox, type ComboboxProps } from "./useCombobox";

export function Combobox<T>(props: ComboboxProps<T>) {
  const { label, placeholder, noun, text, onText, open, onOpen } = props;
  const view = useCombobox(props);
  const { id, root, active, optionId, setHighlight, onKeyDown } = view;

  return (
    <div className="combobox" ref={root}>
      <label className="field combobox__field">
        <span className="field__label">{label}</span>
        <span className="combobox__control">
          <input
            role="combobox"
            aria-expanded={open}
            aria-controls={`${id}-list`}
            aria-autocomplete="list"
            aria-activedescendant={active >= 0 ? optionId(active) : undefined}
            value={text}
            placeholder={placeholder}
            maxLength={200}
            autoComplete="off"
            onFocus={() => onOpen(true)}
            onClick={() => onOpen(true)}
            onChange={(event) => {
              onText(event.target.value);
              setHighlight(-1);
              onOpen(true);
            }}
            onKeyDown={onKeyDown}
          />
          <button
            type="button"
            className="combobox__chevron"
            tabIndex={-1}
            aria-label={open ? `Hide ${noun}` : `Show ${noun}`}
            onPointerDown={(event) => event.preventDefault()} // the field keeps the focus
            onClick={() => onOpen(!open)}
          >
            ▾
          </button>
        </span>
      </label>
      {open && <ComboboxList view={view} label={label} status={statusOf(props)} />}
    </div>
  );
}
