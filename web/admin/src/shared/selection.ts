// Row selection for a table: the ticked rows, or every row matching the filters less the ones
// unticked since, so "select all" stays true as the list grows. Cleared when the filters change.

import { useCallback, useEffect, useRef, useState, type RefObject } from "react";

export type Selection = {
  ids: Set<string>;
  /** Every row matching the filter, not only the ones ticked... */
  allMatching: boolean;
  /** ...but these, unticked since. */
  excluded: Set<string>;
  /** Whether the row `id` is ticked. */
  has: (id: string) => boolean;
  toggle: (id: string) => void;
  setPage: (ids: string[], selected: boolean) => void;
  selectAllMatching: () => void;
  /** Unticks one row. */
  untick: (id: string) => void;
  /** Forgets rows that are gone from the list. */
  drop: (ids: string[]) => void;
  clear: () => void;
};

/** Whether nothing was ticked, unticked or cleared between the two: a question asked about one selection must not be answered for another. */
export function sameSelection(a: Selection, b: Selection): boolean {
  return a.ids === b.ids && a.allMatching === b.allMatching && a.excluded === b.excluded;
}

/** The selection as it is now, for what finishes after it may have changed. */
export function useLatest(selection: Selection): RefObject<Selection> {
  const latest = useRef(selection);
  useEffect(() => void (latest.current = selection));
  return latest;
}

/** Ticked rows; cleared whenever `scope` (the filters) changes. */
export function useSelection(scope: string): Selection {
  const [ids, setIds] = useState<Set<string>>(new Set());
  const [allMatching, setAllMatching] = useState(false);
  const [excluded, setExcluded] = useState<Set<string>>(new Set());
  const [shownScope, setShownScope] = useState(scope);
  if (shownScope !== scope) {
    setShownScope(scope);
    setIds(new Set());
    setAllMatching(false);
    setExcluded(new Set());
  }
  const flip = (id: string) => (current: Set<string>) => {
    const next = new Set(current);
    if (!next.delete(id)) next.add(id);
    return next;
  };
  // under "all matching", unticking a row excludes it, so every other matching row stays chosen
  const toggle = useCallback((id: string) => (allMatching ? setExcluded(flip(id)) : setIds(flip(id))), [allMatching]);
  const setPage = useCallback(
    (page: string[], selected: boolean) => {
      const apply = (add: boolean) => (current: Set<string>) => {
        const next = new Set(current);
        page.forEach((id) => (add ? next.add(id) : next.delete(id)));
        return next;
      };
      if (allMatching) setExcluded(apply(!selected));
      else setIds(apply(selected));
    },
    [allMatching],
  );
  const has = useCallback((id: string) => (allMatching ? !excluded.has(id) : ids.has(id)), [allMatching, excluded, ids]);
  const selectAllMatching = useCallback(() => {
    setAllMatching(true);
    setExcluded(new Set());
  }, []);
  const drop = useCallback((gone: string[]) => {
    const without = (current: Set<string>) => (gone.some((id) => current.has(id)) ? new Set([...current].filter((id) => !gone.includes(id))) : current);
    // the unticked ones stay so: one of them that is still there must not come back ticked
    setIds(without);
  }, []);
  const untick = useCallback((id: string) => {
    if (allMatching) setExcluded((current) => new Set(current).add(id));
    else drop([id]);
  }, [allMatching, drop]);
  const clear = useCallback(() => {
    setIds(new Set());
    setAllMatching(false);
    setExcluded(new Set());
  }, []);
  return { ids, allMatching, excluded, has, toggle, setPage, selectAllMatching, untick, drop, clear };
}
