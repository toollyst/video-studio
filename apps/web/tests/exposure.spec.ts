import { expect, type Locator, type Page, test } from "@playwright/test";
import { hash, howMany, listen } from "./film.ts";

listen();
test.use({ viewport: { width: 1600, height: 1300 } });

const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const says = (page: Page) => page.locator("[data-exposure]");
const keeps = (page: Page) => field(page, "Keep the brightness of the scene");
const picture = (page: Page) => page.locator("[data-panel=view] canvas");
const looks = async (page: Page) => hash(await picture(page).screenshot());

async function open(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(history(page).first()).toBeVisible();
  await page.locator("[data-shot]").first().click();
  await expect(says(page)).toBeVisible();
}
const enter = async (page: Page, name: string, text: string) => {
  await field(page, name).fill(text);
  await page.keyboard.press("Enter");
  await field(page, name).blur();
};
/** A picture that stays as it is. */
async function still(page: Page) {
  let last = "";
  await expect
    .poll(async () => {
      const [before, now] = [last, await looks(page)];
      last = now;
      return before === now;
    })
    .toBe(true);
  return last;
}
const press = (is: Locator) => is.click();

test("a camera is set like a real one, and stays as bright as its scene", async ({
  page,
}, info) => {
  test.setTimeout(90_000);
  await open(page);
  await expect(says(page)).toContainText("The filter takes 9.4 stops of light");
  await expect(says(page)).toContainText("1/48 s");
  const before = await still(page);
  await enter(page, "Aperture f/", "22");
  await expect(says(page)).toContainText("The filter takes 3.5 stops of light");
  expect(await still(page)).toBe(before);
  await enter(page, "ISO", "100");
  await enter(page, "Shutter angle", "45");
  await expect(says(page)).toContainText("1/192 s");
  await expect(says(page)).toContainText("1.5 stops of light are missing");
  expect(await still(page)).toBe(before);

  // As on a real one from here on. That alone is no other picture.
  const steps = await howMany(history(page));
  await press(keeps(page));
  await expect(keeps(page)).not.toBeChecked();
  await expect(field(page, "Brighter by")).toHaveValue("1.5");
  await expect(history(page)).toHaveCount(steps + 1);
  expect(await still(page)).toBe(before);
  await enter(page, "Aperture f/", "11");
  await expect(says(page)).toContainText("The picture is 2 stops brighter than the scene says");
  const bright = await still(page);
  expect(bright).not.toBe(before);

  // Where nothing can be seen any more there are stripes, and how much that is, is said.
  await enter(page, "Brighter by", "4");
  await expect(says(page)).toContainText("4.5 stops brighter");
  const plain = await still(page);
  const stripes = page.getByRole("button", { name: "Show what is too bright" });
  await press(stripes);
  await expect(page.locator("[data-meter]")).toContainText("above middle grey");
  await expect(page.locator("[data-meter]")).toContainText("% of the picture is all white");
  const striped = await still(page);
  expect(striped).not.toBe(plain);
  await page.screenshot({ path: info.outputPath("stripes.png") });
  await press(stripes);
  await expect(page.locator("[data-meter]")).toHaveCount(0);
  await expect.poll(() => looks(page)).toBe(plain);

  // Back to what the scene says.
  await press(keeps(page));
  await enter(page, "Brighter by", "0");
  await expect(says(page)).not.toContainText("than the scene says");
  await expect.poll(() => looks(page)).toBe(before);
});

test("a scene says how bright it is for all of its cameras", async ({ page }) => {
  test.setTimeout(60_000);
  await open(page);
  const before = await still(page);
  await enter(page, "Exposure of the scene", "13");
  await expect(says(page)).toContainText("The filter takes 7.4 stops of light");
  await expect.poll(() => looks(page)).not.toBe(before);
  await enter(page, "Exposure of the scene", "15");
  await expect.poll(() => looks(page)).toBe(before);
});

test("the aperture can change over time", async ({ page }) => {
  test.setTimeout(60_000);
  await open(page);
  const before = await still(page);
  await field(page, "Aperture over time").click();
  await expect(field(page, "Aperture over time")).toBeChecked();
  // At another moment it is another key, and in between it is something in between.
  await enter(page, "Frame", "48");
  await enter(page, "Aperture f/", "16");
  await expect(says(page)).toContainText("The filter takes 4.4 stops");
  await enter(page, "Frame", "24");
  await expect(says(page)).toContainText(/The filter takes [5-7](\.\d)? stops/);
  await enter(page, "Frame", "0");
  await expect(says(page)).toContainText("The filter takes 9.4 stops");
  await expect.poll(() => looks(page)).toBe(before);
});

test("what moves while the shutter is open leaves a streak", async ({ page }, info) => {
  await open(page);
  await enter(page, "Frame", "24");
  const before = await still(page);
  await enter(page, "Motion blur", "1");
  await expect(async () => expect(await still(page)).not.toBe(before)).toPass();
  await page.screenshot({ path: info.outputPath("streaks.png") });
  const half = await still(page);
  await enter(page, "Shutter angle", "360");
  await expect(async () => expect(await still(page)).not.toBe(half)).toPass();
  const around = await still(page);
  await enter(page, "Shutter opens", "0");
  await expect(async () => expect(await still(page)).not.toBe(around)).toPass();
  await enter(page, "Motion blur", "0");
  await expect(async () => expect(await still(page)).toBe(before)).toPass();
});
