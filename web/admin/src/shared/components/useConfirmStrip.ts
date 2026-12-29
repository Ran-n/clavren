// The confirmation strip's state: the optional reason, the typed word and the ticked box that
// gate Confirm, the busy and error state of the confirm, and where the keyboard goes when it closes.

import { useEffect, useRef, useState, type KeyboardEvent, type RefObject } from "react";
import { describe } from "../errors";
import { focusIfLost } from "../hooks";
import { reportLate, useOnPage } from "../lateFailures";

type Options = {
  confirmLabel: string;
  confirmWord?: string;
  acknowledge?: unknown;
  onConfirm: (reason: string | null) => Promise<void>;
  onCancel: () => void;
};

/** When the strip closes, the keyboard goes back to where it was: the button that opened it (named
 * like the strip's own Confirm, "Delete", "Revoke"), else the first control there. */
function useFocusHomeOnClose(strip: RefObject<HTMLDivElement | null>, confirmLabel: string): void {
  useEffect(() => {
    // what holds the strip: the button that opened it is there (again) once the strip is gone
    const home = strip.current?.parentElement ?? null;
    return () =>
      void requestAnimationFrame(() => {
        const opener = [...(home?.querySelectorAll<HTMLElement>("button:not(:disabled)") ?? [])].find((button) => button.textContent?.trim() === confirmLabel);
        focusIfLost(opener ?? home);
      });
    // the label a strip opens with is the one its opener has
  }, []);
}

export function useConfirmStrip({ confirmLabel, confirmWord, acknowledge, onConfirm, onCancel }: Options) {
  const [reason, setReason] = useState("");
  const [typed, setTyped] = useState("");
  const [ticked, setTicked] = useState(false);
  const untyped = confirmWord !== undefined && typed !== confirmWord;
  const withTick = acknowledge !== undefined && acknowledge !== null;
  const unticked = withTick && !ticked;
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const strip = useRef<HTMLDivElement>(null);
  const onPage = useOnPage();
  useFocusHomeOnClose(strip, confirmLabel);
  // Confirm is disabled while it works, which takes the keyboard away: a failure gives it to
  // Cancel, so Escape still cancels
  useEffect(() => {
    if (error) focusIfLost(strip.current?.querySelector<HTMLElement>(".confirm-strip__actions > button:last-child") ?? null);
  }, [error]);

  async function confirm(reasonText: string) {
    setBusy(true);
    setError(null);
    try {
      await onConfirm(reasonText.trim() || null);
    } catch (failure) {
      if (!onPage.current) return reportLate(failure);
      setError(describe(failure));
      setBusy(false);
    }
  }

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape" && !busy) {
      event.stopPropagation();
      onCancel();
    }
  }

  return { strip, reason, setReason, typed, setTyped, ticked, setTicked, untyped, withTick, unticked, busy, error, confirm: () => confirm(reason), onKeyDown };
}
