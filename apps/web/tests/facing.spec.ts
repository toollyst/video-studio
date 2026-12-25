import { expect, type Page, test } from "@playwright/test";
import { listen } from "./film.ts";

test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const choice = (page: Page, name: string) => page.getByRole("combobox", { name, exact: true });
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const picture = (page: Page) =>
  page.locator("[data-panel=view] canvas").screenshot({
    style: "[data-panel=view] svg { visibility: hidden }",
  });

test("a thing looks where it goes, stays as placed, or looks at something", async ({
  page,
}, info) => {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  await press(page, "Box (prop)");
  await field(page, "Frame").fill("36");
  await page.keyboard.press("Enter");
  await expect(choice(page, "Looks")).toHaveValue("along");
  await expect(field(page, "Turns over")).toHaveValue("2.5");
  await expect(page.getByText("It looks where it goes: turn y turns only the path")).toBeVisible();
  const begin = await history(page).count();
  const first = await picture(page);
  let [before, steps] = [first, begin];
  /** One step more in the history, and another picture or the same. */
  const one = async (what: string, shows = true) => {
    steps += 1;
    await expect(history(page), what).toHaveCount(steps);
    if (shows) await expect.poll(async () => before.equals(await picture(page)), what).toBe(false);
    else expect(before.equals(await picture(page)), what).toBe(true);
    before = await picture(page);
    await page.screenshot({ path: info.outputPath(`${steps - begin} ${what}.png`) });
  };

  await field(page, "Turns over").fill("5");
  await page.keyboard.press("Enter");
  await one("over 5 m");
  // From both sides the box is the same.
  await press(page, "Backwards");
  steps += 1;
  await expect(history(page)).toHaveCount(steps);
  const backwards = page.getByRole("button", { name: "Backwards", exact: true });
  await expect(backwards).toHaveAttribute("aria-pressed", "true");
  await expect(field(page, "Turns over")).toHaveValue("5");
  await choice(page, "Looks").selectOption("As placed");
  await one("as placed");
  await choice(page, "Looks").selectOption("Where it goes");
  await one("along");
  expect(first.equals(before)).toBe(true);
  await choice(page, "Turns").selectOption("only the thing");
  await expect(page.getByText("turn y does not show while it looks where it goes")).toBeVisible();
  await choice(page, "Turns").selectOption("the whole path");

  await choice(page, "Looks").selectOption("At something");
  await expect(history(page)).toHaveCount(steps);
  await choice(page, "At").selectOption("Ball");
  await one("at the ball");
  await expect(page.getByText("It looks at Ball: turning it turns only the path")).toBeVisible();
  await field(page, "turn y").fill("10");
  await page.keyboard.press("Enter");
  await one("the path is turned");
  await choice(page, "Turns").selectOption("only the thing");
  await expect(page.getByText("It looks at Ball: turning it does not show")).toBeVisible();
  await field(page, "turn y").fill("40");
  await page.keyboard.press("Enter");
  await one("turned", false);

  await press(page, "Ball (prop)");
  const ball = await page.locator("[data-placement]").getAttribute("data-placement");
  await press(page, "All commands");
  await field(page, "Command").selectOption("placement.delete");
  await field(page, "Arguments").fill(JSON.stringify({ placement: ball }));
  await press(page, "Do");
  await one("the ball is gone");
  await expect(page.getByText("1 thing looked at it. They look where it was.")).toBeVisible();
  await press(page, "Box (prop)");
  await expect(page.getByText("gone, still looks where it was")).toBeVisible();
  const said = page.getByText("Box: what it looks at is gone");
  await expect(said).toHaveText("Not as it should be yet: Box: what it looks at is gone");

  for (let n = begin; n < steps; n++) await press(page, "Undo");
  await expect(page.locator('[data-do="history.undo"]').first()).toBeDisabled();
  await expect(choice(page, "Looks")).toHaveValue("along");
  await expect.poll(async () => first.equals(await picture(page))).toBe(true);
});
