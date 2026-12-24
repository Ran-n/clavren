// The applications table: one row per application, and the row's panel open below it when its
// approve, reject or delete action is in progress.

import { DataTable, type Column } from "../shared/components/DataTable";
import { ApplicationPanel } from "./ApplicationPanel";
import type { Application } from "./applicationApi";
import type { ApplicationActions } from "./useApplicationActions";
import type { ApplicationsView } from "./useApplications";

export function ApplicationsTable({ view, actions, shown }: { view: ApplicationsView; actions: ApplicationActions; shown: Column<Application>[] }) {
  const { paged, selection, table, state } = view;
  const { opened } = actions;
  return (
    <DataTable
      label="Applications"
      rows={paged.rows}
      columns={shown}
      visible={table.columns}
      rowKey={(application) => application.id}
      selection={selection}
      hasMore={Boolean(paged.next) || paged.hasPrevious}
      loading={paged.loading}
      error={paged.error}
      // a row without its panel open gives no extra row at all: DataTable adds one for any element
      below={(application) =>
        opened?.id === application.id ? <ApplicationPanel application={application} action={opened.action} actions={actions} /> : null
      }
      empty={state === "pending" ? "No application is waiting." : "No application matches."}
    />
  );
}
