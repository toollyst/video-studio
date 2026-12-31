import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

// The picture has room for exactly 960 × 540 then.
test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const BOX = "pl_01kdvdna0ae00800000000000a";
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const point = (page: Page, n: number) =>
  page
    .getByRole("list", { name: "Points" })
    .getByRole("listitem")
    .nth(n - 1);
const there = (page: Page, n: number, name: string) =>
  point(page, n).getByLabel(name, { exact: true });
const how = (page: Page, n: number) => point(page, n).getByRole("combobox", { name: "How" });
const ZERO = "00:00:00:00";
/** `00:00:02:12` is 2.5, at 24 frames a second. */
const seconds = (timecode: string) => {
  const [h = 0, m = 0, s = 0, f = 0] = timecode.split(":").map(Number);
  return (h * 60 + m) * 60 + s + f / 24;
};
const picture = (page: Page) =>
  page.locator("[data-panel=view] canvas").screenshot({
    style: "[data-panel=view] svg { visibility: hidden }",
  });

test("numbers say when something is where and how fast it goes", async ({ page }, info) => {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  await press(page, "Box (prop)");
  // A moment at which it moves.
  await field(page, "Frame").fill("36");
  await page.keyboard.press("Enter");
  await expect(there(page, 2, "Arrives")).toHaveValue("00:00:02:00");
  const arrives = () =>
    field(page, "Arrives").evaluateAll((all) => all.map((one) => (one as HTMLInputElement).value));
  const [times, first] = [await arrives(), await picture(page)];
  expect(times).toEqual([ZERO, "00:00:02:00", "00:00:04:00"]);
  await page.screenshot({ path: info.outputPath("before.png") });

  const begin = await howMany(history(page));
  let steps = begin;
  const one = async (what: string, wanted: string[]) => {
    steps += 1;
    await expect(history(page), what).toHaveCount(steps);
    await expect.poll(arrives, what).toEqual(wanted);
  };
  const type = async (n: number, name: string, text: string, keys = "Enter") => {
    await there(page, n, name).fill(text);
    await page.keyboard.press(keys);
  };

  await type(2, "Arrives", "3s");
  await one("later", [ZERO, "00:00:03:00", "00:00:05:00"]);
  await expect.poll(async () => first.equals(await picture(page))).toBe(false);
  await page.screenshot({ path: info.outputPath("later.png") });
  await type(1, "Takes", "2.5");
  await one("how long", [ZERO, "00:00:02:12", "00:00:04:12"]);
  const meters = Number(/([\d.]+) m ·/.exec(await point(page, 1).innerText())?.[1]);
  await type(1, "Speed", "50");
  const after = (meters / 50) * 3.6;
  steps += 1;
  await expect(history(page)).toHaveCount(steps);
  await expect(there(page, 1, "Speed")).toHaveValue("50.0");
  // The field of the speed can say it before those of the times do.
  await expect
    .poll(async () => Math.abs(seconds((await arrives())[1] ?? "") - after))
    .toBeLessThan(0.5 / 24 + 0.001);
  const [, second = "", last = ""] = await arrives();
  expect(seconds(last) - seconds(second)).toBeCloseTo(2, 5);
  // It arrives between two frames now, and says so and when exactly.
  await expect(point(page, 2).getByRole("img", { name: /^between two frames/ })).toHaveCount(1);
  const exactly = await there(page, 2, "Arrives").getAttribute("title");
  expect(Math.abs(Number.parseFloat(exactly ?? "") - after)).toBeLessThan(0.01);

  await type(2, "Arrives", "1.5", "Alt+Enter");
  await one("only this", [ZERO, "00:00:01:12", last]);
  await how(page, 2).selectOption("Stops");
  /** The last one, so many whole seconds later. */
  const later = (by: number) =>
    last.replace(/:(\d\d):(\d\d)$/, (_, s, f) => `:${`${Number(s) + by}`.padStart(2, "0")}:${f}`);
  await one("stops", [ZERO, "00:00:01:12", later(1)]);
  await type(2, "Stays", "2:00");
  await one("stays", [ZERO, "00:00:01:12", later(2)]);
  await page.screenshot({ path: info.outputPath("stays.png") });
  await how(page, 2).selectOption("Own speed");
  await one("its own speed", [ZERO, "00:00:01:12", last]);
  await type(2, "In", "900");
  await one("too fast", [ZERO, "00:00:01:12", last]);
  const slower = page.getByText(/^Too fast to never go back: [\d.]+ km\/h instead of 900\.0\.$/);
  await expect(slower).toBeVisible();
  await page.screenshot({ path: info.outputPath("too-fast.png") });

  await point(page, 2).getByRole("button", { name: "Choose point 2" }).click();
  await press(page, "Take its time away");
  await one("bends", [ZERO, "", last]);
  await expect(slower).toHaveCount(0);
  await expect(point(page, 2)).toContainText("bends only");
  // It may begin before the scene does.
  for (const [first, at] of [
    ["-3s", "-00:00:03:00"],
    ["-00:00:04:00", "-00:00:04:00"],
    ["0", ZERO],
  ]) {
    await type(1, "Arrives", first ?? "", "Alt+Enter");
    await one(`from ${first}`, [at ?? "", "", last]);
    await expect(there(page, 2, "Arrives")).toHaveAttribute("placeholder", /^-?00:00:\d\d:\d\d~?$/);
  }
  await type(2, "Arrives", "24");
  steps += 1;
  await expect(history(page)).toHaveCount(steps);
  await expect(there(page, 2, "Arrives")).toHaveValue("00:00:01:00");
  await press(page, "Even speed");
  steps += 1;
  await expect(history(page)).toHaveCount(steps);
  const [one1, two] = [there(page, 1, "Speed"), there(page, 2, "Speed")];
  await expect.poll(async () => (await one1.inputValue()) === (await two.inputValue())).toBe(true);
  await page.screenshot({ path: info.outputPath("even.png") });

  for (let n = begin; n < steps; n++) await press(page, "Undo");
  await expect(page.locator('[data-do="history.undo"]').first()).toBeDisabled();
  await expect.poll(arrives).toEqual(times);
  await expect.poll(async () => first.equals(await picture(page))).toBe(true);
});

