// A product's "how to get a key" text in each language of its key page, edited in place. English
// is the default, which the page also shows where a language has no text.

import { InlineText } from "../shared/components/InlineText";
import type { Product } from "../shared/types";

const LANGUAGES = [
  { field: "key_instructions", code: "EN", label: "how to get a key", placeholder: "Add how to get a key" },
  { field: "key_instructions_gl", code: "GL", label: "how to get a key in Galician", placeholder: "Add it in Galician" },
  { field: "key_instructions_es", code: "ES", label: "how to get a key in Spanish", placeholder: "Add it in Spanish" },
] as const;

export type KeyInstructionsField = (typeof LANGUAGES)[number]["field"];

export function KeyInstructions({ product, save }: { product: Product; save: (product: Product, field: KeyInstructionsField, value: string | null) => Promise<void> }) {
  return (
    <span className="key-instructions">
      {LANGUAGES.map(({ field, code, label, placeholder }) => (
        <span key={field} className="key-instructions__language">
          <span className="key-instructions__code" aria-hidden="true">{code}</span>
          <InlineText label={label} multiline value={product[field]} maxLength={2000} placeholder={placeholder} display={<span className="clamp">{product[field]}</span>} onSave={(value) => save(product, field, value)} />
        </span>
      ))}
    </span>
  );
}
