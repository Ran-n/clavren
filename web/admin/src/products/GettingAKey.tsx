// How buyers get a product's key, in its row of the products table: licence applications (open or
// closed, with the key page's link to copy) and selling online (with the buy page's link to copy).
// Sell online is dimmed, with the reason, until there is a payment provider, a price above 0 and
// the product is active; Stop selling asks first (the row's question).

import { Badge } from "../shared/components/Badge";
import { Button } from "../shared/components/Button";
import { CopyButton } from "../shared/components/Copy";
import type { Product } from "../shared/types";

export type Selling = {
  /** The payment methods buyers can pay with; `null` while unknown. */
  paymentMethods: string[] | null;
  start: (product: Product) => void;
  askStop: (product: Product) => void;
};

/** The product's key page: how to get a key, and the form when it takes applications. */
function keyPageLink(product: Product): string {
  return `${window.location.origin}/apply?product=${encodeURIComponent(product.code)}`;
}

/** The product's buy page. */
function buyLink(product: Product): string {
  return `${window.location.origin}/buy?product=${encodeURIComponent(product.code)}`;
}

/** Why Sell online can't be pressed for `product`, or `null` when it can. */
export function cantSellReason(product: Product, paymentMethods: string[] | null): string | null {
  if (paymentMethods === null) return "Checking whether a payment provider is set up…";
  if (paymentMethods.length === 0) return "No payment provider is set up";
  if (!product.price || product.price.amount <= 0) return "Set a price above 0 first";
  if (!product.is_active) return "Activate the product first";
  return null;
}

function Applications({ product, onChange }: { product: Product; onChange: (open: boolean) => void }) {
  const open = product.accepts_applications;
  return (
    <span className="button-row">
      <Badge tone={open ? "good" : "neutral"}>{open ? "Open" : "Closed"}</Badge>
      <Button size="small" variant="quiet" onClick={() => onChange(!open)}>
        {open ? "Close" : "Open"}
      </Button>
      <CopyButton label="Copy key page link" text={() => Promise.resolve(keyPageLink(product))} />
    </span>
  );
}

function SellingOnline({ product, selling }: { product: Product; selling: Selling }) {
  if (product.sells_online) {
    return (
      <span className="button-row">
        <Badge tone="good">Selling</Badge>
        <Button size="small" variant="quiet" onClick={() => selling.askStop(product)}>
          Stop selling
        </Button>
        <CopyButton label="Copy buy link" text={() => Promise.resolve(buyLink(product))} />
      </span>
    );
  }
  return (
    <span className="button-row">
      <Badge tone="neutral">Not selling</Badge>
      <Button size="small" variant="quiet" disabledReason={cantSellReason(product, selling.paymentMethods)} onClick={() => selling.start(product)}>
        Sell online
      </Button>
    </span>
  );
}

type Props = { product: Product; setApplications: (product: Product, open: boolean) => void; selling: Selling };

export function GettingAKey({ product, setApplications, selling }: Props) {
  return (
    <span className="getting-a-key">
      <Applications product={product} onChange={(open) => setApplications(product, open)} />
      <SellingOnline product={product} selling={selling} />
    </span>
  );
}
