// Licence applications, sent from an application or the web form: who, for what, their message,
// and where each stands. Waiting ones are approved (inline, issuing the licence) or rejected with
// an optional reason the applicant is shown; any can be deleted. Bulk: reject or delete a
// selection, or everything matching the filter.

import { Pager } from "../shared/components/ListControls";
import { ErrorNotice, Notice } from "../shared/components/Notice";
import { useTitle } from "../shared/hooks";
import { ApplicationsBulk } from "./ApplicationsBulk";
import { ApplicationsTable } from "./ApplicationsTable";
import { ApplicationsToolbar } from "./ApplicationsToolbar";
import { columns } from "./columns";
import { useApplicationActions } from "./useApplicationActions";
import { useApplications } from "./useApplications";

export function ApplicationsPage() {
  useTitle("Applications");
  const view = useApplications();
  const actions = useApplicationActions(view);
  const shown = columns(actions.open);

  return (
    <section className="page">
      <h1>Applications</h1>
      <p className="muted">
        People apply from inside an application, or on the web form at <a href="/apply">/apply</a>, for products that
        take applications (on the Products page).
      </p>
      <ApplicationsToolbar view={view} shown={shown} />
      <ApplicationsBulk view={view} actions={actions} />
      {actions.done && <Notice tone="success">{actions.done}</Notice>}
      <ErrorNotice error={actions.error ?? view.productsError ?? view.paged.error} item="application" />
      <ApplicationsTable view={view} actions={actions} shown={shown} />
      <Pager list={view.paged} size={{ rows: view.pageSize, onChange: (rows) => view.setTable({ page_size: rows }) }} />
    </section>
  );
}
