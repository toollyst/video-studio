import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const [BOX, BALL] = ["pl_01kdvdna0ae00800000000000a", "pl_01kdvdna0be00800000000000b"];
const FLOOR = "pl_01kdvdna09e008000000000009";
type Point = [number, number, number];

const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const plan = (page: Page) => page.locator("[data-panel=plan]");
const rows = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[data-row]");
const chosen = (page: Page) => rows(page).and(page.locator("[aria-selected=true]"));
const choose = (page: Page, id: string, more = false) =>
  page.locator(`[data-row="${id}"]`).click(more ? { modifiers: ["Control"] } : {});
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(plan(page).locator("canvas")).toHaveAttribute("data-stamp", /^[1-9]/);
  await expect(plan(page).locator("[data-name]").first()).toBeVisible();
}
const placements = async (page: Page): Promise<{ id: string; p: Point; entity: string }[]> =>
  JSON.parse(await call(page, "project.outline", {})).placements;
/** What is chosen, once that is another one than before. */
const one = async (page: Page, before: string) => {
  await expect(chosen(page)).toHaveCount(1);
  await expect(chosen(page)).not.toHaveAttribute("data-row", before);
  const id = await chosen(page).getAttribute("data-row");
  const all = await placements(page);
  return all.find((is) => is.id === id) ?? { id: "", p: [0, 0, 0] as Point, entity: "" };
};

test("Ctrl+D goes on as far as the last one is away", async ({ page }) => {
  await open(page);
  const [steps, many] = [await howMany(history(page)), await howMany(rows(page))];
  await choose(page, BALL);
  await page.keyboard.press("Control+d");
  await expect(rows(page)).toHaveCount(many + 1);
  // Right beside it: the ball is two meters wide. And the new one is chosen.
  const first = await one(page, BALL);
  expect(first.p).toEqual([5, 1, -4]);

  await page.getByLabel("z", { exact: true }).fill("-7");
  await page.keyboard.press("Enter");
  await expect(history(page)).toHaveCount(steps + 2);
  await expect(page.locator("[data-unsent]")).toHaveCount(0);
  await page.keyboard.press("Control+d");
  await expect(rows(page)).toHaveCount(many + 2);
  const second = await one(page, first.id);
  expect(second.p).toEqual([7, 1, -10]);
  await page.keyboard.press("Control+d");
  await expect(rows(page)).toHaveCount(many + 3);
  const third = await one(page, second.id);
  expect(third.p).toEqual([9, 1, -13]);
  // Whoever is faster than that gets as many, one after the other.
  await page.evaluate(() => {
    const init = { key: "d", code: "KeyD", ctrlKey: true, bubbles: true };
    for (let i = 0; i < 3; i++) document.body.dispatchEvent(new KeyboardEvent("keydown", init));
  });
  await expect(rows(page)).toHaveCount(many + 6);
  await expect(history(page)).toHaveCount(steps + 7);
  await expect.poll(async () => (await one(page, third.id)).p).toEqual([15, 1, -22]);
});

test("with Alt a hand takes a new one along, with its whole path", async ({ page }) => {
  test.setTimeout(60_000);
  await open(page);
  const [steps, many] = [await howMany(history(page)), await howMany(rows(page))];
  await choose(page, BOX);
  const was = (await placements(page)).find(({ id }) => id === BOX)?.p;
  const body = plan(page).locator(`[data-name="${BOX}"]`);
  const box = await body.boundingBox();
  if (!box) throw new Error("it is not there");
  // Its name stands under its middle.
  const at = [box.x + box.width / 2, box.y - 6] as const;
  await page.keyboard.down("Alt");
  await page.mouse.move(...at);
  await page.mouse.down();
  await page.mouse.move(at[0] + 30, at[1] + 60, { steps: 6 });
  await expect(rows(page)).toHaveCount(many + 1);
  await page.mouse.up();
  await page.keyboard.up("Alt");
  await expect(history(page)).toHaveCount(steps + 1);
  const made = await one(page, BOX);
  expect((await placements(page)).find(({ id }) => id === BOX)?.p).toEqual(was);
  const where = async (placement: string, t: number): Promise<Point> =>
    JSON.parse(await call(page, "where", { placement, t })).p;
  const far: Point[] = [];
  for (const t of [0, 1, 2, 3].map((t) => t * 705_600_000)) {
    const [a, b] = [await where(BOX, t), await where(made.id, t)];
    far.push([0, 1, 2].map((i) => Math.round(((b[i] ?? 0) - (a[i] ?? 0)) * 1e4)) as Point);
  }
  expect(new Set(far.map(String)).size).toBe(1);
  expect(Math.hypot(...(far[0] ?? []))).toBeGreaterThan(10_000);
  expect(far[0]?.[1]).toBe(0);

  // The next one is as far away from that one.
  await page.keyboard.press("Control+d");
  await expect(rows(page)).toHaveCount(many + 2);
  const next = await one(page, made.id);
  const [a, b] = [await where(made.id, 0), await where(next.id, 0)];
  expect([0, 1, 2].map((i) => Math.round(((b[i] ?? 0) - (a[i] ?? 0)) * 1e4))).toEqual(far[0]);
  // Whoever only presses with it makes nothing.
  await page.keyboard.down("Alt");
  await body.click({ force: true });
  await page.keyboard.up("Alt");
  await expect(rows(page)).toHaveCount(many + 2);
});

test("a row is one step, and is lined up and spaced with one press", async ({ page }) => {
  test.setTimeout(60_000);
  await open(page);
  const [steps, many] = [await howMany(history(page)), await howMany(rows(page))];
  await choose(page, BALL);
  const make = page.getByRole("button", { name: "Make the row" });
  await page.getByLabel("Row of").fill("1");
  await expect(make).toHaveAttribute("title", /two or more/);
  await page.getByLabel("Row of").fill("12");
  await page.getByLabel("Meters", { exact: true }).fill("");
  await expect(make).toHaveAttribute("title", /how many meters/);
  await page.getByLabel("Meters", { exact: true }).fill("-33");
  await page.getByLabel("Meters are").selectOption("to the last one");
  await page.getByLabel("Row along").selectOption("z");
  await press(page, "Make the row");
  await expect(rows(page)).toHaveCount(many + 11);
  await expect(history(page)).toHaveCount(steps + 1);
  await expect(chosen(page)).toHaveCount(11);
  const old = new Set([BOX, BALL, FLOOR]);
  const isNew = (all: Awaited<ReturnType<typeof placements>>) => {
    const ball = all.find(({ id }) => id === BALL)?.entity;
    return all.filter(({ id, entity }) => entity === ball && !old.has(id));
  };
  const z = isNew(await placements(page)).map(({ p }) => p[2]);
  expect(z.sort((a, b) => b - a)).toEqual([...Array(11)].map((_, i) => -7 - 3 * i));

  await choose(page, BALL);
  await choose(page, FLOOR, true);
  await page.getByLabel("Line up with").selectOption("The first one");
  await press(page, "Top");
  await expect(history(page)).toHaveCount(steps + 2);
  const floor = (await placements(page)).find(({ id }) => id === FLOOR);
  // The ball is a meter around its middle, which is one meter high. The floor has no thickness.
  expect(floor?.p[1]).toBe(2);
  await expect(page.locator("[data-do='placement.distribute']").first()).toHaveAttribute(
    "title",
    /three of them/,
  );
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Control+z");
  await expect(rows(page)).toHaveCount(many);
});
