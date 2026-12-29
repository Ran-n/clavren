// The confirmation that opens below a product's row for its question (deactivate, delete, limit, trial,
// stop selling).

import { ConfirmStrip } from "../shared/components/ConfirmStrip";
import type { Product } from "../shared/types";
import { CONFIRM_LABELS, questionMessage, type Pending } from "./productQuestions";
import type { ProductQuestionView } from "./useProductQuestion";

export function ProductQuestionStrip({ product, pending, question }: { product: Product; pending: NonNullable<Pending>; question: ProductQuestionView }) {
  return (
    <ConfirmStrip
      key={JSON.stringify(pending)}
      message={questionMessage(product, pending)}
      confirmLabel={CONFIRM_LABELS[pending.action]}
      confirmWord={pending.action === "delete" && pending.usage.licences > 0 ? product.code : undefined}
      onConfirm={() => question.confirm(product, pending)}
      onCancel={question.cancel}
    />
  );
}
