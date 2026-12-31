import { expect, type Page, test } from "@playwright/test";
import { hash, howMany, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";
import { still } from "./help/still.ts";

test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const SCENE = "sc_01kdvdna02e008000000000002";
const BOX = "pl_01kdvdna0ae00800000000000a";
const BALL = "pl_01kdvdna0be00800000000000b";
const CAMERA = "pl_01kdvdna0ce00800000000000c";
type Point = [number, number, number];
type Spot = readonly [number, number];

const rows = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");
const chosen = (page: Page) => rows(page).and(page.locator("[aria-selected=true]"));
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const plan = (page: Page) => page.locator("[data-panel=plan] canvas");
const big = (page: Page) => page.locator("[data-panel=view] canvas");
const does = (page: Page, name: string) => page.locator(`[data-panel=plan] [data-do="${name}"]`);

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(plan(page)).toHaveAttribute("data-stamp", /^[1-9]/);
}

/** Once nothing changes there any more. */
const picture = async (page: Page, of = plan) => hash(await still(of(page)));

/** Everything that the plan shows from the start, as the engine says it. */
async function whole(page: Page): Promise<{ p: Point; across: number }> {
  return JSON.parse(await call(page, "view.plan", { scene: SCENE, aspect: 16 / 9 }));
}
const ball = async (page: Page): Promise<Point> =>
  JSON.parse(await call(page, "where", { placement: BALL, t: 0 })).p;

/** Where a place is seen then. */
function spotOf({ p, across }: { p: Point; across: number }, at: Point): Spot {
  return [0.5 + (at[0] - p[0]) / across, 0.5 + ((at[2] - p[2]) / across) * (16 / 9)];
}

async function on(page: Page, [x, y]: Spot, [right, down]: Spot = [0, 0], of = plan) {
  const box = await of(page).boundingBox();
  if (!box) throw new Error("there is no picture");
  await page.mouse.move(box.x + box.width * x + right, box.y + box.height * y + down);
  return box.width;
}
async function drag(page: Page, from: Spot, by: Spot, button: "left" | "middle" | "right") {
  const width = await on(page, from);
  await page.mouse.down({ button });
  await on(page, from, [by[0] / 2, by[1] / 2]);
  await on(page, from, by);
  await page.mouse.up({ button });
  return width;
}

test("what is taken in the plan is chosen, and goes with the hand as high as it is", async ({
  page,
}) => {
  await open(page);
  const all = await whole(page);
  const before = await ball(page);
  const at = spotOf(all, before);
  const steps = await howMany(history(page));
  await on(page, at);
  await expect(page.locator("[data-below]")).toHaveText(/Ball · top$/);
  await page.mouse.down();
  await page.mouse.up();
  await expect(chosen(page)).toHaveText(["Ball"]);
  await expect(history(page)).toHaveCount(steps);

  // The line around it is there by now.
  const filmed = await picture(page, big);
  // Only now does it go with the hand, and not the plan with it.
  await page.waitForTimeout(450);
  const width = await drag(page, at, [30, 45], "left");
  await expect(history(page)).toHaveCount(steps + 1);
  const after = await ball(page);
  const meters = all.across / width;
  for (const [i, way] of [30 * meters, 0, 45 * meters].entries()) {
    expect(Math.abs((after[i] ?? 0) - (before[i] ?? 0) - way)).toBeLessThan(meters / 2);
  }
  // It is where the hand let go of it.
  await on(page, at, [30, 45]);
  await expect(page.locator("[data-below]")).toHaveText(/^\s*Ball/);
  await expect(async () => expect(await picture(page, big)).not.toBe(filmed)).toPass();
  await does(page, "plan.fit").first().click();
  await call(page, "history.undo");
  expect(await ball(page)).toEqual(before);
  expect(await picture(page, big)).toBe(filmed);
});

