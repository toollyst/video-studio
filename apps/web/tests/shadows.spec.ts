import { expect, type Page, test } from "@playwright/test";
import { hash, listen } from "./help/film.ts";
import { shaded } from "./help/looks.ts";

listen();
test.use({ viewport: { width: 1600, height: 1300 } });

const field = (page: Page, name: string) => page.getByLabel(name, { exact: true }).first();
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
/** The picture without what lies over it, which moves the chosen thing. */
const looks = async (page: Page) =>
  hash(
    await page.locator("[data-panel=view] canvas").screenshot({
      style: "[data-panel=small], [data-arrow], [data-spin] { visibility: hidden }",
    }),
  );

/** Waits until the picture is another one than before, and stays as it is. */
async function another(page: Page, before: string) {
  let last = before;
  await expect
    .poll(async () => {
      const [old, now] = [last, await looks(page)];
      last = now;
      return now === old && now !== before;
    })
    .toBe(true);
  return last;
}

test("a thing throws a shadow, unless it or the sun does not", async ({ page }, info) => {
  test.setTimeout(90_000);
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles(shaded(info));
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  const tree = page.getByRole("tree", { name: "In this scene" });
  await tree.locator("[aria-selected]").filter({ hasText: "Ball" }).first().click();
  await expect(field(page, "Throws a shadow")).toBeChecked();
  const was = await another(page, "");
  await page.screenshot({ path: info.outputPath("shadow.png") });
  await field(page, "Throws a shadow").click();
  await expect(field(page, "Throws a shadow")).not.toBeChecked();
  const without = await another(page, was);
  await page.keyboard.press("Control+z");
  await expect.poll(() => looks(page)).toBe(was);

  // From one moment on it has none any more.
  await field(page, "Shadow over time").click();
  await expect(field(page, "Shadow over time")).toBeChecked();
  await page.keyboard.press("Control+z");
  await expect(field(page, "Shadow over time")).not.toBeChecked();

  // Nothing throws one in the sun that every scene has.
  const day = field(page, "Shadows of the sun, as long as none stands in the scene");
  await expect(day).toBeChecked();
  await day.click();
  await expect(day).not.toBeChecked();
  const bare = await another(page, was);
  await page.screenshot({ path: info.outputPath("bare.png") });
  await page.keyboard.press("Control+z");
  await expect(day).toBeChecked();
  await expect.poll(() => looks(page)).toBe(was);

  // A sun of their own instead of the one that every scene has.
  await press(page, "+ Make");
  await press(page, "Sun");
  await field(page, "Name of the new one").press("Enter");
  const made = page.getByRole("listitem").filter({ hasText: "Sun 1" });
  await made.getByText("Put in the scene").click();
  await expect(field(page, "Shadows")).toBeChecked();
  const lit = await another(page, was);
  await field(page, "Shadows").click();
  await expect(field(page, "Shadows")).not.toBeChecked();
  const all = await another(page, lit);
  expect(new Set([was, without, bare, lit, all]).size).toBe(5);
  await page.screenshot({ path: info.outputPath("no-shadow.png") });
});
