// The combobox's behaviour: which row is highlighted, the keys (↓/↑ move, Enter picks, Escape and
// Tab close), closing on a click elsewhere, keeping the highlight in view, and loading the next
// page as the list scrolls. What a row is and what it shows stay with the caller.

import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from "react";

/** Within this many pixels of the bottom, the next page is loaded. */
const LOAD_MORE_MARGIN = 100;

type ExtraRow = { key: string; content: ReactNode; onPick: () => void };

export type ComboboxProps<T> = {
  label: string;
  placeholder: string;
  /** What the list is of, for the chevron and the list's name: "customers". */
  noun: string;
  text: string;
  onText: (text: string) => void;
  open: boolean;
  onOpen: (open: boolean) => void;
  rows: T[];
  rowKey: (row: T) => string;
  renderRow: (row: T) => ReactNode;
  onPick: (row: T) => void;
  extraRow?: ExtraRow | null;
  loading: boolean;
  error: unknown;
  onRetry: () => void;
  more: boolean;
  onLoadMore: () => void;
  /** Shown when nothing is loading, nothing failed and there are no rows. */
  empty: ReactNode;
};

export type Choice = { key: string; pick: () => void; content: ReactNode };

/** A click anywhere else closes the list; the typed text stays. On the click, not the press: the
 * list is in the page's flow, and closing it on the press would move what was clicked. */
function useCloseOnOutsideClick(open: boolean, root: RefObject<HTMLDivElement | null>, onOpen: (open: boolean) => void) {
  useEffect(() => {
    if (!open) return;
    function onClick(event: MouseEvent) {
      if (!root.current?.contains(event.target as Node)) onOpen(false);
    }
    document.addEventListener("click", onClick);
    return () => document.removeEventListener("click", onClick);
  }, [open, onOpen, root]);
}

/** Moves the highlight with the arrows and handles Enter, Escape and Tab. */
function useComboboxKeys({ open, onOpen, active, choices, setHighlight }: {
  open: boolean;
  onOpen: (open: boolean) => void;
  active: number;
  choices: Choice[];
  setHighlight: (update: (current: number) => number) => void;
}) {
  function move(step: number) {
    if (!open) return onOpen(true);
    if (choices.length === 0) return;
    setHighlight((current) => (current < 0 ? (step > 0 ? 0 : choices.length - 1) : (current + step + choices.length) % choices.length));
  }

  return function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      move(event.key === "ArrowDown" ? 1 : -1);
    } else if (event.key === "Enter") {
      // a pick (or nothing yet), never the surrounding form's submit: typing a new name and
      // pressing Enter mustn't issue anything
      event.preventDefault();
      if (active >= 0) choices[active]?.pick();
    } else if (event.key === "Escape" && open) {
      event.stopPropagation(); // the first Escape closes the list; the next is the surrounding editor's
      onOpen(false);
    } else if (event.key === "Tab") {
      onOpen(false);
    }
  };
}

export function useCombobox<T>(props: ComboboxProps<T>) {
  const { open, onOpen, rows, rowKey, renderRow, onPick, extraRow, more, loading, onLoadMore } = props;
  const id = useId();
  const root = useRef<HTMLDivElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const [highlight, setHighlight] = useState(-1);
  const choices: Choice[] = [
    ...rows.map((row) => ({ key: rowKey(row), pick: () => onPick(row), content: renderRow(row) })),
    ...(extraRow ? [{ key: extraRow.key, pick: extraRow.onPick, content: extraRow.content }] : []),
  ];
  const active = open && highlight >= 0 && highlight < choices.length ? highlight : -1;
  const optionId = (index: number) => `${id}-option-${index}`;

  useCloseOnOutsideClick(open, root, onOpen);
  useEffect(() => {
    if (active >= 0) document.getElementById(`${id}-option-${active}`)?.scrollIntoView({ block: "nearest" });
  }, [active, id]);

  function onScroll() {
    const list = popup.current;
    if (list && more && !loading && list.scrollHeight - list.scrollTop - list.clientHeight < LOAD_MORE_MARGIN) onLoadMore();
  }
  const onKeyDown = useComboboxKeys({ open, onOpen, active, choices, setHighlight });

  return { id, root, popup, choices, active, optionId, setHighlight, onScroll, onKeyDown };
}

export type ComboboxView = ReturnType<typeof useCombobox<unknown>>;
