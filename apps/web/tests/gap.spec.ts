import { expect, type Page, test } from "@playwright/test";
import { call } from "./help/kept.ts";

const BOX = "pl_01kdvdna0ae00800000000000a";
const FILM = "fi_01kdvdna01e008000000000001";
const SECOND = 705_600_000;

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const gap = (page: Page) => page.locator("[data-gap]");

/** When the box is somewhere, in seconds of the scene. */
async function times(page: Page): Promise<number[]> {
  const { points } = JSON.parse(await call(page, "motion.legs", { placement: BOX }));
  return points.map(({ t }: { t: number }) => t / SECOND);
}
async function lengths(page: Page): Promise<number[]> {
  const { shots } = JSON.parse(await call(page, "film.frames", { film: FILM }));
  return shots.map(({ frames }: { frames: number }) => frames);
}
async function toFrame(page: Page, n: number) {
  const field = page.getByLabel("Frame", { exact: true });
  await field.fill(String(n));
  await field.press("Enter");
  await field.blur();
}

test("a scene gets time in the middle, and a part of it is taken out", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  expect(await lengths(page)).toEqual([60, 36]);
  await toFrame(page, 24);
  await gap(page).locator("summary").click();
  const seconds = gap(page).getByLabel("Seconds");
  await seconds.fill("1");
  await seconds.press("Enter");

  // Somebody reads what it does before it is done.
  await expect(gap(page)).toContainText("24 frames more");
  await press(page, "Add time here");
  await expect.poll(() => lengths(page)).toEqual([84, 36]);
  expect(await times(page)).toEqual([0, 1, 3, 5]);

  // What is no whole number of frames becomes one, because only such a part can be taken out.
  await press(page, "Undo");
  await expect.poll(() => lengths(page)).toEqual([60, 36]);
  await toFrame(page, 24);
  await seconds.fill("0.7");
  await seconds.press("Enter");
  await expect(gap(page)).toContainText("17 frames more");
  await press(page, "Add time here");
  await expect.poll(() => lengths(page)).toEqual([77, 36]);
  expect((await times(page))[3]).toBeCloseTo(4 + 17 / 24, 8);
  await press(page, "Undo");
  await expect.poll(() => lengths(page)).toEqual([60, 36]);
  await seconds.fill("1");
  await seconds.press("Enter");
  await expect(gap(page)).toContainText("24 frames more");
  await press(page, "Add time here");
  await expect.poll(() => lengths(page)).toEqual([84, 36]);

  // The part is that of the film that is seen.
  await expect(gap(page).getByRole("button", { name: /^Take the part/ })).toBeDisabled();
  await toFrame(page, 24);
  await press(page, "Part from here");
  await toFrame(page, 47);
  await press(page, "Part to here");
  await expect(gap(page)).toContainText("24 frames less");
  await press(page, "Take the part out");
  await expect.poll(() => lengths(page)).toEqual([60, 36]);
  // Nothing is chosen any more, because something else is there now.
  await expect(gap(page).getByRole("button", { name: /^Take the part/ })).toBeDisabled();

  // A shot of which nothing would be left goes only when the button says so.
  await toFrame(page, 60);
  await press(page, "Part from here");
  await expect(gap(page)).toContainText("Nothing is left of");
  await press(page, "Take the part and these shots out");
  await expect.poll(async () => (await lengths(page)).filter((n) => n > 0)).toEqual([60]);
  await press(page, "Undo");
  await press(page, "Undo");
  await press(page, "Undo");
  await expect.poll(() => lengths(page)).toEqual([60, 36]);
  expect(await times(page)).toEqual([0, 2, 4]);
});
