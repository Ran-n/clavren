// Moving to a new authenticator app: get a new secret (nothing changes yet), add it to the app,
// then confirm with the password and a code from the new app. Until then the old app works.

import { Button } from "../shared/components/Button";
import { ErrorNotice, Notice } from "../shared/components/Notice";
import { useFocusOnClose } from "../shared/hooks";
import { AccountForm, TextField } from "./Form";
import { qrSource } from "./qr";
import { useAuthenticatorChange } from "./useAuthenticatorChange";

export function AuthenticatorSection() {
  const view = useAuthenticatorChange();
  const { fresh, password, setPassword, code, setCode, busy, error, done, start, confirm, cancel } = view;
  const home = useFocusOnClose<HTMLDivElement>(fresh !== null);

  if (!fresh) {
    return (
      <section className="card account-card" aria-label="Authenticator app">
        <h2>Authenticator app</h2>
        <p className="muted">Move to a new phone or app. The current one keeps working until you confirm the new one.</p>
        <ErrorNotice error={error} />
        {done && <Notice tone="success">{done}</Notice>}
        <div className="button-row" ref={home}>
          <Button busy={busy} onClick={() => void start()}>
            Move to a new authenticator app
          </Button>
        </div>
      </section>
    );
  }
  return (
    <AccountForm
      title="Authenticator app"
      description="Scan the code with the new app (or type the key in by hand), then confirm with your password and a code from the new app."
      submitLabel="Confirm the new app"
      onSubmit={confirm}
      wording={{ invalid_credentials: "The password is wrong." }}
    >
      <img className="qr" src={qrSource(fresh.qr_svg)} alt="QR code for the authenticator app" width={200} height={200} />
      <p>
        Key: <code className="secret">{fresh.secret}</code>
      </p>
      <TextField label="Password" type="password" autoComplete="current-password" value={password} onChange={setPassword} />
      <TextField label="Code from the new app" autoComplete="one-time-code" value={code} onChange={setCode} />
      <Button variant="quiet" size="small" onClick={cancel}>
        Cancel
      </Button>
    </AccountForm>
  );
}
