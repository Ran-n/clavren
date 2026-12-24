// Moving to a new authenticator app: a new secret is fetched (nothing changes yet), and confirming
// it with the password and a code from the new app replaces the old one.

import { useState } from "react";
import { api } from "../shared/api";

export type NewSecret = { secret: string; uri: string; qr_svg: string };

export function useAuthenticatorChange() {
  const [fresh, setFresh] = useState<NewSecret | null>(null);
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  // Shown after confirming, when the section is back to its first state.
  const [done, setDone] = useState<string | null>(null);

  async function start() {
    setBusy(true);
    setError(null);
    setDone(null);
    try {
      setFresh(await api<NewSecret>("POST", "/account/totp/secret"));
    } catch (failure) {
      setError(failure);
    } finally {
      setBusy(false);
    }
  }

  async function confirm() {
    await api("PUT", "/account/totp", { password, secret: fresh?.secret, code });
    setFresh(null);
    setPassword("");
    setCode("");
    setDone("Done: from now on only the new app's codes work.");
    return null;
  }

  return { fresh, password, setPassword, code, setCode, busy, error, done, start, confirm, cancel: () => setFresh(null) };
}
