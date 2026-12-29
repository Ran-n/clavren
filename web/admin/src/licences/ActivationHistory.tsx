// Every computer a licence was activated on, newest first, with why each one stopped.

import { Pager } from "../shared/components/ListControls";
import { ErrorNotice, Loading } from "../shared/components/Notice";
import { formatDateTime } from "../shared/format";
import { usePagedList } from "../shared/paging";
import type { Activation } from "../shared/types";
import { activationState } from "../activations/activationState";

/** A test licence can have been used on thousands: each run of a build that tries it adds one. */
const PAGE_SIZE = 50;

export function ActivationHistory({ licenceId }: { licenceId: string }) {
  const list = usePagedList<Activation>(`/activations?licence=${licenceId}`, PAGE_SIZE);

  if (list.error) return <ErrorNotice error={list.error} />;
  if (list.loading && list.rows.length === 0) return <Loading />;
  if (list.rows.length === 0) return <p className="muted">Not activated on any computer yet.</p>;
  return (
    <>
      <div className="table-wrap">
        <table className="table" aria-label="Computers">
          <thead>
            <tr>
              <th scope="col">Computer</th>
              <th scope="col">App version</th>
              <th scope="col">Activated</th>
              <th scope="col">Last check</th>
              <th scope="col">State</th>
            </tr>
          </thead>
          <tbody>
            {list.rows.map((activation) => (
              <tr key={activation.id}>
                <td data-label="Computer">
                  <span className="stacked">
                    <span>{activation.device_name}</span>
                    <span className="muted">{activation.platform}</span>
                  </span>
                </td>
                <td data-label="App version">{activation.app_version}</td>
                <td data-label="Activated">{formatDateTime(activation.activated_at)}</td>
                <td data-label="Last check">{formatDateTime(activation.last_checked_at)}</td>
                <td data-label="State">{activationState(activation)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {(list.hasPrevious || list.next) && <Pager list={list} />}
    </>
  );
}
