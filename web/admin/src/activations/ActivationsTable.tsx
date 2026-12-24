// The activations table: one row per computer, and the row's revoke confirmation below it while open.

import { ConfirmStrip } from "../shared/components/ConfirmStrip";
import { DataTable } from "../shared/components/DataTable";
import { activationColumns, revokeMessage } from "./activationColumns";
import type { ActivationsView } from "./useActivations";

export function ActivationsTable({ view }: { view: ActivationsView }) {
  const { paged, table, revoking, setRevoking, revoke } = view;
  const shown = activationColumns(setRevoking);
  return (
    <DataTable
      label="Activations"
      rows={paged.rows}
      columns={shown}
      visible={table.columns}
      rowKey={(activation) => activation.id}
      loading={paged.loading}
      error={paged.error}
      // a row without its confirmation open gives no extra row at all: DataTable adds one for any element
      below={(activation) =>
        revoking === activation.id ? (
          <ConfirmStrip message={revokeMessage(activation)} confirmLabel="Revoke" onConfirm={() => revoke(activation.id)} onCancel={() => setRevoking(null)} />
        ) : null
      }
      empty="No computer matches."
    />
  );
}
