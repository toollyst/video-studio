import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { hash, listen } from "./help/film.ts";
import { shaded } from "./help/looks.ts";

listen();
test.use({ viewport: { width: 1600, height: 1300 } });

/** The first one, because what changes over time is in a list below too. */
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true }).first();
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
/** The picture without what lies over it, which moves the chosen thing. */
const picture = (page: Page) =>
  page.locator("[data-panel=view] canvas").screenshot({
    style: "[data-panel=small], [data-arrow], [data-spin] { visibility: hidden }",
  });
const looks = async (page: Page) => hash(await picture(page));

async function enter(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await page.keyboard.press("Enter");
  await field(page, name).blur();
}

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

/** A scene into which no daylight comes. */
async function night(page: Page, info: TestInfo) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles(shaded(info));
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(history(page).first()).toBeVisible();
  const day = await looks(page);
  await enter(page, "Exposure of the scene", "6");
  await enter(page, "Daylight", "0");
  await expect(field(page, "Daylight")).toHaveValue("0");
  return another(page, day);
}

async function put(page: Page, kind: string) {
  await press(page, "+ Make");
  await press(page, kind);
  await field(page, "Name of the new one").press("Enter");
  const row = page.getByRole("listitem").filter({ hasText: `${kind} 1` });
  await row.getByText("Put in the scene").click();
  await expect(page.getByRole("combobox", { name: "Shines as", exact: true })).toBeVisible();
}

test("a dark room is lit by a lamp and a spotlight", async ({ page }, info) => {
  test.setTimeout(90_000);
  const dark = await night(page, info);
  await put(page, "Lamp");
  const lit = await another(page, dark);
  await expect(field(page, "Power")).toHaveValue("800");
  // The ball stands in its way, unless nothing shall.
  await expect(field(page, "Shadows")).toBeChecked();
  await field(page, "Shadows").click();
  await another(page, lit);
  await field(page, "Shadows").click();
  await expect.poll(() => looks(page)).toBe(lit);
  await enter(page, "Temperature K", "2700");
  const warm = await another(page, lit);

  // As bright in its middle as so many candles, and only as far as somebody says.
  await page
    .getByRole("combobox", { name: "Power in", exact: true })
    .selectOption({ label: "candela, in its middle" });
  const candles = await another(page, warm);
  await expect(field(page, "Ends after")).toHaveCount(0);
  await field(page, "Lights only so far").click();
  await expect(field(page, "Ends after")).toHaveValue("10");
  await enter(page, "Ends after", "1");
  await another(page, candles);
  await field(page, "Lights only so far").click();
  await expect.poll(() => looks(page)).toBe(candles);

  // One that ends nowhere begins to with what is usual.
  await page.getByLabel("Ends after over time", { exact: true }).click();
  await expect(field(page, "Ends after")).toHaveValue("10");
  await page.keyboard.press("Control+z");
  await expect.poll(() => looks(page)).toBe(candles);

  // A light that is not seen is off.
  await field(page, "Visible").click();
  await expect.poll(() => looks(page)).toBe(dark);
  await page.keyboard.press("Control+z");
  await expect.poll(() => looks(page)).toBe(candles);

  await put(page, "Spotlight");
  const both = await another(page, candles);
  const cone = page.locator("[data-cone]");
  await expect(cone).toHaveText("Fully bright 31.5° wide, and dark beyond 45°.");
  await enter(page, "Cone", "20");
  await enter(page, "Soft edge", "0");
  await expect(cone).toHaveText("Fully bright 20° wide, and dark beyond 20°.");
  await another(page, both);
  await page.screenshot({ path: info.outputPath("lamps.png") });

  // As a sun it keeps what every light has.
  await enter(page, "Temperature K", "4000");
  await page
    .getByRole("combobox", { name: "Shines as", exact: true })
    .selectOption({ label: "Sun" });
  await expect(field(page, "Lux")).toHaveValue("100000");
  await expect(field(page, "Temperature K")).toHaveValue("4000");
  await expect(cone).toHaveCount(0);

  // What no light can be is said, and does nothing.
  await enter(page, "Lux", "-5");
  await expect(field(page, "Lux")).not.toHaveValue("-5");
});

test("whoever looks around sees where the lamps are", async ({ page }, info) => {
  test.setTimeout(60_000);
  await night(page, info);
  await put(page, "Spotlight");
  await enter(page, "Power", "0");
  await expect(field(page, "Power")).toHaveValue("0");
  const plan = async () => hash(await page.locator("[data-panel=plan] canvas").screenshot());
  let before = "";
  await expect
    .poll(async () => {
      const [old, now] = [before, await plan()];
      before = now;
      return now === old;
    })
    .toBe(true);
  await page.screenshot({ path: info.outputPath("plan.png") });
  // It is seen there how wide it shines, also when it is off.
  await enter(page, "Cone", "90");
  await expect.poll(plan).not.toBe(before);
});

test("its power goes over time", async ({ page }, info) => {
  test.setTimeout(60_000);
  await night(page, info);
  await put(page, "Lamp");
  await field(page, "Power over time").click();
  await expect(field(page, "Power over time")).toBeChecked();
  const bright = await looks(page);
  await enter(page, "Frame", "48");
  await enter(page, "Power", "0");
  await enter(page, "Frame", "24");
  await expect(field(page, "Power")).toHaveValue("400");
  await enter(page, "Frame", "0");
  await expect(field(page, "Power")).toHaveValue("800");
  await expect.poll(() => looks(page)).toBe(bright);
});
