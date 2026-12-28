import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./film.ts";

test.use({ viewport: { width: 1601, height: 1400 } });
listen();

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const picture = (page: Page) =>
  page.locator("[data-panel=view] canvas").screenshot({
    style: "[data-panel=view] svg { visibility: hidden }",
  });

test("angles stay as typed, change with time, and turn it in any order", async ({ page }, info) => {
  test.setTimeout(60_000);
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  await press(page, "Box (prop)");
  const history = page.getByRole("list", { name: "History" }).getByRole("listitem");
  const begin = await howMany(history);
  let steps = begin;
  /** Does something that is one step more in the history. */
  const one = async (what: string, does: Promise<unknown>) => {
    await does;
    steps += 1;
    await expect(history, what).toHaveCount(steps);
    await page.screenshot({ path: info.outputPath(`${steps - begin} ${what}.png`) });
  };
  const to = async (name: string, text: string) => {
    await field(page, name).fill(text);
    await page.keyboard.press("Enter");
  };
  const turned = async (...angles: string[]) => {
    for (const [at, angle] of angles.entries())
      await expect(field(page, `turn ${"xyz"[at]}`)).toHaveValue(angle);
  };
  await to("Frame", "36");
  await expect(field(page, "Frame")).toHaveValue("36");
  const side = await field(page, "turn y").inputValue();
  const first = await picture(page);

  // What was typed stays, and 0 is the begin again.
  await one("x is 100", to("turn x", "100"));
  await turned("100", side, "0");
  await one("z is 20", to("turn z", "20"));
  await turned("100", side, "20");
  await expect.poll(async () => first.equals(await picture(page))).toBe(false);
  await one("z is 0", to("turn z", "0"));
  await one("x is 0", to("turn x", "0"));
  await turned("0", side, "0");
  await expect.poll(async () => first.equals(await picture(page))).toBe(true);

  // Three and a half times around x, which shows when it does not look where it goes.
  await one(
    "as placed",
    page.getByRole("combobox", { name: "Looks", exact: true }).selectOption("As placed"),
  );
  await page.getByText("Precisely", { exact: true }).click();
  await expect(page.locator("[data-overlap]")).toHaveText("Axes overlap 0");
  await one("z precisely", to("Precise turn z", "12.5"));
  await turned("0", side, "12.5");
  await to("Frame", "30");
  await expect(field(page, "Frame")).toHaveValue("30");
  const still = await picture(page);
  await to("Frame", "0");
  await expect(field(page, "Frame")).toHaveValue("0");
  await one("x over time", press(page, "Turn x over time"));
  await to("Frame", "36");
  await one("three and a half times around", to("Precise turn x", "1260"));
  await expect(field(page, "Precise turn x")).toHaveValue("1260");
  await expect(field(page, "Turned x")).toHaveValue("1260");
  await expect(page.locator('[data-field="turn.x"] [data-from]')).toHaveText("● over time");
  await expect(page.locator("[data-overlap]")).toContainText("at most");

  // In another order it looks the same.
  await to("Frame", "30");
  await expect(field(page, "Frame")).toHaveValue("30");
  await expect.poll(async () => still.equals(await picture(page))).toBe(false);
  const before = await picture(page);
  const order = page.getByRole("combobox", { name: "Order of turning" });
  await expect(order).toHaveValue("YXZ");
  await one("another order", order.selectOption("Z outside, Y, X inside (ZYX)"));
  await expect(order).toHaveValue("ZYX");
  await page.screenshot({ path: info.outputPath("precisely.png") });
  const by = [await apart(page, still, before), await apart(page, before, await picture(page))];
  // A tenth of a degree is allowed. That it turns at all makes much more of a difference.
  expect(by[0], `${by}`).toBeGreaterThan(1);
  expect(by[1], `${by}`).toBeLessThan(0.2);

  // A new layer only adds, and its angles do not hold back those of where it stands.
  await one("another layer", press(page, "New layer"));
  await one("z over time there", press(page, "Turn z over time"));
  await one("one more order", order.selectOption("Z outside, X, Y inside (ZXY)"));
  await expect(order).toHaveValue("ZXY");
  await one("y is 25", to("turn y", "25"));
  await expect(field(page, "turn y")).toHaveValue("25");

  for (let n = begin; n < steps; n++) await press(page, "Undo");
  await expect(page.locator('[data-do="history.undo"]').first()).toBeDisabled();
  await to("Frame", "36");
  await turned("0", side, "0");
  await expect.poll(async () => first.equals(await picture(page))).toBe(true);
});

