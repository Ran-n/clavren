// What can be done to the selected licences at once: set the customer, edit expiry, notes, price
// (test licences keep none) or the revocation reason, export, revoke, delete. Every action is one
// bulk request: all of them change, or none. Before a delete the server counts what would go, so
// the warning is never a guess.

import { ErrorNotice } from "../shared/components/Notice";
import type { Selection } from "../shared/selection";
import { plural } from "../shared/errors";
import type { LicenceFilters } from "./licenceApi";
import { BulkActions } from "./BulkActions";
import { BulkModes } from "./BulkModes";
import { useBulkBar } from "./useBulkBar";
import { useBulkDelete } from "./useBulkDelete";
import { useBulkEdits } from "./useBulkEdits";

type Props = { selection: Selection; filters: LicenceFilters; onDone: () => void };

export function BulkBar({ selection, filters, onDone }: Props) {
  const bar = useBulkBar(selection, onDone);
  const edits = useBulkEdits(selection, filters, bar);
  const removal = useBulkDelete(selection, filters, bar);
  const { count, wording, done, mode } = bar;

  // a failure that came after the last row was unticked
  if (count === 0 && bar.error) return <ErrorNotice error={bar.error} />;
  // a bar that is empty and has nothing to say is not shown at all
  if (count === 0 && !done) return null;
  // The result sits where the bar was, the same size, so ticking the next row doesn't move the table.
  if (count === 0) {
    return (
      <div className="bulk-bar bulk-bar--done" role="status">
        {done}
      </div>
    );
  }
  return (
    <div className="bulk-bar" role="region" aria-label="Selected licences">
      <span className="bulk-bar__count">{count === null ? `All matching licences selected${wording.except}` : `${plural(count, "licence")} selected`}</span>
      {mode === "idle" && !removal.deleting && <BulkActions bar={bar} selection={selection} exportCsv={edits.exportCsv} startDelete={removal.startDelete} />}
      <BulkModes bar={bar} edits={edits} removal={removal} />
      <ErrorNotice error={bar.error} />
    </div>
  );
}
