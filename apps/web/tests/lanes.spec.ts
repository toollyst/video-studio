import { expect, type Locator, type Page, test } from "@playwright/test";
import { call } from "./help/kept.ts";

const BOX = "pl_01kdvdna0ae00800000000000a";
const BALL = "pl_01kdvdna0be00800000000000b";
const FLICKS = 705_600_000;
const NEW = { take: `tk_${"0".repeat(26)}`, layer: `ly_${"0".repeat(26)}` };

type Key = { own: number; v: number | number[]; shape: string };
/** The keys of a value as they are written, each with its moment in seconds. */
async function keys(page: Page, field = "at.s", of = BOX) {
  const { all } = JSON.parse(await call(page, "value.overTime", { of, t: 0 }));
  const row = all.find((one: { field: string }) => one.field === field);
  return ((row?.keys ?? []) as Key[]).map(({ own, v, shape }) => {
    return { t: own / FLICKS, v: [v].flat()[0], shape };
  });
}
const short = async (page: Page, field?: string, of?: string) =>
  (await keys(page, field, of)).map(({ t, v }) => [t, v]);
/** How fast it comes to each point and leaves it, as somebody said it. */
const paces = async (page: Page) =>
  JSON.parse(await call(page, "motion.legs", { placement: BOX })).points.map(
    ({ arrive, leave }: { arrive: unknown; leave: unknown }) => [arrive, leave],
  );

const undo = (page: Page) => page.getByRole("button", { name: "Undo", exact: true }).first();
const fold = (page: Page, name: string) => page.getByRole("button", { name: `Lines of ${name}` });
const lane = (page: Page, field: string, of = BOX) =>
  page.locator(`[data-lanes="${of}"] [data-lane="${field}"]`);
const key = (page: Page, name: string | RegExp) => page.getByRole("button", { name });

async function open(page: Page) {
  // All of the lines at once.
  await page.setViewportSize({ width: 1280, height: 1500 });
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(page.locator(`[data-moves="${BOX}"] [data-bar]`)).toHaveCount(1);
}
/** Its size is 1 at the beginning, 2 after a second, and 1 after two. */
async function sized(page: Page) {
  for (const [t, v] of [
    [0, 1],
    [1, 2],
    [2, 1],
  ]) {
    const said = { of: BOX, field: "at.s", t: (t ?? 0) * FLICKS, v: [v, v, v], ...NEW };
    await call(page, "motion.setValueKey", said);
  }
}

/** Takes something by its middle so many pixels to the side and down. */
async function drag(page: Page, what: Locator, [x, y]: [number, number], hold?: string) {
  await what.scrollIntoViewIfNeeded();
  const box = await what.boundingBox();
  if (!box) throw new Error("it is not there");
  const [x0, y0] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x0, y0);
  await page.mouse.down();
  if (hold) await page.keyboard.down(hold);
  await page.mouse.move(x0 + 5 * Math.sign(x), y0 + 5 * Math.sign(y));
  await page.mouse.move(x0 + x, y0 + y, { steps: 5 });
  await expect(page.locator("[data-lane] > output")).toBeVisible();
  await page.mouse.up();
  if (hold) await page.keyboard.up(hold);
  await expect(page.locator("[data-lane] > output")).toHaveCount(0);
}

