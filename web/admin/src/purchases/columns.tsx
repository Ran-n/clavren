// The purchases table's columns: when it started, its state (with a warning for a paid purchase
// without keys, and what came back: refunded, partly refunded, disputed, dispute lost), the product, the customer, how many keys at what price, the keys' licences, and
// the payment provider and its reference. All but when and the state can be hidden.

import { Badge } from "../shared/components/Badge";
import type { Column } from "../shared/components/DataTable";
import { formatDateTime, formatPrice } from "../shared/format";
import { Link } from "../shared/router";
import { expanded, idOf } from "../shared/types";
import type { Purchase, PurchaseState } from "./purchaseApi";

const STATES: Record<PurchaseState, { label: string; tone: string }> = {
  pending: { label: "Pending", tone: "neutral" },
  paid: { label: "Paid", tone: "good" },
  ended: { label: "Ended", tone: "neutral" },
};

/** What happened to the money after the payment, if anything: the worst first. */
function moneyBack(purchase: Purchase): { label: string; tone: string } | null {
  if (purchase.dispute_lost_at) return { label: "Dispute lost", tone: "bad" };
  if (purchase.refunded && purchase.refunded.amount >= purchase.total.amount) return { label: "Refunded", tone: "bad" };
  if (purchase.disputed_at) return { label: "Disputed", tone: "bad" };
  if (purchase.refunded) return { label: `Partly refunded · ${formatPrice(purchase.refunded)}`, tone: "neutral" };
  return null;
}

function StateBadges({ purchase }: { purchase: Purchase }) {
  const { label, tone } = STATES[purchase.state];
  const back = moneyBack(purchase);
  return (
    <span className="button-row">
      <Badge tone={tone}>{label}</Badge>
      {purchase.state === "paid" && purchase.licences.length === 0 && <Badge tone="bad">Paid, no keys</Badge>}
      {back && <Badge tone={back.tone}>{back.label}</Badge>}
    </span>
  );
}

function Keys({ purchase }: { purchase: Purchase }) {
  if (purchase.licences.length === 0) return <span className="muted">—</span>;
  return (
    <span className="stacked">
      {purchase.licences.map((licence, index) => (
        <Link key={licence} to={`/licences/${licence}`}>
          Key {index + 1}
        </Link>
      ))}
      <span className="muted">{purchase.keys_collected_at ? `Collected ${formatDateTime(purchase.keys_collected_at)}` : "Not collected yet"}</span>
    </span>
  );
}

function Customer({ purchase }: { purchase: Purchase }) {
  const customer = expanded(purchase.customer);
  if (!customer) return <span className="muted">{purchase.customer ? "Customer" : "—"}</span>;
  return (
    <span className="stacked">
      <span>{customer.name}</span>
      {customer.email && <span className="muted">{customer.email}</span>}
    </span>
  );
}

export function columns(): Column<Purchase>[] {
  return [
    { key: "started", className: "table__nowrap", label: "Started", render: (purchase) => formatDateTime(purchase.created_at) },
    { key: "state", label: "State", render: (purchase) => <StateBadges purchase={purchase} /> },
    { key: "product", label: "Product", optional: true, render: (purchase) => expanded(purchase.product)?.name ?? <span className="muted">{idOf(purchase.product) ? "Product" : "Deleted product"}</span> },
    { key: "customer", label: "Customer", optional: true, render: (purchase) => <Customer purchase={purchase} /> },
    { key: "quantity", label: "Keys", optional: true, render: (purchase) => purchase.quantity },
    { key: "unit_price", label: "Price per key", optional: true, className: "table__nowrap", render: (purchase) => formatPrice(purchase.unit_price) },
    { key: "total", label: "Total", optional: true, className: "table__nowrap", render: (purchase) => formatPrice(purchase.total) },
    { key: "licences", label: "Licences", optional: true, render: (purchase) => <Keys purchase={purchase} /> },
    {
      key: "payment",
      label: "Payment",
      optional: true,
      render: (purchase) => (
        <span className="stacked">
          <span>{purchase.provider}</span>
          {purchase.payment_ref && <code className="muted">{purchase.payment_ref}</code>}
        </span>
      ),
    },
  ];
}
