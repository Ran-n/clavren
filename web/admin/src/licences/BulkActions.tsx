// The bulk bar's buttons while no editor is open: what to set, export, revoke, delete, or clear.

import { Button } from "../shared/components/Button";
import type { Selection } from "../shared/selection";
import type { BulkBarState } from "./useBulkBar";

export function BulkActions({ bar, selection, exportCsv, startDelete }: { bar: BulkBarState; selection: Selection; exportCsv: () => void; startDelete: () => Promise<void> }) {
  const { setMode, working } = bar;
  return (
    <span className="button-row">
      <Button size="small" onClick={() => setMode("customer")}>Set customer</Button>
      <Button size="small" onClick={() => setMode("expiry")}>Edit expiry</Button>
      <Button size="small" onClick={() => setMode("notes")}>Edit notes</Button>
      <Button size="small" onClick={() => setMode("price")}>Edit price</Button>
      <Button size="small" onClick={() => setMode("reason")}>Edit reason</Button>
      <Button size="small" busy={working === "export"} disabled={working !== null} onClick={exportCsv}>Export CSV</Button>
      <Button size="small" variant="danger" onClick={() => setMode("revoke")}>Revoke</Button>
      <Button size="small" variant="danger" busy={working === "delete"} disabled={working !== null} onClick={() => void startDelete()}>Delete</Button>
      <Button size="small" variant="quiet" onClick={selection.clear}>Clear selection</Button>
    </span>
  );
}
