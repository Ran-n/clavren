/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:11.337788
+ Revised: 	2026/12/28 15:17:11.337788
*/

// The admin's paired devices: rename one in place, remove one, pair another.

import { useState } from "react";
import { Button } from "../shared/components/Button";
import { ConfirmStrip } from "../shared/components/ConfirmStrip";
import { InlineText } from "../shared/components/InlineText";
import { ErrorNotice, Loading } from "../shared/components/Notice";
import { formatDateTime, formatDay } from "../shared/format";
import { platformName, type Device } from "./deviceApi";
import { PairDevice } from "./PairDevice";
import { useDevices } from "./useDevices";

const MAX_NAME = 100;

type RowProps = {
  device: Device;
  onRename: (name: string | null) => Promise<void>;
  onRemove: () => Promise<void>;
};

function DeviceRow({ device, onRename, onRemove }: RowProps) {
  const [removing, setRemoving] = useState(false);
  return (
    <li className="device">
      <div className="device__what">
        <InlineText label={`name of ${device.name}`} value={device.name} maxLength={MAX_NAME} onSave={onRename} />
        <span className="muted">
          {platformName(device.platform)} · paired on {formatDay(device.created_at)} · {device.last_used_at ? `last used ${formatDateTime(device.last_used_at)}` : "never used"}
        </span>
      </div>
      {removing ? (
        <ConfirmStrip
          message={`Remove ${device.name}? It is signed out at once and gets no more alerts. To use it again, pair it again.`}
          confirmLabel="Remove"
          onConfirm={onRemove}
          onCancel={() => setRemoving(false)}
        />
      ) : (
        <Button size="small" onClick={() => setRemoving(true)}>
          Remove
        </Button>
      )}
    </li>
  );
}

export function DevicesSection() {
  const { devices, error, reload, rename, remove } = useDevices();
  return (
    <section className="card account-card" aria-label="Devices">
      <h2>Devices</h2>
      <p className="muted">Phones and computers with the Clavren admin app, which sign in with a key of their own instead of your password.</p>
      <ErrorNotice error={error} />
      {!devices && !error && <Loading />}
      {devices?.length === 0 && <p>No device is paired.</p>}
      {devices && devices.length > 0 && (
        <ul className="devices" aria-label="Paired devices">
          {devices.map((device) => (
            <DeviceRow key={device.id} device={device} onRename={(name) => rename(device.id, name)} onRemove={() => remove(device.id)} />
          ))}
        </ul>
      )}
      <PairDevice devices={devices} reload={reload} />
    </section>
  );
}
