import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";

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

/** Where all points of the path are seen in the picture. */
const pathOf = async (page: Page) => {
  const points = page.locator("[data-panel=view] [data-point] > rect");
  await expect(points.nth(1)).toBeAttached();
  return points.evaluateAll((all) =>
    all.map((one) => `${one.getAttribute("x")} ${one.getAttribute("y")}`).join(),
  );
};

/** While the box is on its way, half of it still ahead. */
async function openTheBox(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  await press(page, "Box (prop)");
  await field(page, "Frame").fill("36");
  await page.keyboard.press("Enter");
  await expect(choice(page, "Looks")).toHaveValue("along");
}

test("a thing looks where it goes, stays as placed, or looks at something", async ({
  page,
}, info) => {
  await openTheBox(page);
  await expect(field(page, "Turns over")).toHaveValue("2.5");
  await expect(page.getByText("It looks where it goes: turn y turns only the path")).toBeVisible();
  const begin = await howMany(history(page));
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
  await choice(page, "Turn y turns").selectOption("only the thing");
  await expect(page.getByText("turn y does not show while it looks where it goes")).toBeVisible();
  await choice(page, "Turn y turns").selectOption("the whole path");

  await choice(page, "Looks").selectOption("At something");
  await expect(history(page)).toHaveCount(steps);
  await choice(page, "At").selectOption("Ball");
  await one("at the ball");
  await expect(
    page.getByText("It looks at Ball: turn y turns only the path, turn x and z do not show"),
  ).toBeVisible();
  await field(page, "turn y").fill("10");
  await page.keyboard.press("Enter");
  await one("the path is turned");
  await choice(page, "Turn y turns").selectOption("only the thing");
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

test("a thing that leans keeps its path, and shows it on its way", async ({ page }, info) => {
  await openTheBox(page);
  await expect(page.getByText("in the new way")).toHaveCount(0);
  const path = await pathOf(page);
  const begin = await howMany(history(page));
  const pictures = [await picture(page)];
  for (const [i, [name, angle]] of [
    ["turn x", "30"] as const,
    ["turn z", "20"] as const,
    // Lying flat, around z is the same as around y.
    ["turn x", "90"] as const,
  ].entries()) {
    await field(page, name).fill(angle);
    await page.keyboard.press("Enter");
    await expect(history(page)).toHaveCount(begin + i + 1);
    await expect.poll(async () => pictures[i]?.equals(await picture(page)), name).toBe(false);
    await expect(field(page, name)).toHaveValue(angle);
    pictures.push(await picture(page));
    expect(await pathOf(page)).toBe(path);
    await page.screenshot({ path: info.outputPath(`${name} ${angle}.png`) });
  }
  for (const before of pictures.slice(0, -1).reverse()) {
    await press(page, "Undo");
    await expect.poll(async () => before?.equals(await picture(page))).toBe(true);
  }
});

test("a thing on its head can lean further and come back, and its path stays", async ({
  page,
}, info) => {
  await openTheBox(page);
  const path = await pathOf(page);
  const begin = await howMany(history(page));
  const first = await picture(page);
  const backwards = page.getByRole("button", { name: "Backwards", exact: true });
  await page.screenshot({ path: info.outputPath("0 begin.png") });
  for (const [i, [name, angle]] of [
    ["turn z", "180"] as const,
    ["turn x", "10"] as const,
    ["turn z", "0"] as const,
    ["turn x", "0"] as const,
  ].entries()) {
    await field(page, name).fill(angle);
    await page.keyboard.press("Enter");
    await expect(history(page)).toHaveCount(begin + i + 1);
    await expect(field(page, name)).toHaveValue(angle);
    expect(await pathOf(page)).toBe(path);
    await page.screenshot({ path: info.outputPath(`${i + 1} ${name} ${angle}.png`) });
  }
  for (const name of ["turn x", "turn y", "turn z"]) {
    await expect(field(page, name)).toHaveValue("0");
  }
  await expect(backwards).toHaveAttribute("aria-pressed", "false");
  await expect.poll(async () => first.equals(await picture(page))).toBe(true);
  // Straight down, around z is like around y, and still it is z that was typed.
  for (const [i, [name, angle]] of [
    ["turn x", "90"] as const,
    ["turn z", "30"] as const,
  ].entries()) {
    await field(page, name).fill(angle);
    await page.keyboard.press("Enter");
    await expect(history(page)).toHaveCount(begin + i + 5);
    expect(await pathOf(page)).toBe(path);
  }
  for (const [name, angle] of Object.entries({ "turn x": "90", "turn y": "0", "turn z": "30" })) {
    await expect(field(page, name)).toHaveValue(angle);
  }
});

test("a thing that begins later waits as it will go, or as somebody says", async ({
  page,
}, info) => {
  await openTheBox(page);
  const before = choice(page, "Before it starts");
  const facing = page.locator("[data-panel=values]").getByText(/^now: .* facing /);
  const go = async (frame: string) => {
    await field(page, "Frame").fill(frame);
    await page.keyboard.press("Enter");
  };
  const looks = async () => (await facing.textContent())?.split("facing ")[1]?.split(" · ")[0];
  // Where it looks in the first frame. In the one before it is on its way.
  const begins = "0.98, 0.00, 0.21";
  await expect.poll(looks).not.toBe(begins);
  await go("0");
  await expect.poll(looks).toBe(begins);
  const begin = await howMany(history(page));
  await field(page, "Later by").fill("1s");
  await page.keyboard.press("Enter");
  await expect(history(page)).toHaveCount(begin + 1);
  const waits = await before.inputValue();
  await go("12");
  await expect.poll(looks).toBe(begins);
  await page.screenshot({ path: info.outputPath(`later, ${waits}.png`) });

  await before.selectOption("As placed");
  await expect.poll(looks).toBe("0.00, 0.00, 1.00");
  await expect(before).toHaveValue("start");
  await page.screenshot({ path: info.outputPath("as placed.png") });
  await press(page, "Looks there from here on");
  await expect.poll(looks).toBe(begins);
  await expect(before).toHaveValue("here");
  await expect(before.locator("option:checked")).toHaveText(
    "Where it will go, from 00:00:00:12 on",
  );
  await go("11");
  await expect.poll(looks).toBe("0.00, 0.00, 1.00");
  await page.screenshot({ path: info.outputPath("from here on.png") });
  await before.selectOption("Where it will go");
  await expect.poll(looks).toBe(begins);
  await expect(history(page)).toHaveCount(begin + 4);
  for (let n = 0; n < 4; n++) await press(page, "Undo");
  await go("0");
  await expect.poll(looks).toBe(begins);
});
