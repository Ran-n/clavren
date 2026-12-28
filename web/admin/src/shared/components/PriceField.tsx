// Prices: an amount typed as a decimal (`19.99` or `19,99`) and a currency picked from the
// browser's list, sent as whole minor units. `PriceInput` is the pair of fields a form holds;
// `InlinePrice` edits a stored price where it is shown (Enter or leaving it saves, Escape
// cancels, an empty amount saves "No price"). The parsing and the look live here only.

import { useEffect, useId, useRef, type FocusEvent, type KeyboardEvent } from "react";
import { formatPrice, priceText } from "../format";
import { useDefaultCurrency } from "../overviewFacts";
import type { Price } from "../types";
import { useInlinePrice, type PriceDraft } from "./useInlinePrice";

const FALLBACK_CURRENCY = "EUR";

/** Every currency the browser knows, A to Z, with `selected` among them even if it doesn't. */
function currencies(selected: string): string[] {
  const known = typeof Intl.supportedValuesOf === "function" ? Intl.supportedValuesOf("currency") : [FALLBACK_CURRENCY];
  return known.includes(selected) ? known : [...known, selected].sort();
}

type InputProps = {
  label: string;
  amount: string;
  currency: string;
  onAmount: (amount: string) => void;
  onCurrency: (currency: string) => void;
  /** Being saved: nothing can be changed, and the keyboard stays where it is. */
  saving?: boolean;
  disabled?: boolean;
  /** Why it is disabled, shown on hover. */
  title?: string;
  placeholder?: string;
};

/** The amount and currency fields, controlled by the form that holds them. */
export function PriceInput({ label, amount, currency, onAmount, onCurrency, saving, disabled, title, placeholder = "No price" }: InputProps) {
  return (
    <span className="price-input" title={title}>
      <input
        aria-label={label}
        className="price-input__amount"
        inputMode="decimal"
        value={amount}
        placeholder={placeholder}
        disabled={disabled}
        readOnly={saving}
        onChange={(event) => onAmount(event.target.value)}
      />
      <select aria-label={`${label} currency`} className="price-input__currency" value={currency} disabled={disabled} aria-disabled={saving || undefined} onChange={(event) => !saving && onCurrency(event.target.value)}>
        {currencies(currency).map((code) => (
          <option key={code} value={code}>
            {code}
          </option>
        ))}
      </select>
    </span>
  );
}

type InlineProps = {
  price: Price | null;
  /** Saves the new price, `null` for none. Rejects to keep the field open with the reason. */
  onSave: (price: Price | null) => Promise<void>;
  label?: string;
  /** Shown instead of an editor (a test licence has no price). */
  readOnly?: string;
};

export function InlinePrice({ price, onSave, label = "price", readOnly }: InlineProps) {
  const valueId = useId();
  const fallback = useDefaultCurrency();
  const view = useInlinePrice({ price, onSave, fallback });
  const { draft, trigger, start, cancel, commit, saving, error, setDraft } = view;

  if (readOnly !== undefined) return <span className="inline-value__placeholder" title={readOnly}>No price</span>;

  function onKeyDown(event: KeyboardEvent<HTMLSpanElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if (event.key === "Enter") {
      event.preventDefault();
      void commit();
    }
  }
  /** Leaving the pair saves; moving between the amount and the currency doesn't. */
  function onBlur(event: FocusEvent<HTMLSpanElement>) {
    if (!event.currentTarget.contains(event.relatedTarget as Node | null)) void commit();
  }

  if (draft === null) {
    return (
      <button ref={trigger} type="button" className="inline-value" onClick={start} aria-label={`Edit ${label}`} aria-describedby={valueId}>
        <span id={valueId}>{price ? formatPrice(price) : <span className="inline-value__placeholder">No price</span>}</span>
      </button>
    );
  }
  return (
    <span className="inline-editor" onKeyDown={onKeyDown} onBlur={onBlur}>
      <PriceInputFocused label={label} draft={draft} saving={saving} onChange={setDraft} />
      {saving && <span className="inline-editor__status">Saving…</span>}
      {error && (
        <span className="inline-editor__error" role="alert">
          {error}
        </span>
      )}
    </span>
  );
}

/** [`PriceInput`] with the amount focused as the editor opens. */
function PriceInputFocused({ label, draft, saving, onChange }: { label: string; draft: PriceDraft; saving: boolean; onChange: (draft: PriceDraft) => void }) {
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    ref.current?.querySelector("input")?.focus();
  }, []);
  return (
    <span ref={ref}>
      <PriceInput label={label} amount={draft.amount} currency={draft.currency} saving={saving} onAmount={(amount) => onChange({ ...draft, amount })} onCurrency={(currency) => onChange({ ...draft, currency })} />
    </span>
  );
}

export { priceText };
