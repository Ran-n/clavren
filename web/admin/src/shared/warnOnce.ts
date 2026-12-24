// One console warning per page load for each thing that couldn't be done, so a blocked browser
// storage is visible without filling the console.

const warned = new Set<string>();

export function warnOnce(key: string, message: string, error?: unknown): void {
  if (warned.has(key)) return;
  warned.add(key);
  console.warn(message, error);
}
