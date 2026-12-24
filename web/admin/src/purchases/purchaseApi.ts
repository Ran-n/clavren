// Purchases as the admin API answers them, and the list's address for the current filters.

import { query } from "../shared/query";
import type { Customer, Id, Price, Product, Related } from "../shared/types";

export const PURCHASE_EXPAND = "product,customer";

export type PurchaseState = "pending" | "paid" | "ended";

export type Purchase = {
  id: Id;
  /** `null` once the product was deleted. */
  product: Related<Product> | null;
  /** Who the keys went to; `null` before payment. */
  customer: Related<Customer> | null;
  state: PurchaseState;
  quantity: number;
  unit_price: Price;
  total: Price;
  method: string;
  provider: string;
  payment_ref: string | null;
  created_at: string;
  paid_at: string | null;
  ended_at: string | null;
  keys_collected_at: string | null;
  /** What the provider refunded so far; `null` when nothing was. */
  refunded: Price | null;
  refunded_at: string | null;
  /** An open or lost dispute; `null` when none, or it was won. */
  disputed_at: string | null;
  dispute_lost_at: string | null;
  /** The licences it paid for, oldest first. */
  licences: Id[];
};

export type PurchaseFilters = { state?: string; q?: string };

/** The list's address: every state when `state` is `all`. */
export function listPath(filters: PurchaseFilters): string {
  const state = filters.state && filters.state !== "all" ? filters.state : undefined;
  return `/purchases${query({ state, q: filters.q || undefined, expand: PURCHASE_EXPAND })}`;
}
