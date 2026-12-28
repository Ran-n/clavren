// The panel open below an application's row: the approve form, or the confirmation for a reject
// (with a reason the applicant is shown) or a delete.

import { ConfirmStrip } from "../shared/components/ConfirmStrip";
import { ApproveForm } from "./ApproveForm";
import type { Application } from "./applicationApi";
import type { Action, ApplicationActions } from "./useApplicationActions";

export function ApplicationPanel({ application, action, actions }: { application: Application; action: Action; actions: ApplicationActions }) {
  if (action === "approve") {
    return <ApproveForm application={application} onApproved={(approved) => actions.approved(approved, application.name)} onCancel={actions.close} />;
  }
  if (action === "reject") {
    return (
      <ConfirmStrip
        key="reject"
        message={`Reject ${application.name}'s application? They are shown the reason, if you give one.`}
        confirmLabel="Reject"
        withReason
        onConfirm={(reason) => actions.reject(application.id, reason)}
        onCancel={actions.close}
      />
    );
  }
  return (
    <ConfirmStrip
      key="delete"
      message={`Delete ${application.name}'s application? Their name, email and message are deleted${application.state === "approved" ? "; the licence issued for it stays" : ""}.`}
      confirmLabel="Delete"
      onConfirm={() => actions.remove(application.id)}
      onCancel={actions.close}
    />
  );
}
