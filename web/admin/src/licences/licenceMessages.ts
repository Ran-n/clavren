// The warnings a licence's own actions show before they run (reset, revoke, delete), and why a
// reset isn't offered.

import { offlineLimit } from "../shared/errors";
import { expanded, type Licence } from "../shared/types";

/** The computers a licence is on, as the subject of a sentence: a test licence can be on several. */
function computersUsing(licence: Licence): string {
  return licence.is_test ? "Every computer using it" : "The computer using it";
}

/** What deleting a licence in this state ends, in plain words. */
export function deleteMessage(licence: Licence): string {
  switch (licence.state) {
    case "redeemed":
      return `Delete this licence? ${computersUsing(licence)} locks at its next check.${offlineLimit(expanded(licence.product))} The key stops working, and the licence disappears with its history. This can't be undone.`;
    case "unused":
      return "Delete this licence? Its key stops working and the licence disappears. This can't be undone.";
    case "revoked":
      return "Delete this licence? It disappears with the computers it was used on. This can't be undone.";
  }
}

export function resetMessage(licence: Licence): string {
  return `Reset this licence? ${computersUsing(licence)} locks at its next check.${offlineLimit(expanded(licence.product))} The same key can then be activated on another computer.`;
}

export function revokeMessage(licence: Licence): string {
  const using = computersUsing(licence).toLowerCase();
  return `Revoke this licence? Its key is deleted and can never be used again, and ${using} locks at its next check.${offlineLimit(expanded(licence.product))} This can't be undone.`;
}

/** Why Reset is unavailable (null while it is offered): a licence only resets while in use. */
export function resetReason(licence: Licence): string | null {
  if (licence.state === "revoked") return "A revoked licence can't be reset";
  return licence.state === "redeemed" ? null : "This licence isn't in use on any computer";
}
