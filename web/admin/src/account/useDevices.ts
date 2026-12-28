/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:11.451712
+ Revised: 	2026/12/28 15:17:11.451712
*/

// The list of paired devices: loaded with the page, and again whenever something may have changed.

import { useCallback, useEffect, useState } from "react";
import { listDevices, removeDevice, renameDevice, type Device } from "./deviceApi";

export function useDevices() {
  const [devices, setDevices] = useState<Device[] | null>(null);
  const [error, setError] = useState<unknown>(null);

  /** The list as it is now; null when it couldn't be read, which the section then says. */
  const reload = useCallback(async (): Promise<Device[] | null> => {
    try {
      const fresh = await listDevices();
      setDevices(fresh);
      setError(null);
      return fresh;
    } catch (failure) {
      setError(failure);
      return null;
    }
  }, []);

  useEffect(() => void reload(), [reload]);

  async function rename(id: string, name: string | null) {
    const renamed = await renameDevice(id, name);
    setDevices((current) => current?.map((device) => (device.id === id ? renamed : device)) ?? null);
  }

  async function remove(id: string) {
    await removeDevice(id);
    setDevices((current) => current?.filter((device) => device.id !== id) ?? null);
  }

  return { devices, error, reload, rename, remove };
}
