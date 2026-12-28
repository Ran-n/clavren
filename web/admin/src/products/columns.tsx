// The products table's columns: each field edited in place, the price, the logo and
// website its public pages show, offline days, trial, state, how
// buyers get a key (applications and selling online, with their links to copy), and the row's
// actions (licences, activate, deactivate, delete).

import { Badge } from "../shared/components/Badge";
import { Button } from "../shared/components/Button";
import type { Column } from "../shared/components/DataTable";
import { InlineText } from "../shared/components/InlineText";
import { InlinePrice } from "../shared/components/PriceField";
import { Link } from "../shared/router";
import type { Price, Product } from "../shared/types";
import { GettingAKey, type Selling } from "./GettingAKey";
import { OfflineDays } from "./OfflineDays";
import { ProductPicture } from "./ProductPicture";
import { TrialTime } from "./TrialTime";

export type Field = "code" | "name" | "description" | "message_template" | "key_instructions" | "website_url";

/** What the row's cells do. */
export type RowActions = {
  save: (product: Product, field: Field, value: string | null) => Promise<void>;
  setActive: (product: Product, active: boolean) => void;
  ask: (product: Product, action: "deactivate" | "delete") => void;
  setApplications: (product: Product, open: boolean) => void;
  setOfflineDays: (product: Product, days: number) => Promise<void>;
  setTrial: (product: Product, minutes: number | null) => Promise<void>;
  setPrice: (product: Product, price: Price | null) => Promise<void>;
  /** Saves the logo's SVG; `null` removes it. */
  setLogo: (product: Product, svg: string | null) => Promise<void>;
  selling: Selling;
  /** The product whose licences the server is counting before a delete. */
  counting: string | null;
};

export function columns({ save, setActive, ask, setApplications, setOfflineDays, setTrial, setPrice, setLogo, selling, counting }: RowActions): Column<Product>[] {
  return [
    { key: "name", label: "Name", render: (product) => <InlineText label="name" value={product.name} maxLength={200} onSave={(value) => save(product, "name", value)} /> },
    { key: "code", label: "Code", render: (product) => <InlineText label="code" value={product.code} maxLength={63} display={<code>{product.code}</code>} onSave={(value) => save(product, "code", value)} /> },
    { key: "description", label: "Description", render: (product) => <InlineText label="description" value={product.description} maxLength={2000} placeholder="Add a description" onSave={(value) => save(product, "description", value)} /> },
    {
      key: "template",
      label: "Message",
      render: (product) => (
        <InlineText label="message template" multiline value={product.message_template} maxLength={10000} display={<span className="clamp">{product.message_template}</span>} onSave={(value) => save(product, "message_template", value)} />
      ),
    },
    { key: "price", label: "Price", render: (product) => <InlinePrice label="price per key" price={product.price} onSave={(price) => setPrice(product, price)} /> },
    {
      key: "key_instructions",
      label: "How to get a key",
      render: (product) => (
        <InlineText label="how to get a key" multiline value={product.key_instructions} maxLength={2000} placeholder="Add how to get a key" display={<span className="clamp">{product.key_instructions}</span>} onSave={(value) => save(product, "key_instructions", value)} />
      ),
    },
    {
      key: "logo_and_website",
      label: "Logo and website",
      render: (product) => (
        <span className="logo-and-website">
          <ProductPicture product={product} onSave={setLogo} />
          <InlineText label="website" value={product.website_url} maxLength={500} placeholder="Add its website" onSave={(value) => save(product, "website_url", value)} />
        </span>
      ),
    },
    { key: "offline", label: "Offline", render: (product) => <OfflineDays days={product.offline_days} onSave={(days) => setOfflineDays(product, days)} /> },
    { key: "trial", label: "Trial", render: (product) => <TrialTime minutes={product.trial_minutes} onSave={(minutes) => setTrial(product, minutes)} /> },
    { key: "state", label: "State", render: (product) => (product.is_active ? <Badge tone="good">Active</Badge> : <Badge tone="neutral">Inactive</Badge>) },
    { key: "getting_a_key", label: "Getting a key", render: (product) => <GettingAKey product={product} setApplications={setApplications} selling={selling} /> },
    {
      key: "actions",
      label: "",
      className: "table__action",
      render: (product) => (
        <span className="button-row">
          <Link to={`/licences?product=${product.id}`} className="button button--quiet button--small">Licences</Link>
          {product.is_active ? (
            <Button size="small" variant="quiet" onClick={() => ask(product, "deactivate")}>Deactivate</Button>
          ) : (
            <Button size="small" variant="quiet" onClick={() => setActive(product, true)}>Activate</Button>
          )}
          <Button size="small" variant="quiet" busy={counting === product.id} onClick={() => ask(product, "delete")}>Delete</Button>
        </span>
      ),
    },
  ];
}
