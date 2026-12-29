// The licences: search by key, customer or ID, filter (each filter can also exclude, and a hide
// box removes what it matches), select, act in bulk, and issue new ones (the page's primary action).

import { Pager } from "../shared/components/ListControls";
import { ErrorNotice, Notice } from "../shared/components/Notice";
import { useTitle } from "../shared/hooks";
import { BulkBar } from "./BulkBar";
import { licenceColumns } from "./columns";
import { CustomerChips } from "./CustomerChips";
import { IssueArea } from "./IssueArea";
import { LicencesTable } from "./LicencesTable";
import { LicencesToolbar } from "./LicencesToolbar";
import { useIssueDraft } from "./useIssueDraft";
import { useLicenceFilters } from "./useLicenceFilters";
import { useLicenceList } from "./useLicenceList";

export function LicencesPage() {
  useTitle("Licences");
  const view = useLicenceFilters();
  const list = useLicenceList(view.filters, view.order, view.pageSize);
  const issue = useIssueDraft(view.table.issue, view.setTable);
  const columns = licenceColumns(list.replace);

  return (
    <section className="page">
      <h1>Licences</h1>
      <IssueArea issue={issue} view={view} onIssued={list.paged.reload} />
      {view.notice && <Notice tone="success">{view.notice}</Notice>}
      <ErrorNotice error={view.productsError} />
      <LicencesToolbar view={view} columns={columns} />
      <CustomerChips view={view} />
      <BulkBar selection={list.selection} filters={view.filters} onDone={list.paged.reload} />
      <ErrorNotice error={list.paged.error} />
      <LicencesTable view={view} list={list} columns={columns} />
      <Pager list={list.paged} size={{ rows: view.pageSize, onChange: (rows) => view.setTable({ page_size: rows }) }} />
    </section>
  );
}
