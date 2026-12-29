// The selection's bar (how many, and reject, delete or clear them) and the confirmation for a
// bulk reject or delete once the applications are looked up.

import { Button } from "../shared/components/Button";
import { ConfirmStrip } from "../shared/components/ConfirmStrip";
import { plural } from "../shared/errors";
import type { ApplicationActions } from "./useApplicationActions";
import type { ApplicationsView } from "./useApplications";

function bulkMessage(action: "reject" | "delete", count: number): string {
  return action === "reject"
    ? `Reject ${plural(count, "application")}? Each applicant is shown the reason, if you give one. Only waiting applications can be rejected.`
    : `Delete ${plural(count, "application")}? Their names, emails and messages are deleted; licences issued for them stay.`;
}

export function ApplicationsBulk({ view, actions }: { view: ApplicationsView; actions: ApplicationActions }) {
  const { selection } = view;
  const { bulk, choosing, answering } = actions;
  const chosen = selection.allMatching ? "every application that matches" : plural(selection.ids.size, "application");
  const anyChosen = selection.allMatching || selection.ids.size > 0;

  return (
    <>
      {anyChosen && (
        <div className="bulk-bar" role="group" aria-label="Selected applications">
          <span className="bulk-bar__count">{chosen} selected</span>
          <Button size="small" busy={choosing === "reject"} disabled={choosing !== null || answering} onClick={() => void actions.chooseBulk("reject")}>Reject</Button>
          <Button size="small" busy={choosing === "delete"} disabled={choosing !== null || answering} onClick={() => void actions.chooseBulk("delete")}>Delete</Button>
          <Button size="small" variant="quiet" onClick={selection.clear}>Clear selection</Button>
        </div>
      )}
      {bulk && (
        <ConfirmStrip
          key={bulk.action}
          message={bulkMessage(bulk.action, bulk.ids.length)}
          confirmLabel={bulk.action === "reject" ? "Reject" : "Delete"}
          withReason={bulk.action === "reject"}
          onConfirm={actions.runBulk}
          onCancel={actions.cancelBulk}
        />
      )}
    </>
  );
}
