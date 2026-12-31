import { expect, type Page, test } from "@playwright/test";
import { hash, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const SCENE = "sc_01kdvdna02e008000000000002";
type Point = [number, number, number];
type Spot = readonly [number, number];

const rows = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");
const chosen = (page: Page) => rows(page).and(page.locator("[aria-selected=true]"));
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const plan = (page: Page) => page.locator("[data-panel=plan] canvas");
const big = (page: Page) => page.locator("[data-panel=view] canvas");
const line = (page: Page, name: string) =>
  page.getByRole("list", { name: "Entities" }).getByRole("button", { name, exact: true });

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(plan(page)).toHaveAttribute("data-stamp", /^[1-9]/);
  await expect(page.locator("[data-panel=plan] [data-name]").first()).toBeVisible();
}

async function to(page: Page, picture: typeof plan, [x, y]: Spot) {
  const box = await picture(page).boundingBox();
  if (!box) throw new Error("there is no picture");
  await page.mouse.move(box.x + box.width * x, box.y + box.height * y, { steps: 4 });
}
async function take(page: Page, name: string) {
  await line(page, name).hover();
  await page.mouse.down();
}
/** Of what is chosen, which is only one. */
async function where(page: Page): Promise<Record<"p" | "middle" | "facing", Point>> {
  await expect(chosen(page)).toHaveCount(1);
  const placement = await chosen(page).getAttribute("data-row");
  return JSON.parse(await call(page, "where", { placement, t: 0 }));
}
/** The place on the floor that is there in the plan as it is from the start. */
async function planned(page: Page, [x, y]: Spot): Promise<Point> {
  const is = JSON.parse(await call(page, "view.plan", { scene: SCENE, aspect: 16 / 9 }));
  const { p, across } = is as { p: Point; across: number };
  return [p[0] + (x - 0.5) * across, 0, p[2] + ((y - 0.5) * across * 9) / 16];
}

test("something is dragged out of the library to where it should be", async ({ page }) => {
  await open(page);
  const [many, steps] = [await rows(page).count(), await history(page).count()];
  // In front of the camera of the shot.
  const spot: Spot = [0.6, 0.45];
  const goal = await planned(page, spot);
  const before = [hash(await big(page).screenshot()), hash(await plan(page).screenshot())];

  // It is seen in both pictures while the button is down.
  await take(page, "Ball (prop)");
  await to(page, plan, spot);
  await expect(rows(page)).toHaveCount(many + 1);
  await expect.poll(async () => hash(await big(page).screenshot())).not.toBe(before[0]);
  await expect.poll(async () => hash(await plan(page).screenshot())).not.toBe(before[1]);
  await expect(page.getByText("Alt: in the air")).toBeVisible();
  // And in none when the hand goes away again.
  await line(page, "Box (prop)").hover();
  await expect(rows(page)).toHaveCount(many);
  await to(page, plan, spot);
  await expect(rows(page)).toHaveCount(many + 1);
  await page.mouse.up();
  await expect(history(page)).toHaveCount(steps + 1);
  await expect(page.getByText("Alt: in the air")).toHaveCount(0);
  const { p } = await where(page);
  expect(Math.hypot(p[0] - goal[0], p[2] - goal[2])).toBeLessThan(0.02);
  // That is its middle, and its radius is one metre.
  expect(p[1]).toBeCloseTo(1, 3);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(rows(page)).toHaveCount(many);

  // In what is filmed it goes to what is seen there.
  const at: Spot = [0.3, 0.85];
  await take(page, "Box (prop)");
  await to(page, big, at);
  await expect(rows(page)).toHaveCount(many + 1);
  await page.mouse.up();
  const { p: stands } = await where(page);
  await page.keyboard.press("d");
  expect((await where(page)).p).toEqual(stands);
});

test("nothing is there when it is called off", async ({ page }) => {
  await open(page);
  const [many, steps] = [await rows(page).count(), await history(page).count()];
  for (const how of ["Escape", "away"]) {
    await take(page, "Ball (prop)");
    await to(page, plan, [0.4, 0.4]);
    await expect(rows(page)).toHaveCount(many + 1);
    if (how === "Escape") await page.keyboard.press("Escape");
    else await page.locator("[data-panel=library] h2").first().hover();
    await page.mouse.up();
    await expect(rows(page)).toHaveCount(many);
    await expect(page.getByText("Alt: in the air")).toHaveCount(0);
  }
  // A press alone only chooses it.
  await line(page, "Ball (prop)").click();
  await to(page, plan, [0.4, 0.4]);
  await page.waitForTimeout(300);
  await expect(rows(page)).toHaveCount(many);
  await expect(history(page)).toHaveCount(steps);
});

test("what is in hand is put there one after another", async ({ page }) => {
  await open(page);
  const [many, steps] = [await rows(page).count(), await history(page).count()];
  await page.getByLabel("turn ±").fill("90");
  await page.getByLabel("turn ±").press("Enter");
  await page.getByLabel("size ±").fill("20");
  await page.getByLabel("size ±").press("Enter");
  await line(page, "Box (prop)").click();
  await page.getByRole("button", { name: "Take in hand" }).click();
  await page.keyboard.down("Shift");
  const facing = new Set<string>();
  for (const [n, spot] of (
    [
      [0.2, 0.2],
      [0.35, 0.25],
      [0.2, 0.75],
    ] as const
  ).entries()) {
    await to(page, plan, spot);
    await expect(rows(page)).toHaveCount(many + n + 1);
    if (n === 2) await page.keyboard.up("Shift");
    await page.mouse.down();
    await page.mouse.up();
    await expect(history(page)).toHaveCount(steps + n + 1);
  }
  await to(page, plan, [0.5, 0.5]);
  await page.waitForTimeout(300);
  await expect(rows(page)).toHaveCount(many + 3);
  for (let n = 0; n < 3; n++) {
    facing.add(`${(await where(page)).facing}`);
    await page.getByRole("button", { name: "Undo", exact: true }).click();
    await expect(rows(page)).toHaveCount(many + 2 - n);
    if (n < 2) await rows(page).nth(-1).click();
  }
  expect(facing.size).toBe(3);

  // With Alt it is as far away as what is in the middle, whatever is below the hand.
  await line(page, "Box (prop)").click();
  await page.getByRole("button", { name: "Take in hand" }).click();
  await to(page, big, [0.5, 0.95]);
  await page.keyboard.down("Alt");
  await page.mouse.down();
  await page.mouse.up();
  await page.keyboard.up("Alt");
  await expect(history(page)).toHaveCount(steps + 1);
  const { middle } = await where(page);
  expect(Math.abs(middle[1])).toBeGreaterThan(0.2);
});
