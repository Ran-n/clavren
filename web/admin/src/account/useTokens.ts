/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:10.119641
+ Revised: 	2026/12/29 01:12:15.717872
*/

// The list of API tokens: loaded with the page, and kept up to date with what is made and revoked.

import { useCallback, useEffect, useState } from "react";
import { listTokens, makeToken, revokeToken, type ApiToken, type NewToken } from "./tokenApi";

export function useTokens() {
  const [tokens, setTokens] = useState<ApiToken[] | null>(null);
  const [error, setError] = useState<unknown>(null);

  const load = useCallback(async () => {
    try {
      setTokens(await listTokens());
      setError(null);
    } catch (failure) {
      setError(failure);
    }
  }, []);

  useEffect(() => void load(), [load]);

  /** Makes one and gives its text, to show once. */
  async function make(request: NewToken): Promise<string> {
    const made = await makeToken(request);
    setTokens((current) => current && [...current, made.token]);
    // without the list, one with only the new token would look complete
    if (!tokens) void load();
    return made.secret;
  }

  async function revoke(id: string) {
    await revokeToken(id);
    setTokens((current) => current?.filter((token) => token.id !== id) ?? null);
  }

  return { tokens, error, make, revoke };
}
