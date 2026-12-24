// The licences page's primary action: the "Issue licences" button, or the issue panel in its place
// while it is open (or the keys just issued are showing).

import { Button } from "../shared/components/Button";
import type { IssueDraftView } from "./useIssueDraft";
import type { LicenceFilterView } from "./useLicenceFilters";
import { IssuePanel } from "./IssuePanel";

export function IssueArea({ issue, view, onIssued }: { issue: IssueDraftView; view: LicenceFilterView; onIssued: () => void }) {
  if (!issue.visible) {
    return (
      <Button variant="primary" size="large" className="page__primary" onClick={issue.open}>
        Issue licences
      </Button>
    );
  }
  return (
    <IssuePanel
      products={view.products}
      productsLoaded={view.productsLoaded}
      productsError={view.productsError}
      draft={issue.draft}
      onDraft={issue.setIssue}
      onClose={issue.close}
      onIssued={() => {
        issue.issued();
        onIssued();
      }}
      onMore={issue.more}
    />
  );
}
