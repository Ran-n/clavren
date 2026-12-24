// The issue form's state: the product and its price, the fields, and sending the issue (useIssueSubmit).

import type { IssueDraft } from "../shared/preferenceTypes";
import type { Product } from "../shared/types";
import { useIssueFields } from "./useIssueFields";
import { useIssuePrice } from "./useIssuePrice";
import { useIssueProduct } from "./useIssueProduct";
import { useIssueSubmit } from "./useIssueSubmit";

export type IssueProps = {
  products: Product[];
  /** Whether `products` is the complete list. */
  productsLoaded: boolean;
  /** Why the products couldn't be loaded (the page shows it). */
  productsError: unknown;
  /** The product, quantity and expiry chosen last time (remembered with the preferences). */
  draft: IssueDraft;
  onDraft: (change: Partial<IssueDraft>) => void;
  onClose: () => void;
  onIssued: () => void;
  onMore: () => void;
};

export function useIssueForm(props: IssueProps) {
  const { draft, onDraft, onMore, onIssued, productsLoaded, productsError } = props;
  const product = useIssueProduct(props);
  const fields = useIssueFields(draft, onDraft);
  const price = useIssuePrice(product.active, product.chosenProduct, fields.test);
  const send = useIssueSubmit({ chosenProduct: product.chosenProduct, fields, price, onIssued, onMore });
  return { ...product, ...fields, price, ...send, productsLoaded, productsError };
}

export type IssueFormView = ReturnType<typeof useIssueForm>;
