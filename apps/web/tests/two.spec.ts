import { expect, type Page, test } from "@playwright/test";
import { listen } from "./help/film.ts";
import { still } from "./help/still.ts";

// So wide that each of the two would have more points than it gets while something changes.
test.use({ viewport: { width: 2400, height: 1000 } });
listen();

const [A, B] = ["sh_01kdvdna0pe00800000000000p", "sh_01kdvdna0qe00800000000000q"];
const two = (page: Page) => page.locator(".two canvas");
const side = (page: Page, which: "left" | "right") => page.locator(`[data-view=${which}]`);
const seen = (page: Page, which: "left" | "right") => still(side(page, which));
const shown = (page: Page) =>
  two(page).evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.what));
const frame = (page: Page) => page.getByLabel("Frame", { exact: true });
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
}

/** Takes a shot or a cut by the hand, somewhere between its left (0) and its right (1) end. */
async function hold(page: Page, what: string, part: number) {
  const box = await page.locator(what).boundingBox();
  if (!box) throw new Error(`there is no ${what}`);
  const [x, y] = [box.x + box.width * part, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  return (by: number, steps = 4) => page.mouse.move(x + by, y, { steps });
}

test("the end of one shot and the beginning of the next are seen while the cut moves", async ({
  page,
}, info) => {
  await open(page);
  await expect(two(page)).toHaveCount(0);
  await page.getByRole("combobox", { name: "Quality", exact: true }).selectOption("normal");
  // Without the keys they are there as long as the hand is.
  const main = page.locator("[data-view=main]");
  await still(main);
  let to = await hold(page, `[data-joint="${A}"]`, 0.5);
  await to(-8);
  await expect(two(page)).toHaveCount(2);
  expect(await shown(page)).toEqual([`${A} -1`, `${B} 0`]);
  const before = await seen(page, "left");
  const stamp = await main.getAttribute("data-stamp");
  // As long as something changes they are not so fine, and never of two different moments.
  const sizes = page.evaluate(
    () =>
      new Promise<string[]>((done) => {
        const all: string[] = [];
        const look = () => {
          const both = [...document.querySelectorAll<HTMLElement>(".two canvas")];
          const [left, right] = both.map(({ dataset }) => dataset.stamp);
          const wide = both[0]?.dataset.size?.split("x")[0];
          all.push(left === right ? `${wide}` : `${left} is not ${right}`);
          if (all.length < 40) requestAnimationFrame(look);
          else done(all);
        };
        look();
      }),
  );
  for (let by = 1; by <= 20; by++) await to(-8 - by * 10, 1);
  const all = await sizes;
  expect(all.filter((is) => !(Number(is) > 0))).toEqual([]);
  const wide = all.map(Number);
  expect(Math.min(...wide)).toBe(640);
  const after = await seen(page, "left");
  expect(after.equals(before)).toBe(false);
  expect(
    Number((await side(page, "left").getAttribute("data-size"))?.split("x")[0]),
  ).toBeGreaterThan(640);
  const right = await seen(page, "right");
  await page.screenshot({ path: info.outputPath("two.png") });
  // Nobody draws what these two lie on.
  expect(await main.getAttribute("data-stamp")).toBe(stamp);
  await page.mouse.up();
  await expect(two(page)).toHaveCount(0);

  // The same cut with the keys has the same two pictures.
  await page.locator(`[data-joint="${A}"]`).click();
  await page.keyboard.press("t");
  await expect(two(page)).toHaveCount(2);
  expect((await seen(page, "left")).equals(after)).toBe(true);
  expect((await seen(page, "right")).equals(right)).toBe(true);
  await page.keyboard.press("Shift+Period");
  await page.keyboard.press("Shift+Comma");
  await expect(page.locator("[data-trimming] output")).toContainText("as it was");
  expect((await seen(page, "left")).equals(after)).toBe(true);
  await page.keyboard.press("Shift+Comma");
  await expect
    .poll(async () => (await seen(page, "left")).equals(after), { intervals: [100] })
    .toBe(false);
  // The cut is somewhere else then, and who looks at it goes along.
  await press(page, "Undo");
  await expect
    .poll(async () => (await seen(page, "left")).equals(after), { intervals: [100] })
    .toBe(true);

  // Somewhere else there is only what is there, and so it is when the film plays.
  await press(page, "First frame");
  await expect(two(page)).toHaveCount(0);
  await page.keyboard.press("ArrowDown");
  await expect(two(page)).toHaveCount(0);
  await page.keyboard.press("ArrowUp");
  await expect(two(page)).toHaveCount(2);
  // Who takes a cut with the mouse goes there too.
  await press(page, "First frame");
  await expect(two(page)).toHaveCount(0);
  await page.locator(`[data-joint="${A}"]`).click();
  await expect(two(page)).toHaveCount(2);
  await page.keyboard.press("/");
  await expect(two(page)).toHaveCount(0);
  await page.keyboard.press("k");
  await expect(two(page)).toHaveCount(2);
  await page.keyboard.press("u");
  await expect(two(page)).toHaveCount(0);
  await page.keyboard.press("o");
  await expect(two(page)).toHaveCount(2);
  await press(page, "One picture");
  await expect(two(page)).toHaveCount(0);
  // And a hand sees one then too.
  to = await hold(page, `[data-joint="${A}"]`, 0.5);
  await to(30);
  await expect(page.locator("[data-trims]")).toBeVisible();
  await expect(two(page)).toHaveCount(0);
  await page.mouse.up();
});

test("one picture on the other is the half of both", async ({ page }) => {
  await open(page);
  await page.locator(`[data-joint="${A}"]`).click();
  await page.keyboard.press("t");
  await page.keyboard.press("o");
  const [left, right] = [side(page, "left"), side(page, "right")];
  await expect(page.getByRole("button", { name: "One on the other" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  const both = await still(right);
  const alone = async (which: typeof left, hidden: string) => {
    await still(which);
    const style = `${hidden} { visibility: hidden } .two .canvas { opacity: 1 !important }`;
    return which.screenshot({ style });
  };
  const all = [
    both,
    await alone(left, "figure + figure"),
    await alone(right, "figure:first-child"),
  ];
  const off = await page.evaluate(
    async (all) => {
      const points = await Promise.all(
        all.map(async (one) => {
          const is = await createImageBitmap(await (await fetch(one)).blob());
          const to = new OffscreenCanvas(is.width, is.height).getContext("2d");
          to?.drawImage(is, 0, 0);
          return to?.getImageData(0, 0, is.width, is.height).data ?? [];
        }),
      );
      const [both = [], a = [], b = []] = points;
      const far = (of: (at: number) => number) =>
        Array.from(both).reduce((most, is, at) => Math.max(most, Math.abs(is - of(at))), 0);
      return [far((at) => ((a[at] ?? 0) + (b[at] ?? 0)) / 2), far((at) => a[at] ?? 0), both.length];
    },
    all.map((png) => `data:image/png;base64,${png.toString("base64")}`),
  );
  expect(off[0]).toBeLessThanOrEqual(1);
  expect(off[1]).toBeGreaterThan(20);
  expect(off[2]).toBeGreaterThan(1e6);
});

test("a shot that shows something else is seen at both of its ends", async ({ page }) => {
  await open(page);
  // Three shots, so that the one in the middle can go somewhere else.
  await frame(page).fill("30");
  await frame(page).press("Enter");
  await press(page, "Cut here");
  const middle = page.locator("main .blocks > [data-shot]").nth(1);
  await expect(page.locator("main .blocks > [data-shot]")).toHaveCount(3);
  const M = await middle.getAttribute("data-shot");
  await frame(page).blur();
  await page.keyboard.press("t");
  let to = await hold(page, `[data-shot="${M}"]`, 0.5);
  await to(40);
  await expect.poll(() => shown(page)).toEqual([`${M} 0`, `${M} -1`]);
  const first = await seen(page, "left");
  await to(160);
  await expect
    .poll(async () => (await seen(page, "left")).equals(first), { intervals: [100] })
    .toBe(false);
  await page.keyboard.press("Escape");
  await page.mouse.up();

  await page.keyboard.down("Alt");
  to = await hold(page, `[data-shot="${M}"]`, 0.5);
  await to(40);
  await expect.poll(() => shown(page)).toEqual([`${A} -1`, `${B} 0`]);
  await page.mouse.up();
  await page.keyboard.up("Alt");
});
