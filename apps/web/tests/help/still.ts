import { expect, type Locator, type Page } from "@playwright/test";

/** What lies on the picture and is not of the film. */
export const LINES = "[data-panel=view] svg, .aiming, [data-panel=small]";

/**
 * A canvas as soon as nothing changes on it any more: no better picture is coming, and it looks
 * the same twice. So it does not matter how slow a machine is.
 */
export async function still(canvas: Locator, hidden?: string): Promise<Buffer> {
  const how = hidden ? { style: `${hidden} { visibility: hidden }` } : {};
  let last: Buffer | undefined;
  await expect(async () => {
    await expect(canvas).toHaveAttribute("data-coming", "0");
    const before = last;
    last = await canvas.screenshot(how);
    expect(before?.equals(last)).toBe(true);
  }).toPass({ intervals: [0, 50, 100, 250] });
  return last as Buffer;
}

/** The big picture, once it is still. */
export const film = (page: Page, hidden?: string) =>
  still(page.locator("[data-panel=view] canvas"), hidden);
