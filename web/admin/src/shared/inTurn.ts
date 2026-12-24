// Changes to one record run one after another, so their answers can't arrive out of order.

const turns = new Map<string, Promise<unknown>>();

/**
 * Runs `change` once every earlier change to the same `record` has been answered. Each answer is
 * the whole record and replaces the one on screen, so two changes sent together could otherwise
 * be answered out of order and leave the older record showing.
 */
export function inTurn<T>(record: string, change: () => Promise<T>): Promise<T> {
  const mine = (turns.get(record) ?? Promise.resolve()).then(change, change);
  const settled = mine.then(
    () => undefined,
    () => undefined,
  );
  turns.set(record, settled);
  void settled.then(() => {
    if (turns.get(record) === settled) turns.delete(record);
  });
  return mine;
}
