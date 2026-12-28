// The two E2E servers: one for the flows, one with a fixed data set for the screenshots. Each
// has its own database and data directory under target/, and writes what the tests need to know
// (address, admin credentials) to a JSON file there.

import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const REPOSITORY = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const TARGET = join(REPOSITORY, "target");

/** `CLAVREN_E2E_PORT` moves both servers, so two checkouts can run their tests at once. */
const FIRST_PORT = Number(process.env.CLAVREN_E2E_PORT ?? 8091);

export type ServerName = "flows" | "rendered";
export type ServerSpec = {
  port: number;
  url: string;
  database: string;
  dataDir: string;
  infoFile: string;
  stateFile: string;
  /** A second admin, for the tests where another admin signs in in another tab. */
  otherAdmin: boolean;
  /** Keys sell through a stand-in payment provider (`--fake-payments`): the checkout page is the
   * purchase's own return page. */
  fakePayments: boolean;
};

function spec(name: ServerName, port: number, otherAdmin: boolean, fakePayments: boolean): ServerSpec {
  return {
    port,
    otherAdmin,
    fakePayments,
    url: `http://127.0.0.1:${port}`,
    database: `clavren_e2e_${name}`,
    dataDir: join(TARGET, `e2e-${name}-data`),
    infoFile: join(TARGET, `e2e-${name}.json`),
    stateFile: join(TARGET, `e2e-${name}-credentials.json`),
  };
}

export const SERVERS: Record<ServerName, ServerSpec> = {
  flows: spec("flows", FIRST_PORT, true, true),
  // no second admin: its creation would show in the screenshots' audit log; no payment provider,
  // so the screenshots show selling online as not set up
  rendered: spec("rendered", FIRST_PORT + 1, false, false),
};

/** What e2e_server prints when it is ready. */
export type ServerInfo = {
  url: string;
  username: string;
  password: string;
  secret: string;
  recovery_codes: string[];
  frozen_at: string;
  other: { username: string; password: string; recovery_codes: string[] } | null;
};
