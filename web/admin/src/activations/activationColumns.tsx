// The activations table's columns (computer, product, customer, licence, platform, versions, dates,
// state and the Revoke button), and the warning that revoking a computer shows first.

import { TestBadge } from "../shared/components/Badge";
import { Button } from "../shared/components/Button";
import type { Column } from "../shared/components/DataTable";
import { offlineLimit } from "../shared/errors";
import { formatDateTime } from "../shared/format";
import { Link } from "../shared/router";
import { expanded, idOf, type Activation } from "../shared/types";
import { activationState } from "./activationState";

export function activationColumns(onRevoke: (id: string) => void): Column<Activation>[] {
  const licence = (activation: Activation) => expanded(activation.licence);
  return [
    { key: "device", label: "Computer", render: (activation) => activation.device_name },
    { key: "product", label: "Product", optional: true, render: (activation) => expanded(licence(activation)?.product)?.name ?? "—" },
    { key: "customer", label: "Customer", optional: true, render: (activation) => expanded(licence(activation)?.customer)?.name ?? <span className="muted">No customer</span> },
    {
      key: "licence",
      label: "Licence",
      optional: true,
      render: (activation) => (
        <span className="badges">
          <Link to={`/licences/${idOf(activation.licence)}`}>Open</Link>
          {licence(activation)?.is_test && <TestBadge />}
        </span>
      ),
    },
    { key: "platform", label: "Platform", optional: true, render: (activation) => activation.platform },
    { key: "version", label: "App version", optional: true, render: (activation) => activation.app_version },
    { key: "activated", className: "table__nowrap", label: "Activated", optional: true, render: (activation) => formatDateTime(activation.activated_at) },
    { key: "last_check", className: "table__nowrap", label: "Last check", optional: true, render: (activation) => formatDateTime(activation.last_checked_at) },
    { key: "state", label: "State", render: activationState },
    {
      key: "actions",
      label: "",
      className: "table__action",
      render: (activation) => (
        <Button size="small" variant="quiet" onClick={() => onRevoke(activation.id)} disabledReason={activation.revoked_at ? "This activation has already ended" : null}>
          Revoke
        </Button>
      ),
    },
  ];
}

export function revokeMessage(activation: Activation): string {
  const licence = expanded(activation.licence);
  const limit = offlineLimit(expanded(licence?.product));
  if (licence?.is_test) {
    return `Revoke ${activation.device_name}? This computer locks at its next check.${limit} The test licence's other computers keep working.`;
  }
  return `Revoke ${activation.device_name}? It is the same as resetting its licence: this computer locks at its next check.${limit} The key can then be activated on another one.`;
}
