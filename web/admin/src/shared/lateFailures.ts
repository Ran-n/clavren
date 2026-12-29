/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 01:28:11.584682
+ Revised: 	2026/12/29 12:43:09.298149
*/

// The failure of an action whose question, form or page is gone by the time the answer comes. Whoever
// asked can't show it any more, so the header does, until it is dismissed.

import { useEffect, useRef, useSyncExternalStore, type RefObject } from "react";

let latest: unknown = null;
const listeners = new Set<() => void>();

function set(failure: unknown): void {
  latest = failure;
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Has the header say that something asked earlier didn't go through. */
export const reportLate = (failure: unknown): void => set(failure);
export const dismissLate = (): void => set(null);
export const useLateFailure = (): unknown => useSyncExternalStore(subscribe, () => latest);

/** Whether the component is still on the page, for what finishes later. */
export function useOnPage(): RefObject<boolean> {
  const onPage = useRef(true);
  useEffect(() => {
    onPage.current = true;
    return () => void (onPage.current = false);
  }, []);
  return onPage;
}

/** `show` for a failure while the component is on the page; the header says it once it is gone. */
export function useFailure(show: (failure: unknown) => void): (failure: unknown) => void {
  const onPage = useOnPage();
  return (failure) => (onPage.current ? show(failure) : reportLate(failure));
}
