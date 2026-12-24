// The licence's action buttons (copy the message, reset, revoke, delete) and the confirmation each
// one opens below them.

import { Button } from "../shared/components/Button";
import { ConfirmStrip } from "../shared/components/ConfirmStrip";
import { CopyButton } from "../shared/components/Copy";
import type { Licence } from "../shared/types";
import { deleteMessage, resetMessage, resetReason, revokeMessage } from "./licenceMessages";
import type { LicenceActionsView } from "./useLicenceActions";

export function LicenceActions({ licence, actions }: { licence: Licence; actions: LicenceActionsView }) {
  const { action, setAction, act, remove } = actions;
  const revoked = licence.state === "revoked";
  const cancel = () => setAction(null);
  return (
    <>
      <div className="button-row">
        <CopyButton size="normal" label="Copy message" text={actions.copyMessage} />
        <Button onClick={() => setAction("reset")} disabledReason={resetReason(licence)}>Reset</Button>
        <Button variant="danger" onClick={() => setAction("revoke")} disabledReason={revoked ? "This licence is already revoked" : null}>
          Revoke
        </Button>
        <Button variant="danger" onClick={() => setAction("delete")}>
          Delete
        </Button>
      </div>
      {action === "reset" && <ConfirmStrip message={resetMessage(licence)} confirmLabel="Reset" onConfirm={() => act("reset", null)} onCancel={cancel} />}
      {action === "revoke" && (
        <ConfirmStrip message={revokeMessage(licence)} confirmLabel="Revoke" withReason onConfirm={(reason) => act("revoke", reason)} onCancel={cancel} />
      )}
      {action === "delete" && <ConfirmStrip message={deleteMessage(licence)} confirmLabel="Delete" onConfirm={remove} onCancel={cancel} />}
    </>
  );
}
