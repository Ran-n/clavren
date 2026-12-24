// The licence's facts as a list: its key, product, customer, dates, price, notes and, once revoked,
// why. Customer, expiry, price, notes and reason are edited in place.

import { KeyField } from "../shared/components/Copy";
import { formatDateTime } from "../shared/format";
import { Link } from "../shared/router";
import { expanded, type Licence } from "../shared/types";
import { CustomerField } from "./CustomerField";
import { ExpiryField, NotesField, PriceField, ReasonField } from "./columns";

export function LicenceDetails({ licence, onChange }: { licence: Licence; onChange: (licence: Licence) => void }) {
  const product = expanded(licence.product);
  const revoked = licence.state === "revoked";
  return (
    <dl className="details">
      <dt>Key</dt>
      <dd><KeyField licenceId={licence.id} revoked={revoked} /></dd>
      <dt>Product</dt>
      <dd>{product?.name ?? "—"}</dd>
      {licence.is_test && (
        <>
          <dt>Computers</dt>
          <dd>{licence.active_computers === 1 ? "In use on 1 computer" : `In use on ${licence.active_computers} computers`}</dd>
        </>
      )}
      <dt>Customer</dt>
      <dd><CustomerField licence={licence} onChange={onChange} /></dd>
      <dt>Issued</dt>
      <dd>
        {formatDateTime(licence.created_at)}
        {licence.purchase && (
          <>
            {" · "}
            <Link to="/purchases">Bought online</Link>
          </>
        )}
      </dd>
      <dt>Expires</dt>
      <dd><ExpiryField licence={licence} onChange={onChange} /></dd>
      <dt>Price</dt>
      <dd><PriceField licence={licence} onChange={onChange} /></dd>
      <dt>Notes</dt>
      <dd><NotesField licence={licence} onChange={onChange} /></dd>
      {revoked && (
        <>
          <dt>Revoked</dt>
          <dd className="revoked-line">
            {formatDateTime(licence.revoked_at)} · <ReasonField licence={licence} onChange={onChange} />
          </dd>
        </>
      )}
      <dt>Licence ID</dt>
      <dd><code className="licence-id">{licence.id}</code></dd>
    </dl>
  );
}
