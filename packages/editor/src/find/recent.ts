const KEY = "kopfkino.recent";
const MOST = 20;

/** What was done last on this device, by the ids of the lines. The newest is the first. */
export function recent(): string[] {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(kept) ? kept.filter((id) => typeof id === "string") : [];
  } catch {
    return [];
  }
}

export function did(id: string): void {
  try {
    const all = [id, ...recent().filter((one) => one !== id)];
    localStorage.setItem(KEY, JSON.stringify(all.slice(0, MOST)));
  } catch {
    // Some browsers do not let a page keep anything.
  }
}
