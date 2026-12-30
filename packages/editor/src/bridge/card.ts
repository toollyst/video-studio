/**
 * A graphics card that is gone always comes back, and this is how long to wait each time before
 * asking for it. A browser that saw it stop twice keeps it from the page for two minutes. The
 * last one is long, because the project itself can be what stops the card, for all other pages
 * as well.
 */
export const WAITS = [0, 0, 1000, 2000, 4000, 8000, 15_000, 30_000];
/** After so long it did come back, and the next time is a first time. */
export const BACK = 60_000;
