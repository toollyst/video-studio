import { expect, type Locator, type Page, test } from "@playwright/test";
import { listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const [BOX, BALL] = ["pl_01kdvdna0ae00800000000000a", "pl_01kdvdna0be00800000000000b"];
type Point = [number, number, number];
type Is = { p: Point; middle: Point };

const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const big = (page: Page) => page.locator("[data-panel=view]");
const plan = (page: Page) => page.locator("[data-panel=plan]");
const arrow = (inside: Locator, name: string) => inside.locator(`[data-arrow=${name}]`);
const snaps = (page: Page) => page.getByRole("button", { name: "Snap", exact: true });
const sent = (page: Page) => expect(page.locator("[data-unsent]")).toHaveCount(0);

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(plan(page).locator("canvas")).toHaveAttribute("data-stamp", /^[1-9]/);
  await expect(plan(page).locator("[data-name]").first()).toBeVisible();
}
const choose = (page: Page, id: string) => page.locator(`[data-row="${id}"]`).click();
const where = async (page: Page, placement: string): Promise<Is> =>
  JSON.parse(await call(page, "where", { placement, t: 0 }));

/** Takes something in the middle of where it is seen, and does not let go. */
async function take(page: Page, what: Locator) {
  await expect(what).toBeVisible();
  const box = await what.boundingBox();
  if (!box) throw new Error("it is not there");
  const at = [box.x + box.width / 2, box.y + box.height / 2] as const;
  await page.mouse.move(...at);
  await page.mouse.down();
  return at;
}
async function pull(page: Page, what: Locator, [right, down]: [number, number]) {
  const [x, y] = await take(page, what);
  await page.mouse.move(x + right, y + down, { steps: 6 });
  await page.mouse.up();
}

test("an arrow moves something along one axis, and nothing else of it", async ({ page }) => {
  await open(page);
  const steps = await history(page).count();
  await choose(page, BALL);
  await expect(big(page).locator("[data-arrow]")).toHaveCount(1);
  const was = await where(page, BALL);

  await pull(page, arrow(big(page), "y"), [25, -60]);
  await expect(history(page)).toHaveCount(steps + 1);
  const high = await where(page, BALL);
  expect(high.p[1]).toBeGreaterThan(was.p[1] + 0.1);
  expect([high.p[0], high.p[2]]).toEqual([was.p[0], was.p[2]]);

  await page.getByRole("button", { name: "Arrows", exact: true }).click();
  await expect(arrow(big(page), "x")).toBeVisible();
  await pull(page, arrow(big(page), "x"), [40, 0]);
  await expect(history(page)).toHaveCount(steps + 2);
  const aside = await where(page, BALL);
  expect(Math.abs(aside.p[0] - high.p[0])).toBeGreaterThan(0.1);
  expect([aside.p[1], aside.p[2]]).toEqual([high.p[1], high.p[2]]);

  // A square leaves out one axis.
  await pull(page, arrow(big(page), "xy"), [30, -30]);
  await expect(history(page)).toHaveCount(steps + 3);
  const flat = await where(page, BALL);
  expect(flat.p[2]).toBe(aside.p[2]);
  expect(flat.p[0]).not.toBe(aside.p[0]);
  expect(flat.p[1]).toBeGreaterThan(aside.p[1]);

  // From above nobody sees how high it is, but the way on the screen says so.
  await expect(arrow(plan(page), "y")).toHaveAttribute("opacity", "0.5");
  await pull(page, arrow(plan(page), "y"), [20, -20]);
  await expect(history(page)).toHaveCount(steps + 4);
  const above = await where(page, BALL);
  expect(above.p[1]).toBeGreaterThan(flat.p[1]);
  expect([above.p[0], above.p[2]]).toEqual([flat.p[0], flat.p[2]]);
  // Whoever only presses it chooses nothing else and does nothing.
  await take(page, arrow(big(page), "y"));
  await page.mouse.up();
  await expect(page.locator(`[data-row="${BALL}"]`)).toHaveAttribute("aria-selected", "true");
  await expect(history(page)).toHaveCount(steps + 4);
  // It has no path from any of that.
  const said = JSON.parse(await call(page, "motion.path", { placements: [BALL] }));
  expect(said.paths[0].points ?? []).toEqual([]);
});

