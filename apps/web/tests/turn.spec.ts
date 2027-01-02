import { expect, type Locator, type Page, test } from "@playwright/test";
import { listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const [BOX, BALL] = ["pl_01kdvdna0ae00800000000000a", "pl_01kdvdna0be00800000000000b"];
type Point = [number, number, number];

const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const big = (page: Page) => page.locator("[data-panel=view]");
const plan = (page: Page) => page.locator("[data-panel=plan]");
const spin = (inside: Locator, name: string) => inside.locator(`[data-spin="${name}"]`);
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const choose = (page: Page, id: string, more = false) =>
  page.locator(`[data-row="${id}"]`).click(more ? { modifiers: ["Control"] } : {});

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(plan(page).locator("canvas")).toHaveAttribute("data-stamp", /^[1-9]/);
  await expect(plan(page).locator("[data-name]").first()).toBeVisible();
}
const placement = async (page: Page, id: string) => {
  const outline = JSON.parse(await call(page, "project.outline", {}));
  return outline.placements.find((one: { id: string }) => one.id === id);
};
const where = async (page: Page, placement: string, t = 0): Promise<{ p: Point; facing: Point }> =>
  JSON.parse(await call(page, "where", { placement, t }));

/** Goes along a ring that is seen as a circle by so many degrees, counterclockwise. */
async function around(page: Page, ring: Locator, degrees: number, key?: string) {
  await expect(ring).toBeVisible();
  const box = await ring.boundingBox();
  if (!box) throw new Error("it is not there");
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  // Its line is as thick as the hand is exact.
  const far = box.width / 2 - 2;
  const at = (degrees: number): [number, number] => {
    const by = ((degrees + 30) / 180) * Math.PI;
    return [x + Math.cos(by) * far, y - Math.sin(by) * far];
  };
  if (key) await page.keyboard.down(key);
  await page.mouse.move(...at(0));
  await page.mouse.down();
  const steps = Math.ceil(Math.abs(degrees) / 20);
  for (let n = 1; n <= steps; n++) await page.mouse.move(...at((degrees * n) / steps));
  await page.mouse.up();
  if (key) await page.keyboard.up(key);
}

test("a ring turns something, exactly in steps, and counts how often around", async ({ page }) => {
  test.setTimeout(60_000);
  await open(page);
  const steps = await history(page).count();
  await choose(page, BALL);
  await expect(big(page).locator("[data-spin]")).toHaveCount(2);
  await expect(field(page, "turn y")).toHaveValue("0");

  await around(page, spin(plan(page), "turn y"), 90);
  await expect(history(page)).toHaveCount(steps + 1);
  await expect.poll(async () => +(await field(page, "turn y").inputValue())).toBeGreaterThan(80);
  expect(+(await field(page, "turn y").inputValue())).toBeLessThan(100);

  // With Ctrl it comes to whole steps, wherever it was.
  await around(page, spin(plan(page), "turn y"), 812, "Control");
  await expect(history(page)).toHaveCount(steps + 2);
  await expect(field(page, "turn y")).toHaveValue("900");
  await expect(field(page, "turn x")).toHaveValue("0");
  const { p } = await where(page, BALL);
  expect(p).toEqual([3, 1, -4]);

  await page.getByRole("button", { name: "Arrows", exact: true }).click();
  await expect(big(page).locator("[data-spin]")).toHaveCount(6);
  // Whoever only presses a ring does nothing.
  await around(page, spin(plan(page), "turn y"), 0);
  await expect(history(page)).toHaveCount(steps + 2);
});

test("a small square sizes something, and with Alt only in one direction", async ({ page }) => {
  await open(page);
  const steps = await history(page).count();
  await choose(page, BALL);
  const pull = async (up: number, key?: string) => {
    const square = spin(big(page), "size y");
    await expect(square).toBeVisible();
    const box = await square.boundingBox();
    if (!box) throw new Error("it is not there");
    const at = [box.x + box.width / 2, box.y + box.height / 2] as const;
    if (key) await page.keyboard.down(key);
    await page.mouse.move(...at);
    await page.mouse.down();
    await page.mouse.move(at[0], at[1] - up, { steps: 6 });
    await page.mouse.up();
    if (key) await page.keyboard.up(key);
  };
  await pull(40);
  await expect(history(page)).toHaveCount(steps + 1);
  const [x, y, z] = (await placement(page, BALL)).s as Point;
  expect(x).toBeGreaterThan(1.1);
  expect([y, z]).toEqual([x, x]);
  const height = async () => (await spin(big(page), "size y").boundingBox())?.y ?? 0;
  let there = Number.NaN;
  await expect
    .poll(async () => {
      const last = there;
      there = await height();
      return last === there;
    })
    .toBe(true);
  // Far below the middle it is small, and never gone.
  await pull(-900);
  await expect(history(page)).toHaveCount(steps + 2);
  expect((await placement(page, BALL)).s[0]).toBeCloseTo(x * 0.01, 9);
  await page.keyboard.press("Control+z");
  await expect.poll(async () => (await placement(page, BALL)).s[0]).toBe(x);
  // The square is only where it was once the picture is drawn again.
  await expect.poll(async () => Math.abs((await height()) - there)).toBeLessThan(1);
  await pull(40, "Alt");
  await expect(history(page)).toHaveCount(steps + 2);
  const only = (await placement(page, BALL)).s as Point;
  expect(only[1]).toBeGreaterThan(y);
  expect([only[0], only[2]]).toEqual([x, z]);
});

