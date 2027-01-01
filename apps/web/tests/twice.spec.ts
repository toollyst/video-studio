import { expect, type Locator, type Page, test } from "@playwright/test";
import { listen } from "./help/film.ts";

listen();

/** As a mouse with a worn button does it: no time between both. */
const twice = (button: Locator) =>
  button.evaluate((is: HTMLElement) => {
    is.click();
    is.click();
  });
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const shots = (page: Page) => page.locator("main .blocks > [data-shot]");

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
}

test("what is made twice in a hurry has two names and stands in order", async ({ page }) => {
  await open(page);
  await twice(button(page, "+ Marker"));
  const flags = page.getByRole("list", { name: "Markers" });
  await expect(flags).toContainText("Marker 1");
  await expect(flags).toContainText("Marker 2");

  await twice(button(page, "+ Shot"));
  await expect(shots(page)).toHaveCount(4);
  await expect(shots(page)).toHaveText([/001-0010/, /001-0015/, /001-0017/, /001-0020/]);

  await twice(button(page, "New film"));
  const films = page.getByRole("combobox", { name: "Film", exact: true }).locator("option");
  await expect(films).toHaveText(["Film", "Film 2", "Film 3"]);
});

test("both ends of a part, and a film that goes faster and faster", async ({ page }) => {
  await open(page);
  await page.getByLabel("Frame", { exact: true }).fill("55");
  await page.evaluate(() => {
    const press = (name: string) =>
      [...document.querySelectorAll("button")].find((is) => is.textContent === name)?.click();
    press("Part from here");
    press("Part to here");
  });
  await expect(page.locator("[data-part]")).toHaveAttribute("data-part", "55-55");
  await button(page, "Whole film").click();
  await twice(button(page, "Faster"));
  await expect(page.locator('[data-rate="2"]')).toBeVisible();
});

test("a part is taken out once", async ({ page }) => {
  await open(page);
  const go = async (frame: string) => {
    await page.getByLabel("Frame", { exact: true }).fill(frame);
    await page.getByLabel("Frame", { exact: true }).press("Enter");
    await expect(page.getByLabel("Frame", { exact: true })).toHaveValue(frame);
  };
  await page.getByText("More or less time").click();
  await go("10");
  await button(page, "Part from here").click();
  await go("19");
  await button(page, "Part to here").click();
  await expect(shots(page).first()).toContainText("60 f");
  await twice(button(page, "Take the part out"));
  await expect(shots(page).first()).toContainText("50 f");
  await expect(button(page, "Take the part out")).toBeDisabled();
  await button(page, "Undo").click();
  await expect(shots(page).first()).toContainText("60 f");
});