test("it goes in steps and meets others exactly, and Ctrl turns that round", async ({ page }) => {
  await open(page);
  await choose(page, BALL);
  await page.keyboard.press("n");
  await expect(snaps(page)).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("combobox", { name: "Steps", exact: true }).selectOption("0.5");
  await page.getByRole("checkbox", { name: "To others" }).click();
  const steps = await history(page).count();
  const inSteps = ({ p }: Is) =>
    [p[0], p[2]].every((x) => Math.abs(x * 2 - Math.round(x * 2)) < 1e-5);

  const body = plan(page).locator(`[data-name="${BALL}"]`);
  await expect(body).toBeVisible();
  const from = await where(page, BALL);
  await page.getByRole("button", { name: "Arrows", exact: true }).click();
  await pull(page, arrow(plan(page), "xz"), [33, 21]);
  await expect(history(page)).toHaveCount(steps + 1);
  const first = await where(page, BALL);
  expect(inSteps(first)).toBe(true);
  expect(first.p[1]).toBe(from.p[1]);

  const [x, y] = await take(page, arrow(plan(page), "xz"));
  await page.keyboard.down("Control");
  await page.mouse.move(x + 17, y - 13, { steps: 5 });
  await page.mouse.up();
  await page.keyboard.up("Control");
  await expect(history(page)).toHaveCount(steps + 2);
  expect(inSteps(await where(page, BALL))).toBe(false);

  // The middle of the ball meets the middle of the floor, and a line says so.
  await page.getByRole("checkbox", { name: "To others" }).click();
  await page.getByRole("combobox", { name: "Steps", exact: true }).selectOption("0");
  const now = await where(page, BALL);
  const picture = await plan(page).locator("canvas").boundingBox();
  const is = JSON.parse(
    await call(page, "view.plan", { scene: "sc_01kdvdna02e008000000000002", aspect: 16 / 9 }),
  );
  const meter = (picture?.width ?? 0) / is.across;
  const [right, down] = [-now.p[0], -now.p[2]];
  const start = await take(page, arrow(plan(page), "xz"));
  await page.mouse.move(start[0] + right * meter + 2, start[1] + down * meter - 2, {
    steps: 6,
  });
  await expect(plan(page).locator("[data-met]").first()).toBeVisible();
  await page.mouse.up();
  await expect(plan(page).locator("[data-met]")).toHaveCount(0);
  await expect(history(page)).toHaveCount(steps + 3);
  const met = await where(page, BALL);
  expect(met.p).toEqual([0, now.p[1], 0]);
});

test("something goes onto what is under the hand", async ({ page }) => {
  await open(page);
  await choose(page, BALL);
  await snaps(page).click();
  await page.getByRole("checkbox", { name: "To others" }).click();
  await page.getByRole("checkbox", { name: "Onto what is there" }).click();
  const steps = await history(page).count();
  const [ball, box] = [await where(page, BALL), await where(page, BOX)];
  const top = box.middle[1] * 2;
  // Its name is where it stands.
  const its = await plan(page).locator("canvas").boundingBox();
  const is = JSON.parse(
    await call(page, "view.plan", { scene: "sc_01kdvdna02e008000000000002", aspect: 16 / 9 }),
  );
  if (!its) throw new Error("there is no plan");
  const meter = its.width / is.across;
  const on = ({ middle }: Is): [number, number] => [
    its.x + its.width / 2 + (middle[0] - is.p[0]) * meter,
    its.y + its.height / 2 + (middle[2] - is.p[2]) * meter,
  ];
  await page.mouse.move(...on(ball));
  await page.mouse.down();
  await page.mouse.move(...on(box), { steps: 8 });
  await page.mouse.up();
  await expect(history(page)).toHaveCount(steps + 1);
  const now = await where(page, BALL);
  expect(now.p[1]).toBeCloseTo(ball.p[1] + top, 2);
});

test("the arrow of a point of a path changes only how high that is", async ({ page }) => {
  await open(page);
  await choose(page, BOX);
  const steps = await history(page).count();
  const path = async () =>
    JSON.parse(await call(page, "motion.path", { placements: [BOX] })).paths[0].points as {
      p: Point;
      t: number | null;
    }[];
  const was = await path();
  await page.getByRole("button", { name: "Choose point 2" }).click();
  await sent(page);
  await expect(big(page).locator("[data-point][data-chosen=true]")).toHaveCount(1);
  await pull(page, arrow(big(page), "y"), [0, -50]);
  await expect(history(page)).toHaveCount(steps + 1);
  const now = await path();
  expect(now[1]?.p[1]).toBeGreaterThan((was[1]?.p[1] ?? 0) + 0.1);
  expect([now[1]?.p[0], now[1]?.p[2], now[1]?.t]).toEqual([was[1]?.p[0], was[1]?.p[2], was[1]?.t]);
  expect([now[0]?.p, now[2]?.p]).toEqual([was[0]?.p, was[2]?.p]);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect.poll(path).toEqual(was);
});