test("a time is typed in words, a speed in meters a second, and both are dragged", async ({
  page,
}) => {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await press(page, "Box (prop)");
  const legs = async () => JSON.parse(await call(page, "motion.legs", { placement: BOX }));
  const at = async () => (await legs()).points[1].t;
  await expect(there(page, 2, "Arrives")).toHaveValue("00:00:02:00");
  await there(page, 2, "Arrives").fill("7.2초");
  await page.keyboard.press("Enter");
  await expect.poll(at).toBe(5_080_320_000);
  await expect(there(page, 2, "Arrives")).toHaveValue("00:00:07:05");
  await there(page, 1, "Speed").fill("14m/s");
  await page.keyboard.press("Enter");
  await expect(there(page, 1, "Speed")).toHaveValue("50.4");
  expect((await legs()).legs[0].speed).toBeCloseTo(14, 6);

  const count = await howMany(history(page));
  const was = await at();
  await there(page, 2, "Arrives").scrollIntoViewIfNeeded();
  const box = await point(page, 2).getByText("Arrives", { exact: true }).boundingBox();
  const [x, y] = [(box?.x ?? 0) + 5, (box?.y ?? 0) + (box?.height ?? 0) / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 44, y, { steps: 44 });
  await page.mouse.up();
  await expect(history(page)).toHaveCount(count + 1);
  // Ten frames, wherever between two of them it was.
  await expect.poll(at).toBe(was + (10 * 705_600_000) / 24);
  await press(page, "Undo");
  await expect.poll(at).toBe(was);
});
