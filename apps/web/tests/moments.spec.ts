import { expect, type Page, test } from "@playwright/test";
import { call } from "./help/kept.ts";

const BOX = "pl_01kdvdna0ae00800000000000a";
const FLICKS = 705_600_000;

const row = (page: Page, id = BOX) => page.locator(`[data-moves="${id}"]`);
const undo = (page: Page) => page.getByRole("button", { name: "Undo", exact: true }).first();
type Point = { t: number; stay: number };
/** When it is at each point in the scene, in seconds. */
async function times(page: Page, placement = BOX): Promise<number[]> {
  const { points } = JSON.parse(await call(page, "motion.legs", { placement }));
  return points.map(({ t }: Point) => t / FLICKS);
}
const stay = async (page: Page) =>
  JSON.parse(await call(page, "motion.legs", { placement: BOX })).points[1].stay / FLICKS;

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(row(page).locator("[data-bar]")).toHaveCount(1);
}

/** Takes something by its middle, or `at` a part of it, so many pixels to the side. */
async function hold(page: Page, what: ReturnType<typeof row>, by: number, at = 0.5) {
  // The timeline is low, and how much of it is seen depends on how wide the letters are.
  await what.scrollIntoViewIfNeeded();
  const box = await what.boundingBox();
  if (!box) throw new Error("it is not there");
  const [x, y] = [box.x + box.width * at, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  // It begins after four pixels.
  await page.mouse.move(x + 5 * Math.sign(by), y);
  await page.mouse.move(x + by, y, { steps: 5 });
}
async function letGo(page: Page) {
  await page.mouse.up();
  await expect(page.locator(".rows output")).toHaveCount(0);
}
/** How many pixels a second of the film is wide. */
const second = async (page: Page) => ((await row(page).boundingBox())?.width ?? 0) / 4;

test("a bar takes all that something does along, and its ends make that longer", async ({
  page,
}, info) => {
  test.setTimeout(60_000);
  await open(page);
  const wide = await second(page);
  const bar = row(page).locator("[data-bar]");
  // Not at the cut after 2.5 seconds, and not near anything else.
  await hold(page, bar, wide * 0.75, 0.2);
  await expect(row(page).locator("output")).toHaveText("00:00:00:18");
  await page.screenshot({ path: info.outputPath("held.png") });
  await letGo(page);
  await expect.poll(() => times(page)).toEqual([0.75, 2.75, 4.75]);
  await expect(row(page)).toHaveAttribute("data-chosen", "true");
  await undo(page).click();
  await expect.poll(() => times(page)).toEqual([0, 2, 4]);

  // As if nothing had been.
  await hold(page, bar, wide, 0.2);
  await expect(row(page).locator("output")).toBeVisible();
  await page.keyboard.press("Escape");
  await letGo(page);
  await expect.poll(() => times(page)).toEqual([0, 2, 4]);
  await expect(row(page)).toHaveAttribute("data-chosen", "true");

  // The end is seen in the film, and the beginning stays.
  await page.getByRole("button", { name: "All of the scene" }).click();
  await expect(row(page).locator('[data-end="end"]')).toBeVisible();
  await hold(page, row(page).locator('[data-end="end"]'), -wide);
  await letGo(page);
  await expect.poll(() => times(page)).toEqual([0, 1.5, 3]);
  await undo(page).click();
  await expect.poll(() => times(page)).toEqual([0, 2, 4]);
  await hold(page, row(page).locator('[data-end="start"]'), wide * 2);
  await letGo(page);
  await expect.poll(() => times(page)).toEqual([2, 3, 4]);
});

test("a hand meets what is near, unless somebody does not want that", async ({ page }, info) => {
  test.setTimeout(90_000);
  await open(page);
  const wide = await second(page);
  const mark = row(page).getByRole("button", { name: "Is there at 00:00:02:00" });
  // The second shot begins after 2.5 seconds, and a frame is several pixels wide here.
  await hold(page, mark, wide * 0.5 + 6);
  await expect(page.locator(".list [data-met]")).toBeVisible();
  await page.screenshot({ path: info.outputPath("met.png") });
  await letGo(page);
  await expect.poll(() => times(page)).toEqual([0, 2.5, 4.5]);
  await undo(page).click();
  await expect.poll(() => times(page)).toEqual([0, 2, 4]);

  // With Alt only this one goes, and it never comes to the one after it.
  await page.keyboard.down("Alt");
  await hold(page, mark, wide * 3);
  await letGo(page);
  await page.keyboard.up("Alt");
  await expect.poll(async () => (await times(page))[1]).toBeCloseTo(3.999, 6);
  expect((await times(page))[2]).toBe(4);
  await undo(page).click();
  await expect.poll(() => times(page)).toEqual([0, 2, 4]);

  // Nor before the one that is there earlier. Nobody says no to that.
  await hold(page, mark, -wide * 3);
  await letGo(page);
  await expect.poll(async () => (await times(page))[1]).toBeCloseTo(0.001, 6);
  expect((await times(page))[2]).toBeCloseTo(2.001, 6);
  await expect(page.locator("main > [role=alert]")).toHaveCount(0);
  await undo(page).click();
  await expect.poll(() => times(page)).toEqual([0, 2, 4]);

  // Without snapping there are only frames, and with Alt and Shift not even these.
  await page.getByRole("button", { name: "Meet other moments" }).click();
  await hold(page, mark, wide * 0.5 + 7.5);
  await expect(page.locator(".list [data-met]")).toHaveCount(0);
  await letGo(page);
  const [, frame = 0] = await times(page);
  expect(frame).toBeGreaterThan(2.5);
  expect(frame * 24).toBeCloseTo(Math.round(frame * 24), 6);
  await undo(page).click();
  await page.keyboard.down("Alt");
  await page.keyboard.down("Shift");
  await hold(page, mark, wide * 0.3 + 0.4);
  await letGo(page);
  await page.keyboard.up("Shift");
  await page.keyboard.up("Alt");
  const [, free = 0, last = 0] = await times(page);
  expect(Math.abs(free - 2.3)).toBeLessThan(0.02);
  expect(last - free).toBeCloseTo(2, 6);
  await undo(page).click();
  await expect.poll(() => times(page)).toEqual([0, 2, 4]);

  // They can be held down on a bar before it is taken too. That is no box.
  await page.keyboard.down("Alt");
  await page.keyboard.down("Shift");
  await hold(page, row(page).locator("[data-bar]"), wide * 0.3 + 0.4, 0.2);
  await expect(page.locator("[data-box]")).toHaveCount(0);
  await letGo(page);
  await page.keyboard.up("Shift");
  await page.keyboard.up("Alt");
  await expect.poll(async () => (await times(page))[0]).not.toBe(0);
  const [first = 0, then = 0] = await times(page);
  expect(Math.abs(first - 0.3)).toBeLessThan(0.02);
  expect(then - first).toBeCloseTo(2, 6);
});

test("a box that begins at the lower edge takes what the hand drew over", async ({ page }) => {
  await page.setViewportSize({ width: 1366, height: 768 });
  await open(page);
  const args = { placements: [BOX], times: 2, by: [0, 0, 1], seed: `sd_${"9".padStart(26, "0")}` };
  await call(page, "placement.duplicate", args);
  const rows = page.locator("li[data-moves]");
  await expect(rows).toHaveCount(3);
  await page.keyboard.press("Escape");
  await expect(page.locator("li[data-moves][data-chosen]")).toHaveCount(0);
  // The last row stands right at the lower edge of what scrolls.
  const shown = () =>
    rows.last().evaluate((last) => {
      last.scrollIntoView({ block: "end" });
      let of = last.parentElement;
      while (of && of.scrollHeight <= of.clientHeight + 1) of = of.parentElement;
      return of?.scrollTop ?? 0;
    });
  const before = await shown();
  const [first, last] = [await rows.first().boundingBox(), await rows.last().boundingBox()];
  if (!first || !last) throw new Error("no rows");
  const x = last.x + last.width * 0.3;
  await page.keyboard.down("Shift");
  await page.mouse.move(x, last.y + last.height - 2);
  await page.mouse.down();
  await page.mouse.move(x + 80, first.y + 3, { steps: 12 });
  await page.waitForTimeout(300);
  expect((await rows.last().boundingBox())?.y).toBe(last.y);
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await expect(page.locator("li[data-moves][data-chosen]")).toHaveCount(3);
  expect(await shown()).toBe(before);
  // Nothing of the page is marked by that.
  expect(await page.evaluate(() => `${getSelection()}`)).toBe("");
});

test("how long it stays is pulled out of its mark", async ({ page }, info) => {
  test.setTimeout(60_000);
  await open(page);
  const { points } = JSON.parse(await call(page, "motion.legs", { placement: BOX }));
  await call(page, "motion.setStay", { placement: BOX, point: points[1].id, stay: FLICKS / 4 });
  const end = row(page).locator('[data-do="motion.setStay"]');
  await expect(end).toHaveCount(1);
  const wide = await second(page);
  await hold(page, end, wide / 8);
  await page.screenshot({ path: info.outputPath("stays.png") });
  await letGo(page);
  await expect.poll(() => stay(page)).toBeCloseTo(0.375, 6);
  await expect.poll(() => times(page)).toEqual([0, 2, 4.375]);
  // Less than nothing is nothing.
  await hold(page, end, -wide);
  await letGo(page);
  await expect.poll(() => stay(page)).toBe(0);
  await expect(end).toHaveCount(0);
  await expect.poll(() => times(page)).toEqual([0, 2, 4]);
});

test("several rows go together, as one step", async ({ page }, info) => {
  test.setTimeout(90_000);
  await open(page);
  const args = { placements: [BOX], times: 4, by: [0, 0, 1], seed: `sd_${"9".padStart(26, "0")}` };
  await call(page, "placement.duplicate", args);
  const rows = page.locator("li[data-moves]");
  await expect(rows).toHaveCount(5);
  const ids = await rows.evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.moves));
  const all = async (wanted: number[]) => {
    for (const id of ids) await expect.poll(() => times(page, id)).toEqual(wanted);
  };
  // A box over all of them, which begins on a bar.
  await page.locator(".wide.list").evaluate((list) => list.scrollIntoView({ block: "end" }));
  const list = await page.locator(".wide.list").boundingBox();
  if (!list) throw new Error("no rows");
  const [left, top] = [list.x + list.width * 0.3, list.y + 1];
  await page.mouse.move(left, top + 4.5 * 18);
  await page.keyboard.down("Shift");
  await page.mouse.down();
  await page.keyboard.up("Shift");
  await page.mouse.move(left + 60, top + 1, { steps: 4 });
  await expect(page.locator("[data-box]")).toBeVisible();
  await page.screenshot({ path: info.outputPath("box.png") });
  await page.mouse.up();
  await expect(page.locator("[data-box]")).toHaveCount(0);
  await expect(page.locator("li[data-moves][data-chosen]")).toHaveCount(5);
  // One is taken away from that, and comes to it again.
  for (const many of [4, 5]) {
    await page.keyboard.down("Control");
    await rows
      .nth(1)
      .locator("[data-bar]")
      .click({ position: { x: 200, y: 6 } });
    await page.keyboard.up("Control");
    await expect(page.locator("li[data-moves][data-chosen]")).toHaveCount(many);
  }

  const wide = await second(page);
  await hold(page, rows.nth(2).locator("[data-bar]"), wide * 0.75, 0.2);
  await page.screenshot({ path: info.outputPath("together.png") });
  await letGo(page);
  await all([0.75, 2.75, 4.75]);
  await undo(page).click();
  await all([0, 2, 4]);
});

test("a camera is taken by the bar of its shot, and something can begin before the film", async ({
  page,
}) => {
  test.setTimeout(60_000);
  await open(page);
  const wide = await second(page);
  await hold(page, row(page).locator("[data-bar]"), -wide / 2, 0.2);
  await letGo(page);
  await expect.poll(() => times(page)).toEqual([-0.5, 1.5, 3.5]);
  await undo(page).click();
  await expect.poll(() => times(page)).toEqual([0, 2, 4]);

  const [first, other] = ["pl_01kdvdna0ce00800000000000c", "pl_01kdvdna0de00800000000000d"];
  await call(page, "motion.paste", {
    from: BOX,
    to: [first, other],
    place: "start",
    seed: `sd_${"8".padStart(26, "0")}`,
  });
  const bars = page.getByRole("list", { name: "Cameras" }).locator("[data-bar]");
  await expect(bars.first()).toBeVisible();
  const again = await times(page, other);
  // The first shot looks through the first camera.
  await hold(page, bars.first(), wide * 0.75, 0.2);
  await letGo(page);
  await expect.poll(() => times(page, first)).toEqual([0.75, 2.75, 4.75]);
  expect(await times(page, other)).toEqual(again);
});
