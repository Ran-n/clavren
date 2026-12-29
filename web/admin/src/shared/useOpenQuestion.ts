/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 01:32:35.894056
+ Revised: 	2026/12/29 01:37:02.909488
*/

// The question or form open on one row of a page. An action can take a moment, and another row's may
// be opened meanwhile: when it finishes it closes only its own.

import { useCallback, useRef, useState } from "react";

const same = (one: unknown, other: unknown): boolean => JSON.stringify(one) === JSON.stringify(other);

export function useOpenQuestion<Q>() {
  const [open, setOpen] = useState<Q | null>(null);
  const latest = useRef<Q | null>(null);

  /** Asking again what is already being asked changes nothing: it may be on its way. */
  const show = useCallback((question: Q | null) => {
    if (same(latest.current, question)) return;
    latest.current = question;
    setOpen(question);
  }, []);

  /** Does what the open question asked. A failure is its strip's or form's to show. */
  async function answer(work: () => Promise<void>): Promise<void> {
    const about = latest.current;
    await work();
    if (same(latest.current, about)) show(null);
  }

  return { open, show, answer };
}
