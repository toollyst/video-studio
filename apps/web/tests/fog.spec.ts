import { expect, type Page, test } from "@playwright/test";
import { hash, listen } from "./help/film.ts";

listen();
test.use({ viewport: { width: 1600, height: 1300 } });

const field = (page: Page, name: string) => page.getByLabel(name, { exact: true }).first();
const behind = (page: Page) =>
  page.getByRole("combobox", { name: "Behind everything", exact: true });
const looks = async (page: Page) =>
  hash(
    await page.locator("[data-panel=view] canvas").screenshot({
      style: "[data-panel=small], [data-arrow], [data-spin] { visibility: hidden }",
    }),
  );
/** Waits until the picture is another one than before, and stays as it is. */
async function another(page: Page, ...before: string[]) {
  let last = "";
  await expect
    .poll(async () => {
      const [old, now] = [last, await looks(page)];
      last = now;
      return now === old && !before.includes(now);
    })
    .toBe(true);
  return last;
}
async function types(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await field(page, name).press("Enter");
}
async function open(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
}

const said = (page: Page) =>
  page.getByRole("list", { name: "Fog of the scene" }).getByRole("listitem");
test("a fog comes, changes over time and goes", async ({ page }, info) => {
  test.setTimeout(90_000);
  await open(page);
  await behind(page).selectOption("hour");
  await types(page, "Hour", "9");
  const clear = await another(page, "");
  await field(page, "Fog").click();
  // What a new one is like.
  await expect(field(page, "One sees")).toHaveValue("391");
  await expect(field(page, "Half of it after")).toHaveValue("20");
  const first = await another(page, clear);
  await types(page, "One sees", "20");
  await expect(field(page, "One sees")).toHaveValue("20");
  const thick = await another(page, clear, first);
  // What is not possible is said in meters, and as far as one likes is.
  for (const none of ["0", "0.1", "-5"]) {
    await types(page, "One sees", none);
    await expect(page.getByRole("alert")).toContainText('"sight" goes from 0.3912 meters up');
    await expect(field(page, "One sees")).toHaveValue("20");
  }
  await types(page, "One sees", "1000000");
  await expect(field(page, "One sees")).toHaveValue("1000000");
  await types(page, "One sees", "20");
  await page.screenshot({ path: info.outputPath("fog.png") });

  // The same at any height, and back.
  await field(page, "The same at any height").click();
  await expect(field(page, "Half of it after")).toHaveCount(0);
  await another(page, thick);
  await field(page, "The same at any height").click();
  await expect.poll(() => looks(page)).toBe(thick);

  // How much of it lies between the lights and things is another number.
  await expect(field(page, "It takes from lights")).toHaveValue("1");
  await types(page, "It takes from lights", "0");
  await another(page, thick);
  await types(page, "It takes from lights", "1");
  await expect.poll(() => looks(page)).toBe(thick);

  // The light of the sun stays close around it, or comes back to where it is from.
  await expect(field(page, "How close to it")).toHaveValue("0.7");
  await types(page, "How close to it", "-0.7");
  await another(page, thick);
  await types(page, "How close to it", "1");
  await expect(page.getByRole("alert")).toContainText('"ahead"');
  await types(page, "How close to it", "0.7");
  await expect.poll(() => looks(page)).toBe(thick);

  // A color of its own has nothing of the sun.
  await field(page, "A color of its own").click();
  await expect(field(page, "Color of the fog")).toHaveValue("#ccd9e6");
  await expect(field(page, "Around the sun")).toHaveCount(0);
  await expect(field(page, "How close to it")).toHaveCount(0);
  await another(page, thick);
  await field(page, "A color of its own").click();
  await expect.poll(() => looks(page)).toBe(thick);
  await types(page, "Around the sun", "1");
  const sunny = await another(page, thick);

  // It lifts until the second shot.
  await field(page, "The fog changes over time").click();
  await expect(said(page)).toHaveCount(1);
  await types(page, "Frame", "48");
  await types(page, "One sees", "");
  await expect(said(page)).toHaveCount(2);
  await expect(field(page, "One sees")).toHaveValue("");
  await expect(said(page).last()).toContainText("one sees without end");
  await types(page, "Frame", "24");
  await expect(field(page, "One sees")).toHaveValue("40");
  await types(page, "Frame", "0");
  await expect.poll(() => looks(page)).toBe(sunny);
  await said(page).last().getByRole("button", { name: "Take out" }).click();
  await expect(said(page)).toHaveCount(1);
  await field(page, "The fog changes over time").click();
  await expect(said(page)).toHaveCount(0);
  await expect.poll(() => looks(page)).toBe(sunny);

  await field(page, "Fog").click();
  await expect(field(page, "One sees")).toHaveCount(0);
  await expect.poll(() => looks(page)).toBe(clear);
});

test("in front of one color things fade into that", async ({ page }, info) => {
  await open(page);
  await behind(page).selectOption("color");
  const clear = await another(page, "");
  await field(page, "Fog").click();
  await expect(field(page, "Around the sun")).toHaveCount(0);
  await types(page, "One sees", "15");
  await another(page, clear);
  await page.screenshot({ path: info.outputPath("fades.png") });
});