test("the points of a path are taken in the plan too", async ({ page }) => {
  await open(page);
  const all = await whole(page);
  await rows(page).filter({ hasText: "Box" }).click();
  // The same ones are in both pictures.
  const points = page.locator("[data-panel=plan] [data-point]");
  await expect(points).toHaveCount(3);
  await expect(page.locator("[data-panel=view] [data-point]")).toHaveCount(3);
  const steps = await howMany(history(page));
  const second = async (): Promise<Spot> => {
    const [mark, box] = [
      await points.nth(1).locator("rect").boundingBox(),
      await plan(page).boundingBox(),
    ];
    if (!mark || !box) throw new Error("there is no point");
    const [x, y] = [mark.x + mark.width / 2, mark.y + mark.height / 2];
    return [(x - box.x) / box.width, (y - box.y) / box.height];
  };
  const places = async (): Promise<Point[]> => {
    const { paths } = JSON.parse(await call(page, "motion.path", { placements: [BOX] }));
    return paths[0].points.map(({ p }: { p: Point }) => p);
  };
  const [before, from] = [await places(), await second()];
  const width = await drag(page, from, [30, -20], "left");
  await expect(history(page)).toHaveCount(steps + 1);
  await expect.poll(async () => (await second())[0] - from[0]).toBeCloseTo(30 / width, 2);
  const [after, meters] = [await places(), all.across / width];
  for (const [n, was] of before.entries()) {
    const way = n === 1 ? [30 * meters, 0, -20 * meters] : [0, 0, 0];
    for (const [i, x] of was.entries()) {
      expect(Math.abs((after[n]?.[i] ?? 0) - x - (way[i] ?? 0))).toBeLessThan(meters / 2);
    }
  }
});

/** How many points there have the color of lines that show where things go, or of what is after. */
async function blue(page: Page, of = plan, after = false): Promise<number> {
  const style = "[data-spin] { visibility: hidden }";
  const file = (await of(page).screenshot({ style })).toString("base64");
  const look = async ([file, after]: [string, boolean]) => {
    const bytes = Uint8Array.from(atob(file), (letter) => letter.charCodeAt(0));
    const picture = await createImageBitmap(new Blob([bytes]));
    const pen = new OffscreenCanvas(picture.width, picture.height).getContext("2d");
    pen?.drawImage(picture, 0, 0);
    const { data = [] } = pen?.getImageData(0, 0, picture.width, picture.height) ?? {};
    let count = 0;
    for (let i = 0; i < data.length; i += 4)
      if ((data[i + (after ? 1 : 2)] ?? 0) - (data[i] ?? 0) > (after ? 45 : 90)) count += 1;
    return count;
  };
  return page.evaluate(look, [file, after] as [string, boolean]);
}

test("where everything goes is seen in the plan, and over what is filmed for who wants it", async ({
  page,
}) => {
  await open(page);
  // Nothing is chosen. The box goes about 25 meters, and the camera nowhere yet.
  await expect.poll(() => blue(page)).toBeGreaterThan(80);
  const [box, filmed] = [await blue(page), await blue(page, big)];
  const ids = ["pt", "pt", "ly", "tk"].map(
    (kind, n) => `${kind}_0000000000000000000000000${n + 1}`,
  );
  const [point, start, layer, take] = ids;
  const at = { t: 2_822_400_000, p: [-15, 3, 14] };
  const goes = { placement: CAMERA, ...at, point, start, layer, take };
  expect(await call(page, "motion.setPointAt", goes)).toContain("changed");
  await expect.poll(() => blue(page)).toBeGreaterThan(box + 40);
  await call(page, "history.undo");
  await expect.poll(() => blue(page)).toBe(box);

  const steps = await howMany(history(page));
  const all = page.getByRole("button", { name: "All paths" });
  await expect(all).toHaveAttribute("aria-pressed", "false");
  await all.click();
  await expect(all).toHaveAttribute("aria-pressed", "true");
  await expect.poll(() => blue(page, big)).toBeGreaterThan(filmed + 300);
  await all.click();
  await expect.poll(() => blue(page, big)).toBe(filmed);
  await expect(history(page)).toHaveCount(steps);

  // What is chosen says when it is at its points, and how high that is.
  await rows(page).filter({ hasText: "Box" }).click();
  const points = page.locator("[data-panel=plan] [data-point] text");
  await expect(points.first()).toHaveText(/0\.00 s · 0\.70 m high$/);
  await expect(page.locator("[data-panel=view] [data-point] text").first()).toHaveText("");
});

test("what moves is seen some frames before and after", async ({ page }) => {
  await open(page);
  // What comes after has this color in both pictures, and nothing else has.
  const after = (of = plan) => blue(page, of, true);
  const [none, filmed] = [await after(), await after(big)];
  const [was, steps] = [await picture(page, big), await howMany(history(page))];
  await page.getByRole("button", { name: "Before and after" }).click();
  await expect.poll(() => after()).toBeGreaterThan(none + 60);
  const three = await after();
  await page.getByLabel("Times").fill("8");
  await page.getByLabel("Times").press("Enter");
  await expect.poll(() => after()).toBeGreaterThan(three + 60);
  await page.getByLabel("Every so many frames").fill("10");
  await page.getByLabel("Every so many frames").press("Enter");
  await expect.poll(() => after(big)).not.toBe(filmed);
  // The ball stands, so of it there is nothing.
  await rows(page).filter({ hasText: "Ball" }).click();
  await expect.poll(() => after()).toBeLessThan(none + 20);
  await rows(page)
    .filter({ hasText: "Ball" })
    .click({ modifiers: ["Control"] });
  await page.getByRole("button", { name: "Before and after" }).click();
  await expect.poll(() => after(big)).toBe(filmed);
  expect(await picture(page, big)).toBe(was);
  await expect(history(page)).toHaveCount(steps);
});

