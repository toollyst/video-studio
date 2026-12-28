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
    const end = () => {
      if (page.fullscreenElement) return;
      delete place.dataset.full;
      page.removeEventListener("fullscreenchange", end);
    };
    try {
      await place.requestFullscreen({ navigationUI: "hide" });
      page.addEventListener("fullscreenchange", end);
    } catch {
      // Then only the window is full of it.
    }
    return true;
  }
  if (page.fullscreenElement) await page.exitFullscreen().catch(() => {});
  if (now) delete now.dataset.full;
  return true;
}

const FULL = ".canvas[data-full]";
export const isFull = (page: Document) => page.querySelector(FULL) !== null;
