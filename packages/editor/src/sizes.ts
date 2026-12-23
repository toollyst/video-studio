/** How wide the panels at the sides are and how high the one at the bottom, in CSS pixels. */
export type Sizes = { left: number; right: number; bottom: number };

const USUAL: Sizes = { left: 237, right: 392, bottom: 268 };
const KEY = "kopfkino.sizes";

/** What this device remembers. */
export function remembered(): Sizes {
  try {
    const kept = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    const sizes = Object.entries(USUAL).map(([side, usual]) => {
      return [side, Number.isFinite(kept[side]) ? kept[side] : usual];
    });
    return within(Object.fromEntries(sizes));
  } catch {
    return USUAL;
  }
}

export function remember(sizes: Sizes): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(sizes));
  } catch {
    // Some browsers do not let a page keep anything. Then it begins the usual way next time.
  }
}

/** The same sizes, as far as a panel can still be used. A low window only shows less of it. */
export function within({ left, right, bottom }: Sizes): Sizes {
  const between = (low: number, is: number, high: number) => Math.max(low, Math.min(is, high));
  return {
    left: between(180, left, 360),
    right: between(320, right, 560),
    bottom: Math.max(120, bottom),
  };
}
