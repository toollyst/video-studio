import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { hash, howMany, listen, made, on, SMALL, start } from "./help/film.ts";

const FRAME = 29_400_000;

listen();
test.use({ viewport: { width: 1600, height: 1200 } });

const picture = (page: Page) => page.locator("[data-panel=view] canvas");
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const choice = (page: Page, name: string) => page.getByRole("combobox", { name, exact: true });
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const says = (page: Page) => page.locator("[data-lens]");
const guides = (page: Page) => page.locator("[data-panel=view] [data-guides]");

async function open(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(history(page).first()).toBeVisible();
}
const enter = async (page: Page, name: string, text: string) => {
  await field(page, name).fill(text);
  await page.keyboard.press("Enter");
  await field(page, name).blur();
};
/** The shot on screen, whose camera is what the fields are about. */
const chooseShot = (page: Page) => page.locator("[data-shot]").first().click();

test("a camera has a sensor and a lens, and says what it sees", async ({ page }, info) => {
  test.setTimeout(90_000);
  await open(page);
  await chooseShot(page);
  await expect(says(page)).toContainText("100% of the width of the sensor and 100% of its height");
  await choice(page, "Sensor").selectOption("Full frame");
  await expect(says(page)).toContainText("100% of the width of the sensor and 84% of its height");
  await enter(page, "How much it sees", "90");
  await expect(field(page, "Length of the lens")).toHaveValue("18");
  await expect(choice(page, "A usual one")).toHaveValue("18");
  await expect(says(page)).toContainText("Sees 90° across");
  // The next one, and the one before.
  await page.keyboard.press("]");
  await expect(field(page, "Length of the lens")).toHaveValue("25");
  // Two at once go two on, however slow the picture is.
  await page.keyboard.press("]");
  await page.keyboard.press("]");
  await expect(field(page, "Length of the lens")).toHaveValue("50");
  await page.keyboard.press("[");
  await expect(field(page, "Length of the lens")).toHaveValue("35");
  await page.keyboard.press("[");
  await expect(field(page, "Length of the lens")).toHaveValue("25");
  await choice(page, "from").selectOption("up");
  await enter(page, "How much it sees", "27");
  await expect(field(page, "Length of the lens")).toHaveValue("42.17");
  await page.screenshot({ path: info.outputPath("lens.png") });
  await press(page, "Undo");
  await expect(field(page, "Length of the lens")).toHaveValue("25");
  await enter(page, "sensor width", "24");
  await expect(choice(page, "Sensor")).toHaveValue("");
  // What is not 0 does not look like it.
  await enter(page, "How much it sees", "0.01");
  await expect(field(page, "How much it sees")).toHaveValue("0.01");
  await enter(page, "Length of the lens", "0.004");
  await expect(field(page, "Length of the lens")).toHaveValue("0.004");
});

test("every ratio is another picture, and none of it is black", async ({ page }, info) => {
  test.setTimeout(90_000);
  await open(page);
  await chooseShot(page);
  await choice(page, "Sensor").selectOption("Full frame");
  for (const [ratio, wide, high, part] of [
    ["9:16", 1080, 1920, "38% of the width of the sensor and 100%"],
    ["1.43", 1544, 1080, "95% of the width of the sensor and 100%"],
    ["2.39", 1920, 804, "100% of the width of the sensor and 63%"],
  ] as const) {
    await choice(page, "Aspect").selectOption(ratio);
    await expect(field(page, "Width")).toHaveValue(String(wide));
    await expect(field(page, "Height")).toHaveValue(String(high));
    await expect(says(page)).toContainText(part);
    const at = (await picture(page).boundingBox()) ?? { width: 0, height: 1 };
    expect(Math.abs(at.width / at.height / (wide / high) - 1)).toBeLessThan(0.02);
    await page.screenshot({ path: info.outputPath(`${ratio.replace(":", "x")}.png`) });
  }
  await enter(page, "Ratio of the sides", "1000");
  await expect(page.getByText('"1000" is no ratio from 0.05 to 20')).toBeVisible();
  await enter(page, "Ratio of the sides", "2.2");
  await expect(field(page, "Height")).toHaveValue("872");
  await expect(choice(page, "Aspect")).toHaveValue("2.20");
});

test("guides lie over the picture, and are in no file", async ({ page }, info) => {
  test.setTimeout(120_000);
  await start(page, info, 2 * FRAME, 2 * FRAME, "", SMALL);
  const steps = await howMany(history(page));
  const films: string[][] = [];
  for (const isOn of [false, true]) {
    if (isOn) {
      await press(page, "Guides");
      await expect(guides(page).locator("line")).toHaveCount(4);
      await page.getByLabel("Middle of it", { exact: true }).click();
      await page.getByLabel("Safe areas", { exact: true }).click();
      await choice(page, "Also as").selectOption("9:16");
      await choice(page, "and as").selectOption("2.39");
      await expect(guides(page).locator("rect")).toHaveCount(4);
      await expect(guides(page).locator("[data-guide='9:16'] text")).toHaveText("9:16");
      // Exactly as wide as a picture of that ratio would be.
      const [all, cut] = await Promise.all([
        picture(page).boundingBox(),
        guides(page).locator("[data-guide='9:16'] rect").boundingBox(),
      ]);
      const wide = ((all?.height ?? 0) * 9) / 16;
      expect(Math.abs((cut?.width ?? 0) - wide)).toBeLessThan(3);
      await page.screenshot({ path: info.outputPath("guides.png") });
    }
    await on(page).pictures.click();
    const zip = await made(info, "Two shots-pictures.zip", `film${isOn}.zip`);
    const folder = info.outputPath(`pictures${isOn}`);
    execFileSync("unzip", ["-q", zip, "-d", folder]);
    films.push(readdirSync(folder).map((name) => hash(readFileSync(join(folder, name)))));
  }
  expect(films[0]?.length).toBe(4);
  expect(films[1]).toEqual(films[0]);
  await expect(history(page)).toHaveCount(steps);
  await press(page, "Guides");
  await expect(guides(page)).toHaveCount(0);
});
