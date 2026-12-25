const KEY = "kopfkino.recent";
const MOST = 20;
/** Writing takes a browser about a millisecond, so it waits until what was done can be seen. */
const LATER = 500;

/** What was done and is not written yet, the newest first. */
let news: string[] = [];
let timer: ReturnType<typeof setTimeout> | undefined;

/** What was done last on this device, by the ids of the lines. The newest is the first. */
export function recent(): string[] {
  write();
  return kept();
}

export function did(id: string): void {
  news = [id, ...news.filter((one) => one !== id)];
  timer ??= setTimeout(write, LATER);
}

function kept(): string[] {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(kept) ? kept.filter((id) => typeof id === "string") : [];
  } catch {
    return [];
  }
}

function write(): void {
  clearTimeout(timer);
  timer = undefined;
  if (news.length === 0) return;
  // Another tab may have written since.
  const all = [...news, ...kept().filter((one) => !news.includes(one))];
  news = [];
  try {
    localStorage.setItem(KEY, JSON.stringify(all.slice(0, MOST)));
  } catch {
    // Some browsers do not let a page keep anything.
  }
}

// Not in the tests, which have no page.
globalThis.addEventListener?.("pagehide", write);
