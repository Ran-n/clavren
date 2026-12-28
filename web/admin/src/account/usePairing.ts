/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:11.480090
+ Revised: 	2026/12/28 22:23:00.736105
*/

// Pairing a device: the password and an authenticator code give an invite, and while its code is on
// screen the list is asked for every few seconds, until the new device is in it or the code expires.

import { useEffect, useRef, useState, type FormEvent } from "react";
import { inviteDevice, type Device, type Invite } from "./deviceApi";

const CHECK_EVERY_MS = 3000;

export function usePairing(reload: () => Promise<Device[] | null>) {
  const [open, setOpen] = useState(false);
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [invite, setInvite] = useState<Invite | null>(null);
  /** How the last invite ended: the paired device's name, or that nobody used it in time. */
  const [outcome, setOutcome] = useState<{ paired: string } | "expired" | null>(null);
  const before = useRef<ReadonlySet<string>>(new Set());

  function close() {
    setOpen(false);
    setInvite(null);
    setPassword("");
    setCode("");
    setError(null);
  }

  function start() {
    setOutcome(null);
    setOpen(true);
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      // read again, or a device paired elsewhere since would be taken for the new one
      const now = await reload();
      if (!now) return; // the section says why
      before.current = new Set(now.map((device) => device.id));
      setInvite(await inviteDevice(password, code));
      setPassword("");
      setCode("");
    } catch (failure) {
      setError(failure);
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    if (!invite) return;
    let timer = 0;
    let stopped = false;
    async function check(expiresAt: string) {
      const paired = (await reload())?.find((device) => !before.current.has(device.id));
      if (stopped) return;
      const expired = Date.now() >= Date.parse(expiresAt);
      if (paired || expired) {
        setOutcome(paired ? { paired: paired.name } : "expired");
        close();
      } else {
        wait(expiresAt);
      }
    }
    function wait(expiresAt: string) {
      timer = window.setTimeout(() => void check(expiresAt), CHECK_EVERY_MS);
    }
    wait(invite.expires_at);
    return () => {
      stopped = true;
      window.clearTimeout(timer);
    };
  }, [invite, reload]);

  return { open, password, setPassword, code, setCode, busy, error, invite, outcome, start, close, submit };
}