test("an angle that was just made to change with time gets a key", async ({ page }) => {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  await press(page, "Box (prop)");
  await page.getByText("Precisely", { exact: true }).click();
  await expect(page.locator("[data-overlap]")).toBeVisible();
  // All of it comes before the page knows what the button did.
  await page.evaluate(() => {
    const at = (name: string) => document.querySelector<HTMLElement>(`[aria-label="${name}"]`);
    at("Turn x over time")?.click();
    const { set } = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value") ?? {};
    const angle = at("Precise turn x");
    angle?.focus();
    set?.call(angle, "1260");
    angle?.dispatchEvent(new Event("input", { bubbles: true }));
    angle?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  });
  await expect(field(page, "Precise turn x")).toHaveValue("1260");
  // Where it stands is as before.
  await expect(field(page, "turn x")).toHaveValue("0");
  await expect(page.locator('[data-field="turn.x"]')).toContainText("off: 0");
});

/** How much two pictures differ on average, of 255. The page itself reads them. */
function apart(page: Page, a: Buffer, b: Buffer): Promise<number> {
  const both = [a, b].map((png) => png.toString("base64"));
  return page.evaluate(async (both) => {
    const colors = async (text: string) => {
      const bytes = Uint8Array.from(atob(text), (one) => one.charCodeAt(0));
      const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
      const { width, height } = bitmap;
      const context = new OffscreenCanvas(width, height).getContext("2d");
      context?.drawImage(bitmap, 0, 0);
      return context?.getImageData(0, 0, width, height).data ?? new Uint8ClampedArray();
    };
    const [is, was] = await Promise.all(both.map(colors));
    if (!is || !was || is.length !== was.length || is.length === 0) return 255;
    return is.reduce((sum, x, at) => sum + Math.abs(x - (was[at] ?? 0)), 0) / is.length;
  }, both);
}

test("a ball goes up and down alone, as a path, and each axis alone again", async ({
  page,
}, info) => {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  await press(page, "Ball (prop)");
  await page.getByText("Precisely", { exact: true }).click();
  const history = page.getByRole("list", { name: "History" }).getByRole("listitem");
  const to = async (name: string, text: string) => {
    await field(page, name).fill(text);
    await page.keyboard.press("Enter");
    // Until it is done the field shows what was typed, whatever is there.
    await expect(page.locator("[data-unsent]")).toHaveCount(0);
  };
  const go = async (frame: string) => {
    await to("Frame", frame);
    await expect(field(page, "Frame")).toHaveValue(frame);
  };
  const place = (axis: string) => field(page, `Precise place ${axis}`);
  await go("0");
  const [x, y, z] = [
    await place("x").inputValue(),
    await place("y").inputValue(),
    await place("z").inputValue(),
  ];
  const still = await picture(page);
  const begin = await howMany(history);

  await press(page, "Place y over time");
  await expect(page.locator('[data-field="place.y"] [data-from]')).toHaveText("● over time");
  await go("24");
  await to("Precise place y", "3");
  await expect(place("y")).toHaveValue("3");
  await go("40");
  await to("Precise place y", y);
  await expect(place("y")).toHaveValue(y);
  await expect(history).toHaveCount(begin + 3);
  // Only one axis has keys, and the other ones stay where they stand.
  await expect(page.locator('[data-field^="place."]')).toHaveCount(1);
  await expect(place("x")).toHaveValue(x);
  await expect(place("z")).toHaveValue(z);
  await go("24");
  await expect(place("y")).toHaveValue("3");
  await expect.poll(async () => still.equals(await picture(page))).toBe(false);
  const high = await picture(page);
  await page.screenshot({ path: info.outputPath("each axis.png") });

  await press(page, "How close?");
  await expect(page.getByText(/keys, at most 0\.0\d mm and 0\.00° away/)).toBeVisible();
  await expect(history).toHaveCount(begin + 3);
  await press(page, "As a path");
  await expect(history).toHaveCount(begin + 4);
  await expect(page.getByText("a path says where it is, and not each axis alone")).toBeVisible();
  await expect(place("y")).toHaveCount(0);
  expect(await apart(page, high, await picture(page))).toBeLessThan(0.05);
  await page.screenshot({ path: info.outputPath("as a path.png") });

  await press(page, "Each axis alone");
  await expect(history).toHaveCount(begin + 5);
  await expect(place("y")).toHaveValue("3");
  expect(await apart(page, high, await picture(page))).toBeLessThan(0.05);

  for (let n = 0; n < 5; n++) await press(page, "Undo");
  await expect(page.locator('[data-do="history.undo"]').first()).toBeDisabled();
  await go("0");
  await expect(place("y")).toHaveValue(y);
  await expect(page.locator('[data-field^="place."]')).toHaveCount(0);
  await expect.poll(async () => still.equals(await picture(page))).toBe(true);
});