test("a number beside a button can be typed anew, and says why it cannot be one", async ({
  page,
}) => {
  await open(page);
  await page.getByRole("button", { name: "Before and after" }).click();
  const says = page.getByRole("alert");
  for (const [name, was, typed, is] of [
    ["Times", "3", "5", "5"],
    ["Every so many frames", "6", "12", "12"],
  ] as const) {
    const field = page.getByLabel(name, { exact: true });
    await field.click();
    await expect(field).toHaveValue(was);
    await page.keyboard.press("End");
    await page.keyboard.press("Backspace");
    await expect(field).toHaveValue("");
    await page.keyboard.type(typed);
    await page.keyboard.press("Enter");
    await expect(field).toHaveValue(is);
    await expect(says).toHaveCount(0);
    // None of these leaves its first digits there.
    for (const wrong of ["999", "2.5", "1e9"]) {
      await field.fill(wrong);
      await expect(says).toHaveCount(0);
      await page.keyboard.press("Enter");
      await expect(says).toContainText(`"${name}" is a whole number from 1 to`);
      await expect(field).toHaveValue(is);
      await field.fill(is);
      await field.fill("7");
      await page.keyboard.press("Escape");
      await expect(field).toHaveValue(is);
      await field.fill("2*4");
      await page.keyboard.press("Enter");
      await expect(field).toHaveValue("8");
      await expect(says).toHaveCount(0);
      await field.fill(is);
      await page.keyboard.press("Enter");
      await expect(field).toHaveValue(is);
    }
    await field.fill(typed);
    await expect(says).toHaveCount(0);
  }
});

test("a hand draws the plan, makes it wider, turns it and cuts it", async ({ page }) => {
  await open(page);
  const all = await whole(page);
  const at = spotOf(all, await ball(page));
  const filmed = await picture(page, big);
  const first = await picture(page);
  const steps = await howMany(history(page));
  const below = page.locator("[data-below]");

  // What was under the hand still is.
  await drag(page, at, [40, 60], "middle");
  await expect(below).toHaveText(/Ball/);
  await page.mouse.wheel(0, -800);
  const near = await picture(page);
  expect(near).not.toBe(first);
  await on(page, at, [44, 64]);
  await expect(below).toHaveText(/Ball/);
  await does(page, "plan.fit").first().click();
  await expect(async () => expect(await picture(page)).toBe(first)).toPass();

  // From the side, and back to what was seen before.
  const side = does(page, "plan.turn");
  await drag(page, [0.5, 0.5], [30, 0], "middle");
  const drawn = await picture(page);
  await side.click();
  await expect(side).toHaveAttribute("aria-pressed", "true");
  const tilted = await picture(page);
  expect(tilted).not.toBe(drawn);
  await drag(page, [0.5, 0.5], [60, 20], "right");
  expect(await picture(page)).not.toBe(tilted);
  await side.click();
  await expect(side).toHaveAttribute("aria-pressed", "false");
  await expect(async () => expect(await picture(page)).toBe(drawn)).toPass();
  await does(page, "plan.fit").first().click();

  // The floor is lower than that, and the ball is higher.
  const cut = does(page, "plan.cut");
  await cut.fill("5cm");
  await cut.press("Enter");
  await expect(cut).toHaveValue("0.05");
  await on(page, [at[0] + 0.001, at[1]]);
  await expect(below).toHaveText(/Ball · /);
  await expect(async () => expect(await picture(page)).not.toBe(first)).toPass();
  await cut.fill("");
  await cut.press("Enter");
  await expect(async () => expect(await picture(page)).toBe(first)).toPass();

  // All of that is in no project, and in no other picture.
  await expect(history(page)).toHaveCount(steps);
  expect(await picture(page, big)).toBe(filmed);
});

