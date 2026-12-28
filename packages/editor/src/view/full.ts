/** Hears when somebody ends it by a key of the browser. */
let ending: AbortController | undefined;

/**
 * Shows nothing but the picture that is filmed, on the whole screen, or ends that. Where a browser
 * does not allow it, the picture fills the window. Gives nothing when there is no such picture.
 */
export async function showFull(page: Document, on?: boolean): Promise<true | undefined> {
  const now = page.querySelector<HTMLElement>(FULL);
  if (on ?? !now) {
    const canvas = page.querySelector('canvas[data-what="filmed"]');
    const place = canvas?.closest<HTMLElement>(".canvas");
    if (!place) return undefined;
    if (now) return true;
    place.dataset.full = "";
    // The end of the last time can be heard only now, and is not that of this one.
    ending?.abort();
    ending = new AbortController();
    const { signal } = ending;
    const end = () => {
      if (!page.fullscreenElement) delete place.dataset.full;
    };
    try {
      await place.requestFullscreen({ navigationUI: "hide" });
      if (!signal.aborted) page.addEventListener("fullscreenchange", end, { signal });
    } catch {
      // Then only the window is full of it.
    }
    return true;
  }
  ending?.abort();
  if (page.fullscreenElement) await page.exitFullscreen().catch(() => {});
  if (now) delete now.dataset.full;
  return true;
}

const FULL = ".canvas[data-full]";
export const isFull = (page: Document) => page.querySelector(FULL) !== null;
