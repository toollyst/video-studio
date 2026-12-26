import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./film.ts";

// The picture has room for exactly 960 × 540 then.
test.use({ viewport: { width: 1601, height: 1200 } });
listen();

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
  await expect(there(page, 2, "Arrives")).toHaveValue("2.000");
  const arrives = () =>
    field(page, "Arrives").evaluateAll((all) => all.map((one) => (one as HTMLInputElement).value));
  const [times, first] = [await arrives(), await picture(page)];
  expect(times).toEqual(["0.000", "2.000", "4.000"]);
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

  await type(2, "Arrives", "3");
  await one("later", ["0.000", "3.000", "5.000"]);
  await expect.poll(async () => first.equals(await picture(page))).toBe(false);
  await page.screenshot({ path: info.outputPath("later.png") });
  await type(1, "Takes", "2.5");
  await one("how long", ["0.000", "2.500", "4.500"]);
  const meters = Number(/([\d.]+) m ·/.exec(await point(page, 1).innerText())?.[1]);
  await type(1, "Speed", "50");
  const after = (meters / 50) * 3.6;
  steps += 1;
  await expect(history(page)).toHaveCount(steps);
  await expect(there(page, 1, "Speed")).toHaveValue("50.0");
  const [, second = "", last = ""] = await arrives();
  expect(Math.abs(Number(second) - after)).toBeLessThan(0.01);
  expect(Number(last) - Number(second)).toBeCloseTo(2, 2);

  await type(2, "Arrives", "1.5", "Alt+Enter");
  await one("only this", ["0.000", "1.500", last]);
  await how(page, 2).selectOption("Stops");
  const stops = (Number(last) + 1).toFixed(3);
  await one("stops", ["0.000", "1.500", stops]);
  await type(2, "Stays", "2");
  await one("stays", ["0.000", "1.500", (Number(last) + 2).toFixed(3)]);
  await page.screenshot({ path: info.outputPath("stays.png") });
  await how(page, 2).selectOption("Own speed");
  await one("its own speed", ["0.000", "1.500", last]);
  await type(2, "In", "900");
  await one("too fast", ["0.000", "1.500", last]);
  const slower = page.getByText(/^Too fast to never go back: [\d.]+ km\/h instead of 900\.0\.$/);
  await expect(slower).toBeVisible();
  await page.screenshot({ path: info.outputPath("too-fast.png") });

  await point(page, 2).getByRole("button", { name: "Choose point 2" }).click();
  await press(page, "Take its time away");
  await one("bends", ["0.000", "", last]);
  await expect(slower).toHaveCount(0);
  await expect(point(page, 2)).toContainText("bends only");
  // It may begin before the scene does.
  for (const [first, at] of [
    ["-3", "-3.000"],
    ["-4", "-4.000"],
    ["0", "0.000"],
  ]) {
    await type(1, "Arrives", first ?? "", "Alt+Enter");
    await one(`from ${first}`, [at ?? "", "", last]);
    await expect(there(page, 2, "Arrives")).toHaveAttribute("placeholder", /^-?\d+\.\d{3}$/);
  }
  await type(2, "Arrives", "1");
  steps += 1;
  await expect(history(page)).toHaveCount(steps);
  await expect(there(page, 2, "Arrives")).toHaveValue("1.000");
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
