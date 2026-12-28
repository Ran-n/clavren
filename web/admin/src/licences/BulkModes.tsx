// The editor or confirmation the bulk bar shows for the chosen action (none while idle).

import { ConfirmStrip } from "../shared/components/ConfirmStrip";
import { CustomerEditor, PriceEditor, ValueEditor } from "./BulkEditors";
import { deleteMessage, valueChange } from "./bulkLicences";
import type { BulkBarState } from "./useBulkBar";
import type { useBulkDelete } from "./useBulkDelete";
import type { useBulkEdits } from "./useBulkEdits";

type Props = { bar: BulkBarState; edits: ReturnType<typeof useBulkEdits>; removal: ReturnType<typeof useBulkDelete> };

export function BulkModes({ bar, edits, removal }: Props) {
  const { mode, setMode, wording } = bar;
  const cancel = () => setMode("idle");
  return (
    <>
      {(mode === "expiry" || mode === "notes" || mode === "reason") && (
        <ValueEditor field={mode} onCancel={cancel} onApply={(value) => edits.edit(valueChange(mode, value))} />
      )}
      {mode === "price" && <PriceEditor onCancel={cancel} onApply={(price) => edits.edit({ price })} />}
      {mode === "customer" && <CustomerEditor onCancel={cancel} onApply={(customer) => edits.edit({ customer })} />}
      {mode === "revoke" && (
        <ConfirmStrip
          message={`Revoke ${wording.what}? Their keys are deleted and can never be used again; computers using them lock at their next check. This can't be undone.`}
          confirmLabel="Revoke"
          withReason
          onConfirm={edits.revoke}
          onCancel={cancel}
        />
      )}
      {mode === "idle" && removal.deleting && <ConfirmStrip message={deleteMessage(removal.deleting.counts)} confirmLabel="Delete" onConfirm={removal.remove} onCancel={removal.cancel} />}
    </>
  );
}
