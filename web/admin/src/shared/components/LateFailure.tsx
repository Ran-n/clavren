/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 01:28:11.613561
+ Revised: 	2026/12/29 01:48:42.174272
*/

// "Something you asked for earlier didn't go through", with why (see lateFailures.ts).

import { useEffect } from "react";
import { dismissLate, useLateFailure } from "../lateFailures";
import { describe } from "../errors";
import { Button } from "./Button";

export function LateFailure() {
  const failure = useLateFailure();
  // another admin's session starts without it, also when it came while nobody was signed in
  useEffect(() => {
    dismissLate();
    return dismissLate;
  }, []);
  if (!failure) return null;
  return (
    <div className="notice notice--error" role="alert">
      <span>What you confirmed before didn't go through. {describe(failure)}</span>{" "}
      <Button size="small" onClick={dismissLate}>
        Dismiss
      </Button>
    </div>
  );
}
