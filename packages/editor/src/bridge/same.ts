/**
 * `now`, but with the very objects of `before` wherever nothing in them is new, so that `===`
 * says what is. Neither is changed. Rows with an id are the same row wherever they stand.
 */
export function same<T>(before: unknown, now: T): T {
  return mixed(before, now) as T;
}

function mixed(before: unknown, now: unknown): unknown {
  if (Object.is(before, now)) return before;
  if (Array.isArray(before) && Array.isArray(now)) {
    const [old, ids] = [byIds(before), byIds(now)];
    const next = now.map((one, at) => mixed(old && ids ? old.get(one.id) : before[at], one));
    const isSame =
      next.length === before.length && next.every((one, at) => Object.is(one, before[at]));
    return isSame ? before : next;
  }
  if (!isPlain(before) || !isPlain(now)) return now;
  const names = Object.keys(now);
  const next = names.map((name) => [name, mixed(before[name], now[name])] as const);
  const isSame =
    names.length === Object.keys(before).length &&
    next.every(([name, one]) => Object.hasOwn(before, name) && Object.is(one, before[name]));
  return isSame ? before : Object.fromEntries(next);
}

/** Nothing when not all are rows, or two have the same id. */
function byIds(all: unknown[]): Map<string, unknown> | undefined {
  const rows = new Map<string, unknown>();
  for (const one of all) {
    if (!isPlain(one) || typeof one.id !== "string" || rows.has(one.id)) return undefined;
    rows.set(one.id, one);
  }
  return rows;
}

const isPlain = (is: unknown): is is Record<string, unknown> =>
  typeof is === "object" && is !== null && Object.getPrototypeOf(is) === Object.prototype;
