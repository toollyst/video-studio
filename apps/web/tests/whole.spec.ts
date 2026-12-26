import { expect, type Page, test } from "@playwright/test";
import { call } from "./kept.ts";

test.use({ viewport: { width: 1601, height: 1600 } });

let errors: string[] = [];
test.beforeEach(({ page }) => {
  errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
});
test.afterEach(() => expect(errors).toEqual([]));

const FLOOR = "pl_01kdvdna09e008000000000009";
const BALL = "pl_01kdvdna0be00800000000000b";
const CAMERA = "pl_01kdvdna0ce00800000000000c";
const SECOND = 705_600_000;

const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
async function enter(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await field(page, name).press("Enter");
}
async function open(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-do="play.toggle"]')).toHaveText("Play");
}
const choose = (page: Page, name: string) =>
  page
    .getByRole("tree", { name: "In this scene" })
    .getByRole("treeitem", { name, exact: true })
    .click();

/** Where something is after so many seconds. */
async function where(page: Page, placement: string, seconds: number): Promise<number[]> {
  const args = { placements: [placement], t: seconds * SECOND };
  const { all }: { all: { p: number[] }[] } = JSON.parse(await call(page, "where", args));
  return all[0]?.p ?? [];
}
/** It is at each of these places after so many seconds, to a millimeter. */
async function goes(page: Page, placement: string, all: Record<number, number[]>) {
  await expect(async () => {
    for (const [seconds, p] of Object.entries(all)) {
      const is = await where(page, placement, Number(seconds));
      const far = Math.hypot(...p.map((x, i) => x - (is[i] ?? 9e9)));
      expect(far, `${seconds}: ${is} ${p}`).toBeLessThan(0.001);
    }
  }).toPass({ timeout: 10_000 });
}

test("a motion is copied to others, turned around, mirrored, made longer and taken away", async ({
  page,
}, info) => {
  await open(page);
  const both = async () => {
    const all = [];
    for (const id of [FLOOR, BALL]) for (const t of [0, 1, 9]) all.push(await where(page, id, t));
    return all;
  };
  const first = await both();

  await choose(page, "Box");
  await press(page, "Copy motion");
  await expect(page.getByText("Copied: Box", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Paste onto these" })).toBeDisabled();
  await field(page, "Onto Ball").check();
  await field(page, "Onto Floor").check();
  await page.screenshot({ path: info.outputPath("whole.png") });
  await press(page, "Paste onto these");
  // The box goes 10 m to the right and 2 m to the front, and then as far again and 4 m back.
  await goes(page, BALL, { 0: [3, 1, -4], 2: [13, 1, -2], 4: [23, 1, -6] });
  await goes(page, FLOOR, { 0: [0, 0, 0], 2: [10, 0, 2], 4: [20, 0, -2] });

  await choose(page, "Ball");
  await press(page, "Reverse");
  await goes(page, BALL, { 0: [23, 1, -6], 2: [13, 1, -2], 4: [3, 1, -4] });
  await choose(page, "Floor");
  await press(page, "Mirror left and right");
  await goes(page, FLOOR, { 0: [0, 0, 0], 2: [-10, 0, 2], 4: [-20, 0, -2] });

  await choose(page, "Ball");
  await enter(page, "Length %", "200");
  await goes(page, BALL, { 0: [23, 1, -6], 4: [13, 1, -2], 8: [3, 1, -4] });
  await expect(field(page, "Length %")).toHaveValue("100");
  await enter(page, "Motion later by", "1s");
  await goes(page, BALL, { 0: [23, 1, -6], 1: [23, 1, -6], 5: [13, 1, -2], 9: [3, 1, -4] });

  await enter(page, "Frame", "48");
  const here = await where(page, BALL, 2);
  await press(page, "Clear: stay here");
  await goes(page, BALL, { 0: here, 2: here, 9: here });
  await press(page, "Paste: same place");
  await goes(page, BALL, { 0: [-10, 0.7, 0], 4: [10, 0.7, -2] });
  await press(page, "Clear: back to the start");
  await goes(page, BALL, { 0: here, 9: here });

  // All of it back.
  for (let n = 0; n < 8; n++) await press(page, "Undo");
  await expect(async () => {
    expect(await both()).toEqual(first);
  }).toPass({ timeout: 10_000 });
});

test("what another one cannot have is said until the next command", async ({ page }) => {
  await open(page);
  const ids = { take: `tk_${"0".repeat(26)}`, layer: `ly_${"0".repeat(26)}` };
  for (const [field, v] of [
    ["body.lens", 50],
    ["body.sensor", [30, 20]],
  ]) {
    const key = { of: CAMERA, field, t: 0, v, ...ids };
    expect(await call(page, "motion.setValueKey", key)).toContain("changed");
  }
  await choose(page, "Camera A (camera)");
  await press(page, "Copy motion");
  // One says two things of the same sort. All of that goes away with the next command.
  const says = page.getByRole("status").filter({ hasText: "it has no" });
  for (const name of ["Ball", "Box", "Floor"]) {
    await choose(page, name);
    await press(page, "Paste: start here");
    await expect(says).toHaveText([
      `${name}: it has no "body.lens"`,
      `${name}: it has no "body.sensor"`,
    ]);
  }
  await press(page, "Undo");
  await expect(says).toHaveCount(0);
});

test("a new layer on what stands begins where another one stands", async ({ page }, info) => {
  await open(page);
  await choose(page, "Floor");
  await press(page, "New layer");
  for (const [t, x] of [
    [0, 5],
    [SECOND, 9],
  ]) {
    const point = { placement: FLOOR, t, p: [x, 0, 0], point: `pt_${"0".repeat(25)}${t ? 1 : 2}` };
    expect(await call(page, "motion.setPointAt", point)).toContain("changed");
  }
  await goes(page, FLOOR, { 0: [5, 0, 0], 1: [9, 0, 0] });
  await press(page, "Copy motion");
  await choose(page, "Ball");
  await press(page, "Paste: start here");
  await goes(page, BALL, { 0: [3, 1, -4], 1: [7, 1, -4] });
  await page.screenshot({ path: info.outputPath("adds.png") });
});
