const KEY = "kopfkino.example";

/** Whether the example was opened by itself on this device before. */
export function wasShown(): boolean {
  try {
    return localStorage.getItem(KEY) !== null;
  } catch {
    return false;
  }
}

export function setShown(): void {
  try {
    localStorage.setItem(KEY, "seen");
  } catch {
    // Some browsers do not let a page keep anything. Then it is shown again.
  }
}
