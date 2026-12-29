/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:10.017740
+ Revised: 	2026/12/29 12:43:07.571157
*/

// The admin's API tokens: what each may see, when it was last used, revoking one and making another.

import { useState } from "react";
import { Button } from "../shared/components/Button";
import { ConfirmStrip } from "../shared/components/ConfirmStrip";
import { ErrorNotice, Loading } from "../shared/components/Notice";
import { formatDateTime, formatDay } from "../shared/format";
import { MakeToken } from "./MakeToken";
import type { ApiToken } from "./tokenApi";
import { useTokens } from "./useTokens";

function describeAccess(token: ApiToken): string {
  if (token.makes_changes) return "makes changes, sees personal data";
  return token.reads_personal_data ? "only reads, sees personal data" : "only reads, no personal data";
}

function TokenRow({ token, onRevoke }: { token: ApiToken; onRevoke: () => Promise<void> }) {
  const [revoking, setRevoking] = useState(false);
  return (
    <li className="device">
      <div className="device__what">
        <strong>{token.name}</strong>
        <span className="muted">
          {describeAccess(token)} · made on {formatDay(token.created_at)} ·{" "}
          {token.last_used_at ? `last used ${formatDateTime(token.last_used_at)}` : "never used"}
        </span>
      </div>
      {revoking ? (
        <ConfirmStrip
          message={`Revoke ${token.name}? The program that uses it can't use this server from now on.`}
          confirmLabel="Revoke"
          onConfirm={onRevoke}
          onCancel={() => setRevoking(false)}
        />
      ) : (
        <Button size="small" onClick={() => setRevoking(true)}>
          Revoke
        </Button>
      )}
    </li>
  );
}

export function TokensSection() {
  const { tokens, error, make, revoke } = useTokens();
  return (
    <section className="card account-card" aria-label="API tokens">
      <h2>API tokens</h2>
      <p className="muted">For programs that use this server for you, such as Claude through clavren-mcp. A token only reads and never sees a licence key, unless you let it make changes. None can touch your account, your devices, other tokens or updates.</p>
      <ErrorNotice error={error} />
      {!tokens && !error && <Loading />}
      {tokens?.length === 0 && <p>There are no tokens.</p>}
      {tokens && tokens.length > 0 && (
        <ul className="devices" aria-label="Tokens">
          {tokens.map((token) => (
            <TokenRow key={token.id} token={token} onRevoke={() => revoke(token.id)} />
          ))}
        </ul>
      )}
      <MakeToken make={make} />
    </section>
  );
}
