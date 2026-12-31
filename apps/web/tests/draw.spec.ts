import { expect, type Page, test } from "@playwright/test";
import { listen } from "./help/film.ts";
import { call, disk } from "./help/kept.ts";

test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const points = (page: Page) => page.getByRole("list", { name: "Points" }).getByRole("listitem");
const drawn = (page: Page, n: number) => page.locator(`[data-places="${n}"]`);
const places = (page: Page) => page.getByRole("region", { name: "The way" }).getByRole("listitem");

/** Presses at a point of the large picture, from (0, 0) to (1, 1), and says where that was. */
async function go(page: Page, x: number, y: number): Promise<[number, number]> {
  const box = await page.locator("[data-panel=view] canvas").first().boundingBox();
  if (!box) throw new Error("there is no picture");
  const at: [number, number] = [box.x + box.width * x, box.y + box.height * y];
  await page.mouse.click(...at);
  return at;
}

async function begin(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(page.locator("canvas[data-places], canvas").first()).toBeVisible();
  await press(page, "Box (prop)");
  await expect(page.locator('[data-do="motion.drawPath"]')).toBeEnabled();
}

test("a way of five places is one step, and the last one can be taken back", async ({ page }) => {
  await begin(page);
  const before = await history(page).count();
  const had = 3;
  await expect(points(page)).toHaveCount(had);
  await page.keyboard.press("p");
  await expect(drawn(page, 0)).toBeVisible();
  const way: [number, number][] = [
    [0.3, 0.7],
    [0.45, 0.75],
    [0.6, 0.7],
    [0.7, 0.8],
    [0.5, 0.85],
  ];
  for (const [n, [x, y]] of way.entries()) {
    await go(page, x, y);
    await expect(drawn(page, n + 1)).toBeVisible();
    await expect(places(page)).toHaveCount(n + 1);
  }
  await page.keyboard.press("Control+z");
  await expect(places(page)).toHaveCount(4);
  await go(page, 0.55, 0.9);
  await expect(places(page)).toHaveCount(5);
  await page.keyboard.press("Enter");
  await expect(page.locator("[data-places]")).toHaveCount(0);
  await expect(history(page)).toHaveCount(before + 1);
  await expect.poll(() => points(page).count()).toBeGreaterThan(had + 4);
  await page.keyboard.press("Control+z");
  await expect(points(page)).toHaveCount(had);
});

const BOX = "pl_01kdvdna0ae00800000000000a";
type Row = { p: [number, number, number]; t: number; line: [number, number, number][] };
/** The points of the box's path. */
async function path(page: Page): Promise<{ points: Row[]; line: Row["p"][] }> {
  return JSON.parse(await call(page, "motion.path", { placements: [BOX] })).paths[0];
}

/** Presses somewhere, goes some way with the button down, and says what is written there then. */
async function pull(page: Page, x: number, y: number, by: [number, number]) {
  const box = await page.locator("[data-panel=view] canvas").first().boundingBox();
  if (!box) throw new Error("there is no picture");
  const at: [number, number] = [box.x + box.width * x, box.y + box.height * y];
  await page.mouse.move(...at);
  await page.mouse.down();
  await page.mouse.move(at[0] + by[0], at[1] + by[1], { steps: 4 });
  await expect(page.locator("[data-beside]")).toHaveText(/higher|Bent/);
  const said = await page.locator("[data-beside]").textContent();
  await page.mouse.up();
  return said;
}

test("what was given up is as if nothing had been", async ({ page }) => {
  await begin(page);
  await expect(page.locator("[data-unsent]")).toHaveCount(0);
  const [before, steps] = [await disk(page), await history(page).count()];
  await page.keyboard.press("p");
  await expect(drawn(page, 0)).toBeVisible();
  await go(page, 0.3, 0.7);
  await expect(drawn(page, 1)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator("[data-places]")).toHaveCount(0);
  // Taking back the last one there is, and then one more, is the same.
  await page.keyboard.press("p");
  await expect(drawn(page, 0)).toBeVisible();
  await go(page, 0.3, 0.7);
  await expect(drawn(page, 1)).toBeVisible();
  await press(page, "One back");
  await expect(drawn(page, 0)).toBeVisible();
  await press(page, "One back");
  await expect(page.locator("[data-places]")).toHaveCount(0);
  await expect(history(page)).toHaveCount(steps);
  expect(await disk(page)).toEqual(before);
});

test("dragging at a place lifts it or bends the way there", async ({ page }) => {
  await begin(page);
  await press(page, "Swap");
  await page.keyboard.press("p");
  await expect(drawn(page, 0)).toBeVisible();
  await expect(page.locator("[data-panel=view] canvas[data-what=above]")).toBeVisible();
  await press(page, "Never mind");
  // It is as somebody left it.
  await expect(page.locator("[data-places]")).toHaveCount(0);

  await press(page, "Swap");
  await page.keyboard.press("p");
  await expect(drawn(page, 0)).toBeVisible();
  await press(page, "Swap");
  await expect(page.locator("[data-panel=view] canvas[data-what=filmed]")).toBeVisible();
  expect(await pull(page, 0.6, 0.8, [0, -60])).toMatch(/^[\d.]+ m higher$/);
  await expect(places(page)).toHaveCount(1);
  await press(page, "Swap");
  expect(await pull(page, 0.3, 0.8, [60, 0])).toMatch(/^Bent by -?[\d.]+ m$/);
  await expect(places(page)).toHaveCount(2);
  // Whoever does something else has drawn enough, and that comes after it.
  await press(page, "Ball (prop)");
  await expect(page.locator("[data-places]")).toHaveCount(0);
  const { points, line } = await path(page);
  const [lifted, last] = points.slice(-2);
  if (!lifted || !last) throw new Error("there is no way");
  expect(lifted.p[1]).toBeGreaterThan(1.2);
  expect(last.p[1]).toBeCloseTo(0.7, 3);
  // The middle of the last piece is beside the straight way.
  const [a, b, m] = [lifted.p, last.p, line.at(-9)];
  if (!m) throw new Error("there is no line");
  const [x, z] = [b[0] - a[0], b[2] - a[2]];
  const off = Math.abs((m[0] - a[0]) * z - (m[2] - a[2]) * x) / Math.hypot(x, z);
  expect(off).toBeGreaterThan(1);
});

test("the mouse says how far it is, and the same place again is what is behind", async ({
  page,
}) => {
  await begin(page);
  await page.keyboard.press("p");
  await expect(drawn(page, 0)).toBeVisible();
  const [x, y] = await go(page, 0.3, 0.7);
  await expect(drawn(page, 1)).toBeVisible();
  await page.mouse.move(x + 90, y + 40, { steps: 2 });
  await expect(page.locator("[data-beside]")).toHaveText(/^[\d.]+ m · [\d.]+ s$/);
  await go(page, 0.3, 0.7);
  await page.waitForTimeout(300);
  // It is another place, and not a second one.
  await expect(drawn(page, 1)).toBeVisible();
  await press(page, "Finish");
  await expect(page.locator("[data-places]")).toHaveCount(0);
});
