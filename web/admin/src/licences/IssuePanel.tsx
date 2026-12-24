// Issuing licences, inline at the top of the Licences page. The new keys stay on screen only until
// the panel closes, and are copied to the clipboard as they arrive (the copy starts at the Issue
// press, which browsers require), with Copy key(s) and, for several, a Copy per key.

import { IssueForm } from "./IssueForm";
import { IssuedKeys } from "./IssuedKeys";
import { useIssueForm, type IssueProps } from "./useIssueForm";

export function IssuePanel(props: IssueProps) {
  const form = useIssueForm(props);
  if (form.issued) {
    return (
      <section className="panel" aria-label="Issue licences">
        <IssuedKeys issued={form.issued} copied={form.copied} onMore={form.more} onClose={props.onClose} />
      </section>
    );
  }
  return (
    <section className="panel" aria-label="Issue licences">
      <IssueForm form={form} onClose={props.onClose} />
    </section>
  );
}
