import { expect, type Page, test } from "@playwright/test";
import { hash, howMany, listen } from "./film.ts";

listen();
test.use({ viewport: { width: 1600, height: 1400 } });

const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const says = (page: Page) => page.locator("[data-sharp]");
const parts = (page: Page) => page.locator("[data-focus] [data-span]");
const picture = (page: Page) => page.locator("[data-panel=view] canvas");
const looks = async (page: Page) =>
  hash(await picture(page).screenshot({ style: ".aiming, svg { visibility: hidden }" }));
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
const enter = async (page: Page, name: string, text: string) => {
  await field(page, name).fill(text);
  await page.keyboard.press("Enter");
  await field(page, name).blur();
};
/** Presses a place of the picture. */
async function pressAt(page: Page, x: number, y: number) {
  const is = await picture(page).boundingBox();
  if (!is) throw new Error("there is no picture");
  await page.mouse.click(is.x + is.width * x, is.y + is.height * y);
}

test("what is pressed in the picture is sharp from then on", async ({ page }, info) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(history(page).first()).toBeVisible();
  await page.locator("[data-shot]").first().click();
  await expect(says(page)).toHaveText("All is sharp.");
  await enter(page, "Aperture f/", "1.2");
  await enter(page, "Length of the lens", "60");
  const before = await still(page);

  await button(page, "Press what is sharp").click();
  await expect(page.locator("[data-aiming=focus]")).toBeVisible();
  const steps = await howMany(history(page));
  await pressAt(page, 0.774, 0.705);
  await expect(history(page)).toHaveCount(steps + 1);
  await expect(says(page)).toHaveText(/^From [\d.]+ m to [\d.]+ m it looks sharp\.$/);
  await expect(parts(page)).toHaveCount(1);
  await expect(parts(page)).toContainText("on Ball");
  const first = await field(page, "Sharp at").inputValue();
  const blurred = await still(page);
  expect(blurred).not.toBe(before);
  await page.screenshot({ path: info.outputPath("focus.png") });

  // Later in the shot something else is, and it takes a while to go there.
  await page.keyboard.press("Escape");
  await expect(page.locator("[data-aiming]")).toHaveCount(0);
  await enter(page, "Frame", "20");
  await enter(page, "Sharp at", "3");
  await expect(parts(page)).toHaveCount(2);
  await expect(parts(page).nth(1)).toContainText("at 3 m");
  await expect(field(page, "takes")).toBeVisible();
  // Half way there it is still near.
  await enter(page, "Frame", "46");
  await expect(field(page, "Sharp at")).toHaveValue("3");

  // Without them it is as it was.
  await parts(page).nth(1).getByRole("button", { name: "Delete" }).click();
  await expect(parts(page)).toHaveCount(1);
  await expect(field(page, "Sharp at")).toHaveValue(first);
  await parts(page).getByRole("button", { name: "Delete" }).click();
  await expect(says(page)).toHaveText("All is sharp.");
});
