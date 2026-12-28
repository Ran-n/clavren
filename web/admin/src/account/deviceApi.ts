/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:11.395433
+ Revised: 	2026/12/28 15:17:11.395433
*/

// The admin's paired devices, as docs/api.md describes them.

import { api, get } from "../shared/api";

export type Device = {
  id: string;
  name: string;
  /** `android` or `windows`, or whatever a later app calls itself. */
  platform: string;
  created_at: string;
  /** Its last sign-in; null until the first. */
  last_used_at: string | null;
  current: boolean;
};

/** What pairs one device, shown once. */
export type Invite = { code: string; expires_at: string; address: string; qr_svg: string };

export const listDevices = async (): Promise<Device[]> => (await get<{ data: Device[] }>("/devices")).data;

/** An emptied name is sent as it is: the server says it is required. */
export const renameDevice = (id: string, name: string | null) => api<Device>("PATCH", `/devices/${id}`, { name: name ?? "" });

export const removeDevice = (id: string) => api<void>("DELETE", `/devices/${id}`);

export const inviteDevice = (password: string, code: string) => api<Invite>("POST", "/devices/invites", { password, code });

const PLATFORMS: Record<string, string> = { android: "Android", windows: "Windows" };

export function platformName(platform: string): string {
  return PLATFORMS[platform] ?? platform;
}
