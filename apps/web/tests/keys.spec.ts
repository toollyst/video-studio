import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";

test.use({ viewport: { width: 1601, height: 1400 } });
listen();

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const picture = (page: Page) =>
  page.locator("[data-panel=view] canvas").screenshot({
    style: "[data-panel=view] svg { visibility: hidden }",
  });

async function chooseBox(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  await press(page, "Box (prop)");
}

test("size, color and whether something is seen change with time", async ({ page }, info) => {
  await chooseBox(page);
  const history = page.getByRole("list", { name: "History" }).getByRole("listitem");
  const [begin, first] = [await howMany(history), await picture(page)];
  let steps = begin;
  /** One step more in the history. */
  const one = async (what: string) => {
    steps += 1;
    await expect(history, what).toHaveCount(steps);
    await page.screenshot({ path: info.outputPath(`${steps - begin} ${what}.png`) });
  };
  const to = async (name: string, text: string) => {
    await field(page, name).fill(text);
    await page.keyboard.press("Enter");
  };
  const frame = (n: string) => to("Frame", n);
  const from = (path: string) => page.locator(`[data-field="${path}"] [data-from]`);
  const [here, away] = ["Size: key here", "Size: take this key away"].map((name) =>
    page.getByRole("button", { name, exact: true }),
  ) as [ReturnType<Page["getByRole"]>, ReturnType<Page["getByRole"]>];

  // It becomes larger from the beginning to one second.
  await expect(from("at.s")).toHaveText("● usual");
  await field(page, "Size over time").click();
  await one("size over time");
  await expect(from("at.s")).toHaveText("● over time");
  await expect(away).toBeVisible();
  await frame("24");
  await expect(here).toBeVisible();
  const small = await picture(page);
  await to("Size", "2");
  await one("twice as large after a second");
  await expect(away).toBeVisible();
  await expect.poll(async () => small.equals(await picture(page))).toBe(false);
  await expect(field(page, "size")).toHaveValue("2");
  await press(page, "Size: previous key");
  await expect(field(page, "Frame")).toHaveValue("0");
  await expect(field(page, "Size")).toHaveValue("1");
  await page.getByRole("combobox", { name: "Size goes on" }).selectOption("Straight");
  await one("evenly");

  // Its color is its own only where it stands here.
  await field(page, "Color over time").click();
  await one("color over time");
  await expect(from("materials.main.base.base_color")).toHaveText("● over time");
  await frame("24");
  const grey = await picture(page);
  const color = page.locator('[data-field="materials.main.base.base_color"] input[type=color]');
  await color.fill("#e02010");
  await one("red after a second");
  await expect.poll(async () => grey.equals(await picture(page))).toBe(false);

  const red = await picture(page);
  await field(page, "Visible").click();
  await one("not seen");
  await expect(from("show.picture")).toHaveText("● here in the scene");
  await expect.poll(async () => red.equals(await picture(page))).toBe(false);
  await field(page, "Visible").click();
  await one("seen");
  await expect.poll(async () => red.equals(await picture(page))).toBe(true);

  await frame("12");
  await expect(field(page, "Size")).toHaveValue("1.5");
  await expect(here).toBeVisible();
  await frame("24");
  await expect(field(page, "Size")).toHaveValue("2");
  await away.click();
  await one("one moment less");
  await expect(field(page, "Size")).toHaveValue("1");
  await field(page, "Size over time").click();
  await one("the size does not change");
  await expect(from("at.s")).toHaveText("● usual");

  await frame("0");
  for (let n = begin; n < steps; n++) await press(page, "Undo");
  await expect(page.locator('[data-do="history.undo"]').first()).toBeDisabled();
  await expect(from("at.s")).toHaveText("● usual");
  await expect.poll(async () => first.equals(await picture(page))).toBe(true);
});

test("what stands somewhere without keys can still be changed for all", async ({ page }, info) => {
  await chooseBox(page);
  await page.locator("li:has-text('Box (prop)') [data-do='placement.drop']").click();
  // The new one alone is chosen now.
  const places = page.locator("[data-placement]");
  await expect(places).toHaveCount(1);
  const names = ["Color over time", "size over time"];
  for (const name of names) {
    await field(page, name).click();
    await expect(field(page, name)).toBeChecked();
  }
  // The one that was there before is as the entity says, and so it changes.
  const color = page.getByRole("group", { name: "Surface" }).locator("input[type=color]").first();
  const below = page.getByText("changes with time, see below");
  await expect(below).toHaveCount(0);
  await field(page, "width").fill("3");
  await field(page, "width").press("Enter");
  await color.fill("#e02010");
  await press(page, "Box (prop)");
  await press(page, "Previous");
  await expect(page.getByText("Where it stands: 1 of 2")).toBeVisible();
  await expect(places).toHaveCount(1);
  await expect(places.first()).toContainText("size 3, 1.4, 4.2 m");
  await expect(places.first()).toContainText("Color srgb 0.878, 0.125, 0.063");
  await expect(below).toHaveCount(0);
  await page.screenshot({ path: info.outputPath("two.png") });

  // Once both have keys nobody would see it.
  for (const name of names) {
    await places.first().getByLabel(name, { exact: true }).click();
    await expect(below).toHaveCount(1);
  }
  await expect(page.locator("p").filter({ has: field(page, "width") })).toContainText("◆");
  await expect(color).toHaveCount(0);
});