test("a row unfolds into lines, and a hand moves what somebody said on them", async ({
  page,
}, info) => {
  test.setTimeout(120_000);
  await open(page);
  await sized(page);
  await fold(page, "Box").click();
  await expect(lane(page, "speed").locator("b")).toContainText("km/h");
  const size = lane(page, "at.s");
  await expect(size.locator("small")).toHaveText("1 to 2");
  await expect(size.locator("[data-key]")).toHaveCount(3);
  await expect(size.locator("path")).toHaveCount(2);
  await page.screenshot({ path: info.outputPath("lanes.png") });

  // To another moment and another value at once, as one step.
  const second = ((await size.boundingBox())?.width ?? 0) / 4;
  await drag(page, key(page, "Size 2 at 00:00:01:00"), [second / 2, 20]);
  await expect
    .poll(() => short(page))
    .toEqual([
      [0, 1],
      [1.5, 1.5],
      [2, 1],
    ]);
  await undo(page).click();
  await expect
    .poll(() => short(page))
    .toEqual([
      [0, 1],
      [1, 2],
      [2, 1],
    ]);

  // It does not go past the next one, and only up and down it stays at its moment.
  await drag(page, key(page, "Size 2 at 00:00:01:00"), [second * 2, 0]);
  const [, far] = await short(page);
  expect(far?.[0]).toBeGreaterThan(1.9);
  expect(far?.[0]).toBeLessThan(2);
  await undo(page).click();
  await drag(page, key(page, "Size 2 at 00:00:01:00"), [9, -20], "Shift");
  await expect
    .poll(() => short(page))
    .toEqual([
      [0, 1],
      [1, 2.5],
      [2, 1],
    ]);
  await expect(size.locator("small")).toHaveText("1 to 2.5");
  await undo(page).click();

  // As if nothing had been.
  const box = await key(page, "Size 2 at 00:00:01:00").boundingBox();
  if (!box) throw new Error("it is not there");
  await page.mouse.move(box.x + 5, box.y + 5);
  await page.mouse.down();
  await page.mouse.move(box.x + 60, box.y + 30, { steps: 4 });
  await expect(page.locator("[data-lane] > output")).toBeVisible();
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect
    .poll(() => short(page))
    .toEqual([
      [0, 1],
      [1, 2],
      [2, 1],
    ]);

  // A diamond in the row takes everything along that is said then.
  await fold(page, "Box").click();
  await expect(lane(page, "at.s")).toHaveCount(0);
  const row = page.locator(`[data-moves="${BOX}"]`);
  const mark = row.getByRole("button", { name: "Key at 00:00:01:00" });
  const at = await mark.boundingBox();
  if (!at) throw new Error("it is not there");
  await page.mouse.move(at.x + at.width / 2, at.y + at.height / 2);
  await page.mouse.down();
  await page.mouse.move(at.x + second * 0.5 + at.width / 2 + 4, at.y + 5, { steps: 5 });
  await expect(row.locator("output")).toHaveText("00:00:01:12");
  await page.mouse.up();
  await expect
    .poll(() => short(page))
    .toEqual([
      [0, 1],
      [1.5, 2],
      [2, 1],
    ]);
});

test("a handle is pulled as often as somebody wants, and a box takes keys of several lines", async ({
  page,
}) => {
  await open(page);
  await sized(page);
  const turned = { of: BOX, field: "turn.y", t: FLICKS, v: 40, ...NEW };
  await call(page, "motion.setValueKey", turned);
  await fold(page, "Box").click();
  const size = lane(page, "at.s");
  await size.scrollIntoViewIfNeeded();
  await size.locator("[data-key]").nth(1).click();
  const grips = size.locator("[data-grip]");
  await expect(grips).toHaveCount(2);
  // Nothing that is written there is chosen by that, or the browser would drag it the next time.
  for (const [nth, x, y] of [
    [1, 30, 10],
    [1, 10, -5],
    [0, -15, 10],
    [1, 8, 8],
  ] as const) {
    const was = await grips.nth(nth).boundingBox();
    await drag(page, grips.nth(nth), [x, y]);
    await expect
      .poll(async () => {
        const is = await grips.nth(nth).boundingBox();
        return [is, was].every(Boolean) && Math.round((is?.x ?? 0) - (was?.x ?? 0));
      })
      .toBe(x);
  }
  expect(await page.evaluate(() => `${getSelection()}`)).toBe("");

  const both = [size, lane(page, "turn.y")];
  const boxes = await Promise.all(both.map((one) => one.boundingBox()));
  const [a, b] = boxes.sort((a, b) => (a?.y ?? 0) - (b?.y ?? 0));
  if (!a || !b) throw new Error("no lines");
  const at = (seconds: number) => a.x + (a.width * seconds) / 4;
  await page.mouse.move(at(1.4), a.y + 2);
  await page.mouse.down();
  await page.mouse.move(at(0.6), b.y + b.height - 2, { steps: 5 });
  await page.mouse.up();
  for (const one of both) {
    await expect(one.locator("[data-key][aria-pressed=true]")).toHaveCount(1);
  }
});

test("with Ctrl one more key is chosen, and one less", async ({ page }) => {
  await open(page);
  await sized(page);
  await fold(page, "Box").click();
  const names = ["Size 1 at 00:00:00:00", "Size 2 at 00:00:01:00", "Size 1 at 00:00:02:00"];
  const all = names.map((name) => lane(page, "at.s").getByRole("button", { name, exact: true }));
  const are = async (...chosen: boolean[]) => {
    for (const [i, is] of chosen.entries())
      await expect(all[i] as Locator).toHaveAttribute("aria-pressed", String(is));
  };
  await all[1]?.click();
  await are(false, true, false);
  await all[2]?.click({ modifiers: ["Control"] });
  await are(false, true, true);
  await all[0]?.click({ modifiers: ["Control"] });
  await are(true, true, true);
  await all[2]?.click({ modifiers: ["Control"] });
  await are(true, true, false);
  await all[0]?.click();
  await are(true, false, false);
});