test("a camera is moved in the plan, where all have their names", async ({ page }) => {
  await open(page);
  const over = page.locator("[data-panel=plan] [data-marks]");
  await expect(over.locator("[data-sees]")).toHaveCount(2);
  // Those that lie together make room, and the floor comes last.
  await expect(over.getByText("Camera A")).toBeVisible();
  await expect(over.getByText("Ball")).toBeVisible();
  await expect(over.locator("[data-ruler]")).toHaveText("10 m");
  const films = over.locator(`[data-sees="${CAMERA}"]`);
  await expect(films).toHaveAttribute("fill", "rgb(255 170 0)");
  await expect(
    over.locator("[data-sees]").and(page.locator('[fill="rgb(255 170 0)"]')),
  ).toHaveCount(1);
  const filmed = await picture(page, big);
  const steps = await howMany(history(page));
  const placed = async (): Promise<Point> =>
    JSON.parse(await call(page, "where", { placement: CAMERA, t: 0 })).p;
  const middle = async (): Promise<Spot> => {
    const [dot, box] = [
      await over.locator(`[data-dot-of="${CAMERA}"]`).boundingBox(),
      await plan(page).boundingBox(),
    ];
    if (!dot || !box) throw new Error("the camera is not there");
    const [x, y] = [dot.x + dot.width / 2, dot.y + dot.height / 2];
    return [(x - box.x) / box.width, (y - box.y) / box.height];
  };
  const [all, before, at] = [await whole(page), await placed(), await middle()];
  const said = spotOf(all, before);
  for (const i of [0, 1] as const) expect(at[i]).toBeCloseTo(said[i], 3);

  await on(page, at);
  await page.mouse.down();
  await page.mouse.up();
  await expect(chosen(page)).toHaveText([/^Camera A/]);
  await expect(history(page)).toHaveCount(steps);
  await page.waitForTimeout(450);
  const width = await drag(page, at, [24, -16], "left");
  await expect(history(page)).toHaveCount(steps + 1);
  const [after, meters] = [await placed(), all.across / width];
  for (const [i, way] of [24 * meters, 0, -16 * meters].entries()) {
    expect(Math.abs((after[i] ?? 0) - (before[i] ?? 0) - way)).toBeLessThan(meters / 2);
  }
  // Its dot went along, and what it films is something else.
  await expect.poll(async () => (await middle())[0] - at[0]).toBeCloseTo(24 / width, 2);
  await expect(async () => expect(await picture(page, big)).not.toBe(filmed)).toPass();

  // What is over the plan is over no other picture.
  await expect(page.locator("[data-marks]")).toHaveCount(1);
  await page.keyboard.press("v");
  await expect(page.locator("[data-panel=view] [data-marks]")).toHaveCount(1);
  await expect(page.locator("[data-marks]")).toHaveCount(1);
  await expect(page.locator("[data-panel=view] [data-sees]")).toHaveCount(2);

  // The next shot has another camera, also while it plays.
  const orange = page.locator('[data-sees][fill="rgb(255 170 0)"]');
  await expect(orange).toHaveAttribute("data-sees", CAMERA);
  await page.getByRole("button", { name: "Play" }).click();
  await expect(orange).not.toHaveAttribute("data-sees", CAMERA);
  await expect(orange).toHaveCount(1);
});

test("the plan can be the big picture, in every room for itself", async ({ page }) => {
  await open(page);
  const first = await picture(page);
  const what = async (one: string, other: string) => {
    await expect(big(page)).toHaveAttribute("data-what", one);
    await expect(plan(page)).toHaveAttribute("data-what", other);
  };
  await what("filmed", "above");
  await page.keyboard.press("v");
  await what("above", "filmed");
  const at = spotOf(await whole(page), await ball(page));
  await on(page, at, [0, 0], big);
  await page.mouse.down();
  await page.mouse.up();
  await expect(chosen(page)).toHaveText(["Ball"]);
  // So near that hardly anything else is seen.
  await page.keyboard.press("f");
  await on(page, [0.3, 0.5], [0, 0], big);
  await expect(page.locator("[data-below]")).toHaveText(/Ball/);
  await page.getByRole("button", { name: "Move", exact: true }).click();
  await what("filmed", "above");
  await page.getByRole("button", { name: "Place", exact: true }).click();
  await what("above", "filmed");
  await page.keyboard.press("v");
  await what("filmed", "above");
  await does(page, "plan.fit").first().click();
  await rows(page)
    .filter({ hasText: "Ball" })
    .click({ modifiers: ["Control"] });
  await expect(chosen(page)).toHaveCount(0);
  await expect(async () => expect(await picture(page)).toBe(first)).toPass();
});
