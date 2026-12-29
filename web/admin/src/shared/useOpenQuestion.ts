/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:58:01.251975
+ Revised: 	2026/12/29 01:12:16.470529
*/

// The question or form open on one row of a page. An action can take a moment, and another row's may
// be opened meanwhile: when it finishes it closes only its own, and a failure whose question is gone
// is told on the page instead of nowhere.

import { useCallback, useRef, useState } from "react";

export function useOpenQuestion<Q>(onUnseen: (failure: unknown) => void) {
  const [open, setOpen] = useState<Q | null>(null);
  const latest = useRef<Q | null>(null);

  const show = useCallback((question: Q | null) => {
    latest.current = question;
    setOpen(question);
  }, []);

  /** Does what the open question asked. */
  async function answer(work: () => Promise<void>): Promise<void> {
    const about = latest.current;
    try {
      await work();
    } catch (failure) {
      if (latest.current === about) throw failure;
      onUnseen(failure);
      return;
    }
    if (latest.current === about) show(null);
  }

  return { open, show, answer };
}