test("the speed of a path is pulled up and down where it comes to a point", async ({ page }) => {
  test.setTimeout(90_000);
  await open(page);
  await fold(page, "Box").click();
  const speed = lane(page, "speed");
  // At the beginning it only leaves and at the end it only comes.
  await expect(speed.locator("[data-key]").first()).toBeVisible();
  const before = await paces(page);
  const middle = speed.getByRole("button", { name: /at 00:00:02:00$/ }).first();
  await drag(page, middle, [0, -8]);
  await expect.poll(async () => (await paces(page))[1]).not.toEqual(before[1]);
  const [, [arrive, leave]] = await paces(page);
  expect(typeof arrive).toBe("number");
  expect(leave).toBe(arrive);
  await undo(page).click();
  await expect.poll(() => paces(page)).toEqual(before);
  await middle.click();
  await page.getByRole("combobox", { name: "How fast" }).selectOption("slow");
  await expect.poll(async () => (await paces(page))[1]).toEqual(["slow", "slow"]);
});

test("chosen keys are bent, copied and taken away", async ({ page }, info) => {
  test.setTimeout(120_000);
  await open(page);
  await sized(page);
  await fold(page, "Box").click();
  const size = lane(page, "at.s");
  await key(page, "Size 2 at 00:00:01:00").click();
  await expect(page.locator("[data-grip]")).toHaveCount(2);
  await page.getByRole("combobox", { name: "Goes on", exact: true }).selectOption("line");
  await expect.poll(async () => (await keys(page))[1]?.shape).toBe("line");
  // A handle makes a line that goes where a hand wants it.
  await drag(page, page.locator('[data-grip="out"]'), [20, -10]);
  await expect.poll(async () => (await keys(page))[1]?.shape).toBe("free");
  await drag(page, page.locator('[data-grip="in"]'), [-20, -10]);
  await expect.poll(async () => (await keys(page))[0]?.shape).toBe("free");
  await page.screenshot({ path: info.outputPath("bent.png") });

  // A box takes several, and all of them go together.
  const place = await size.boundingBox();
  if (!place) throw new Error("it is not there");
  await page.mouse.move(place.x + place.width * 0.18, place.y + 3);
  await page.mouse.down();
  await page.mouse.move(place.x + place.width * 0.6, place.y + place.height - 1, { steps: 4 });
  await page.mouse.up();
  await expect(size.locator('[data-key][aria-pressed="true"]')).toHaveCount(2);
  await drag(page, key(page, "Size 1 at 00:00:02:00"), [place.width / 8, 0]);
  await expect
    .poll(() => short(page))
    .toEqual([
      [0, 1],
      [1.5, 2],
      [2.5, 1],
    ]);

  // Onto something else, at the moment on screen.
  await page.getByRole("button", { name: "Copy keys" }).click();
  await call(page, "motion.setValueKey", { of: BALL, field: "at.s", t: 0, v: [3, 3, 3], ...NEW });
  await page.getByLabel("Frame", { exact: true }).fill("12");
  await page.keyboard.press("Enter");
  await fold(page, "Ball").click();
  const there = page.locator(`[data-lanes="${BALL}"]`);
  await there.getByRole("button", { name: "Paste keys here" }).click();
  await expect
    .poll(() => short(page, "at.s", BALL))
    .toEqual([
      [0, 3],
      [0.5, 2],
      [1.5, 1],
    ]);

  await lane(page, "at.s", BALL).locator("[data-key]").last().click();
  // The same without a button: once more at the moment to which that press went, and away again.
  await page.keyboard.press("ControlOrMeta+c");
  await page.keyboard.press("ControlOrMeta+v");
  await expect
    .poll(() => short(page, "at.s", BALL))
    .toEqual([
      [0, 3],
      [0.5, 2],
      [1.5, 1],
    ]);
  await lane(page, "at.s", BALL).locator("[data-key]").last().click();
  await page.keyboard.press("Delete");
  await expect
    .poll(() => short(page, "at.s", BALL))
    .toEqual([
      [0, 3],
      [0.5, 2],
    ]);
});

test("a line has as much room as somebody wants", async ({ page }) => {
  await open(page);
  await sized(page);
  await fold(page, "Box").click();
  const size = lane(page, "at.s");
  await expect(size.locator("small")).toHaveText("1 to 2");
  await size.hover();
  await page.keyboard.down("Alt");
  await page.mouse.wheel(0, 300);
  await page.keyboard.up("Alt");
  await expect(size.locator("small")).not.toHaveText("1 to 2");
  await size.getByRole("button", { name: "Show all of Size" }).click();
  await expect(size.locator("small")).toHaveText("1 to 2");
  await call(page, "view.setLane", { placement: BOX, field: "at.s", low: 0, high: 4 });
  await expect(size.locator("small")).toHaveText("0 to 4");
});
