/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:58:01.294287
+ Revised: 	2026/12/29 01:12:16.532179
*/

// A question about the ticked rows, such as "Delete 3 licences?". It goes away as soon as the selection
// changes, so what is done is always what is ticked; once confirmed it stays until it is done, and a
// failure is told on the page when the selection changed meanwhile.

import { useState } from "react";
import { sameSelection, useLatest, type Selection } from "./selection";

export function useSelectionQuestion<Q>(selection: Selection, onUnseen: (failure: unknown) => void) {
  const [asked, setAsked] = useState<{ about: Selection; question: Q } | null>(null);
  const [answering, setAnswering] = useState(false);
  const latest = useLatest(selection);
  const question = asked && (answering || sameSelection(asked.about, selection)) ? asked.question : null;

  async function answer(work: (question: Q) => Promise<void>): Promise<void> {
    if (!asked || question === null) return;
    setAnswering(true);
    try {
      await work(question);
      setAsked(null);
    } catch (failure) {
      if (sameSelection(asked.about, latest.current)) throw failure;
      setAsked(null);
      onUnseen(failure);
    } finally {
      setAnswering(false);
    }
  }

  return { question, answering, ask: (about: Q) => setAsked({ about: selection, question: about }), answer, cancel: () => setAsked(null) };
}
