/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:10.057886
+ Revised: 	2026/12/29 12:43:07.668809
*/

// The admin's API tokens, as docs/api.md describes them.

import { api, get } from "../shared/api";

export type ApiToken = {
  id: string;
  name: string;
  /** Whether it may see names, emails, notes and computers' names. */
  reads_personal_data: boolean;
  /** Whether it may change things; such a token always sees personal data. */
  makes_changes: boolean;
  created_at: string;
  /** Its last request, to the minute; null until the first. */
  last_used_at: string | null;
};

export type NewToken = { name: string; reads_personal_data: boolean; makes_changes: boolean; password: string; code: string };

/** A new token, and its text, which the server never shows again. */
export type MadeToken = { token: ApiToken; secret: string };

export const listTokens = async (): Promise<ApiToken[]> => (await get<{ data: ApiToken[] }>("/tokens")).data;

export const makeToken = (request: NewToken) => api<MadeToken>("POST", "/tokens", request);

export const revokeToken = (id: string) => api<void>("DELETE", `/tokens/${id}`);
