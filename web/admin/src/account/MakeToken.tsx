/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.978671
+ Revised: 	2026/12/29 00:48:09.948245
*/

// "Make a token": a button that turns into the form asking what the token is for, and then into the
// token itself, shown this once.

import { useState, type FormEvent } from "react";
import { Button } from "../shared/components/Button";
import { CopyButton } from "../shared/components/Copy";
import { ErrorNotice } from "../shared/components/Notice";
import { useFocusOnClose, useFocusOnOpen } from "../shared/hooks";
import { TextField } from "./Form";
import type { NewToken } from "./tokenApi";

function TokenShown({ secret, onClose }: { secret: string; onClose: () => void }) {
  const shown = useFocusOnOpen<HTMLDivElement>();
  return (
    <div className="pairing" role="group" aria-label="New API token" ref={shown} tabIndex={-1}>
      <p>Copy the token now: it isn't shown again. Whoever has it can read this server until you revoke it.</p>
      <p>
        <code className="secret">{secret}</code> <CopyButton label="Copy" text={() => Promise.resolve(secret)} />
      </p>
      <div className="button-row">
        <Button onClick={onClose}>Close</Button>
      </div>
    </div>
  );
}

const EMPTY: NewToken = { name: "", reads_personal_data: false, password: "", code: "" };

export function MakeToken({ make }: { make: (request: NewToken) => Promise<string> }) {
  const [open, setOpen] = useState(false);
  const [fields, setFields] = useState(EMPTY);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [secret, setSecret] = useState<string | null>(null);
  const home = useFocusOnClose<HTMLDivElement>(open);
  const set = (change: Partial<NewToken>) => setFields((current) => ({ ...current, ...change }));

  function close() {
    setOpen(false);
    setSecret(null);
    setFields(EMPTY);
    setError(null);
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      setSecret(await make(fields));
      setFields(EMPTY);
    } catch (failure) {
      setError(failure);
    } finally {
      setBusy(false);
    }
  }

  if (secret) return <TokenShown secret={secret} onClose={close} />;
  if (open) {
    return (
      <form className="pairing" aria-label="Make an API token" onSubmit={(event) => void submit(event)}>
        <TextField label="Name" value={fields.name} onChange={(name) => set({ name })} help="The program it is for, such as Claude on my PC." />
        <label className="field field--tick">
          <input type="checkbox" checked={fields.reads_personal_data} onChange={(event) => set({ reads_personal_data: event.target.checked })} />
          <span>May see personal data: names, emails, messages, notes and computers' names</span>
        </label>
        <TextField label="Password" type="password" autoComplete="current-password" value={fields.password} onChange={(password) => set({ password })} />
        <TextField label="Code from the authenticator app" autoComplete="one-time-code" value={fields.code} onChange={(code) => set({ code })} />
        <ErrorNotice error={error} wording={{ invalid_credentials: "The password or the authenticator code is wrong." }} />
        <div className="button-row">
          <Button type="submit" busy={busy}>
            Make the token
          </Button>
          <Button variant="quiet" disabled={busy} onClick={close}>
            Cancel
          </Button>
        </div>
      </form>
    );
  }
  return (
    <div className="button-row" ref={home}>
      <Button onClick={() => setOpen(true)}>Make a token</Button>
    </div>
  );
}
