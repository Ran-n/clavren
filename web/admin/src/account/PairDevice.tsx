/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:11.366339
+ Revised: 	2026/12/29 00:48:10.011605
*/

// "Pair a device": a button that turns into the form asking for the password and a code, and then
// into the QR code the app scans, with the address and the code to type them instead.

import { Button } from "../shared/components/Button";
import { CopyButton } from "../shared/components/Copy";
import { ErrorNotice, Notice } from "../shared/components/Notice";
import { formatDateTime } from "../shared/format";
import { useFocusOnClose, useFocusOnOpen } from "../shared/hooks";
import type { Device, Invite } from "./deviceApi";
import { TextField } from "./Form";
import { qrSource } from "./qr";
import { usePairing } from "./usePairing";

function InviteShown({ invite, onClose }: { invite: Invite; onClose: () => void }) {
  const shown = useFocusOnOpen<HTMLDivElement>();
  return (
    <div className="pairing" role="group" aria-label="Pair a device" ref={shown} tabIndex={-1}>
      <p>In the Clavren admin app on the device, scan this code, or type the address and the code.</p>
      <img className="qr" src={qrSource(invite.qr_svg)} alt="QR code to pair a device" width={200} height={200} />
      <dl className="pairing__typed">
        <dt>Address</dt>
        <dd>
          <code className="secret">{invite.address}</code>
        </dd>
        <dt>Code</dt>
        <dd>
          <code className="secret">{invite.code}</code> <CopyButton label="Copy" text={() => Promise.resolve(invite.code)} />
        </dd>
      </dl>
      <p className="muted">It pairs one device, until {formatDateTime(invite.expires_at)}. This page says when it has.</p>
      <div className="button-row">
        <Button onClick={onClose}>Close</Button>
      </div>
    </div>
  );
}

export function PairDevice({ reload }: { reload: () => Promise<Device[] | null> }) {
  const view = usePairing(reload);
  const { outcome, invite, close } = view;
  const home = useFocusOnClose<HTMLDivElement>(view.open);

  if (invite) return <InviteShown invite={invite} onClose={close} />;
  if (view.open) {
    return (
      <form className="pairing" aria-label="Pair a device" onSubmit={(event) => void view.submit(event)}>
        <p>Confirm it's you. The device then signs in without a password, with its own fingerprint, face or PIN.</p>
        <TextField label="Password" type="password" autoComplete="current-password" value={view.password} onChange={view.setPassword} />
        <TextField label="Code from the authenticator app" autoComplete="one-time-code" value={view.code} onChange={view.setCode} />
        <ErrorNotice error={view.error} wording={{ invalid_credentials: "The password or the authenticator code is wrong." }} />
        <div className="button-row">
          <Button type="submit" busy={view.busy}>
            Show the pairing code
          </Button>
          <Button variant="quiet" disabled={view.busy} onClick={close}>
            Cancel
          </Button>
        </div>
      </form>
    );
  }
  return (
    <div ref={home}>
      {outcome === "expired" && <Notice>The code expired before a device used it. Pair again to get a new one.</Notice>}
      {outcome && outcome !== "expired" && <Notice tone="success">{outcome.paired} is paired. It can sign in now.</Notice>}
      <div className="button-row">
        <Button onClick={view.start}>Pair a device</Button>
      </div>
    </div>
  );
}
