/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 01:28:11.643451
+ Revised: 	2026/12/29 01:37:02.974225
*/

// A question about the ticked rows, such as "Delete 3 licences?". It goes away as soon as the selection
// changes, so what is done is always what is ticked; once confirmed it stays until it is done.

import { useState } from "react";
import { reportLate } from "./lateFailures";
import { sameSelection, useLatest, type Selection } from "./selection";

export function useSelectionQuestion<Q>(selection: Selection) {
  const [asked, setAsked] = useState<{ about: Selection; question: Q } | null>(null);
  const [answering, setAnswering] = useState(false);
  const latest = useLatest(selection);
  const question = asked && (answering || sameSelection(asked.about, selection)) ? asked.question : null;

  async function answer(work: (question: Q) => Promise<void>): Promise<void> {
    if (!asked || question === null || answering) return;
    setAnswering(true);
    try {
      await work(question);
      setAsked(null);
    } catch (failure) {
      // the question is about to go, and what it would show with it
      if (!sameSelection(asked.about, latest.current)) reportLate(failure);
      throw failure;
    } finally {
      setAnswering(false);
    }
  }

  return { question, answering, ask: (about: Q) => setAsked({ about: selection, question: about }), answer, cancel: () => setAsked(null) };
}