test("what looks where it goes is only turned by hand once somebody says so", async ({ page }) => {
  test.setTimeout(60_000);
  await open(page);
  const steps = await history(page).count();
  await choose(page, BOX);
  await page.getByLabel("Frame", { exact: true }).fill("24");
  await page.keyboard.press("Enter");
  const second = 705_600_000;
  const before = await where(page, BOX, second);
  await around(page, spin(plan(page), "turn y"), 60);
  await expect(history(page)).toHaveCount(steps);
  await expect(big(page)).toContainText("it looks where its path goes");
  // When it looks somewhere else by now there is nothing to ask any more.
  const turns = page.getByRole("button", { name: "Turn it by hand from now on" });
  await page.getByRole("combobox", { name: "Looks", exact: true }).selectOption("stand");
  await expect(history(page)).toHaveCount(steps + 1);
  await expect(turns).toHaveCount(0);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(page.getByRole("combobox", { name: "Looks", exact: true })).toHaveValue("along");
  await expect(turns).toHaveCount(0);
  await around(page, spin(plan(page), "turn y"), 60);
  await turns.click();
  await expect(history(page)).toHaveCount(steps + 1);
  const near = async (t: number, wanted: Point, far: number) => {
    const { facing } = await where(page, BOX, t);
    expect(Math.hypot(...facing.map((x, i) => x - (wanted[i] ?? 0)))).toBeLessThan(far);
  };
  await near(second, before.facing, 1e-6);

  await around(page, spin(plan(page), "turn y"), 90, "Control");
  await expect(history(page)).toHaveCount(steps + 2);
  // When the shot begins it is as it was, and now it looks to the side.
  await near(0, before.facing, 1e-6);
  const { facing, p } = await where(page, BOX, second);
  const along = facing.reduce((sum, x, i) => sum + x * (before.facing[i] ?? 0), 0);
  expect(Math.abs(along)).toBeLessThan(0.3);
  expect(p).toEqual(before.p);
});

test("several are turned around their middle, or each around its own", async ({ page }) => {
  await open(page);
  const steps = await history(page).count();
  const FLOOR = "pl_01kdvdna09e008000000000009";
  await choose(page, BALL);
  await choose(page, FLOOR, true);
  const both = async () => [await where(page, BALL), await where(page, FLOOR)] as const;
  const was = await both();
  const together = page.getByRole("button", { name: "Together", exact: true });
  await expect(together).toHaveAttribute("aria-pressed", "true");
  await around(page, spin(plan(page), "turn y"), 90, "Control");
  await expect(history(page)).toHaveCount(steps + 1);
  const is = await both();
  const middle = (all: Awaited<ReturnType<typeof both>>, i: 0 | 2) =>
    (all[0].p[i] + all[1].p[i]) / 2;
  for (const i of [0, 2] as const) expect(middle(is, i)).toBeCloseTo(middle(was, i), 4);
  expect(Math.hypot(is[0].p[0] - was[0].p[0], is[0].p[2] - was[0].p[2])).toBeGreaterThan(1);
  expect((await placement(page, BALL)).turn.e).toEqual([0, 90, 0]);

  await together.click();
  await around(page, spin(plan(page), "turn y"), -90, "Control");
  await expect(history(page)).toHaveCount(steps + 2);
  expect(await both()).toEqual([
    { ...is[0], facing: was[0].facing },
    { ...is[1], facing: was[1].facing },
  ]);
});

test("one press makes something its own mirror image, and another one takes that back", async ({
  page,
}) => {
  await open(page);
  await choose(page, BALL);
  const flip = page.getByRole("button", { name: "Flip x", exact: true });
  await expect(flip).toHaveAttribute("aria-pressed", "false");
  await flip.click();
  await expect(flip).toHaveAttribute("aria-pressed", "true");
  expect((await placement(page, BALL)).s).toEqual([-1, 1, 1]);
  // What is only flipped has one size, and stays flipped with another one.
  const size = page.getByRole("textbox", { name: "size", exact: true });
  await expect(size).toHaveValue("1");
  await size.fill("2");
  await size.press("Enter");
  await expect(size).toHaveValue("2");
  expect((await placement(page, BALL)).s).toEqual([-2, 2, 2]);
  await size.fill("1");
  await size.press("Enter");
  // At once, before the page knows of the new size.
  await flip.click();
  await expect(flip).toHaveAttribute("aria-pressed", "false");
  expect((await placement(page, BALL)).s).toEqual([1, 1, 1]);
});
