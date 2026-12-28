/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 11:29:45.332929
+ Revised: 	2026/12/29 00:30:08.235967
*/

// Who an audit entry without an admin was done by. The log stores no more than that there was no
// admin, so it follows from the action: each of these is recorded without one by whom it names.

const APPLICATION = "The application";
const APPLICANT = "The applicant";
const BUYER = "The buyer";
const PAYMENT_PROVIDER = "The payment provider";
const CLAVREN_OR_PROVIDER = "Clavren or the payment provider";
const COMMAND_LINE = "clavren-admin, on the server";

const ACTORS: Record<string, string> = {
  "activation.created": APPLICATION,
  "check.refused": APPLICATION,
  "admin.login_failed": "Someone signing in",
  "admin.created": COMMAND_LINE,
  "admin.disabled": COMMAND_LINE,
  "admin.enabled": COMMAND_LINE,
  "admin.password_reset": COMMAND_LINE,
  "device.refused": "Someone with a device",
  // resetting or disabling an admin removes their devices
  "device.removed": COMMAND_LINE,
  // and revokes their API tokens
  "api_token.revoked": COMMAND_LINE,
  "application.created": APPLICANT,
  "application.key_collected": APPLICANT,
  "purchase.created": BUYER,
  "purchase.keys_collected": BUYER,
  "purchase.paid": PAYMENT_PROVIDER,
  // the provider reports a checkout that closed unpaid; Clavren ends one that never opened or was left
  "purchase.ended": CLAVREN_OR_PROVIDER,
  "purchase.refunded": PAYMENT_PROVIDER,
  "purchase.disputed": PAYMENT_PROVIDER,
  // a payment makes the buyer's customer and licences; a full refund or a lost dispute revokes them
  "customer.created": PAYMENT_PROVIDER,
  "licence.issued": PAYMENT_PROVIDER,
  "licence.revoked": PAYMENT_PROVIDER,
};

/** Who did `action` when no admin did; an action not known to happen that way names nobody. */
export function actorWithoutAdmin(action: string): string {
  return ACTORS[action] ?? "Not an admin";
}
