import { execFileSync } from "node:child_process";
import { expect, type Page, test } from "@playwright/test";
import { inFull, looksLike } from "./looks.ts";
import { settled } from "./saver.ts";
import { still } from "./still.ts";

// The picture has room for exactly 960 × 540 then.
test.beforeEach(({ context }) => inFull(context));
test.use({ viewport: { width: 1601, height: 1200 } });
test.setTimeout(120_000);

let errors: string[] = [];
test.beforeEach(async ({ page }) => {
  errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await open(page, "tests/projects/colors");
  await matches(page, "aces2");
});
test.afterEach(() => expect(errors).toEqual([]));

async function open(page: Page, project: string) {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(project);
  await expect(page.getByRole("status")).toHaveText("Colors");
}

/** A small picture is drawn sooner, where it only matters whether it changes or nobody looks. */
const small = (page: Page) => page.setViewportSize({ width: 1280, height: 700 });
const canvas = (page: Page) => page.locator("[data-panel=view] canvas");
const room = (page: Page, name: string) => page.locator(`[data-room="${name}"]`).click();
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });

/** Waits for the picture that `kino` makes with this transform. */
async function matches(page: Page, transform: string) {
  await expect(async () => {
    const picture = await canvas(page).screenshot();
    looksLike(picture, ["colors", `${transform}.png`]);
  }).toPass({ timeout: 10_000, intervals: [50] });
}

/** The largest difference between two pictures in any color of any point. */
function difference(page: Page, pictures: Buffer[]) {
  return page.evaluate(
    async (all) => {
      const [a, b] = await Promise.all(
        all.map(async (png) => {
          const blob = await (await fetch(`data:image/png;base64,${png}`)).blob();
          const image = await createImageBitmap(blob);
          const context = new OffscreenCanvas(image.width, image.height).getContext("2d");
          context?.drawImage(image, 0, 0);
          return context?.getImageData(0, 0, image.width, image.height).data;
        }),
      );
      return a?.reduce((most, x, at) => Math.max(most, Math.abs(x - (b?.[at] ?? 999))), 0);
    },
    pictures.map((picture) => picture.toString("base64")),
  );
}

/** Waits for a picture that is this one, or any other. */
async function shows(page: Page, picture: Buffer, wanted = true) {
  let is = picture;
  await expect(async () => {
    is = await canvas(page).screenshot();
    expect(((await difference(page, [is, picture])) ?? 999) <= 1).toBe(wanted);
  }).toPass({ timeout: 10_000, intervals: [50] });
  return is;
}

test("every transform makes the picture it makes outside of the browser", async ({ page }) => {
  const shots = page.locator("[data-shot] canvas:not([data-drawn='0'])");
  const strip = () => shots.evaluate((canvas: HTMLCanvasElement) => canvas.toDataURL());
  await expect(shots).toBeVisible();
  const first = await strip();
  for (const [id, name] of [
    ["agx", "AgX"],
    ["plain", "As it is"],
    ["aces2", "ACES 2.0"],
  ] as const) {
    const before = await strip();
    await room(page, "color");
    await page.getByRole("combobox", { name: "Color transform" }).selectOption(name);
    await room(page, "place");
    await matches(page, id);
    // The small pictures are other ones as well, only maybe a little later.
    await expect.poll(async () => (await strip()) === before).toBe(false);
  }
  expect(await strip()).toBe(first);
});

test("a hand sees what it does to the light, and takes it back in one step", async ({
  page,
}, info) => {
  await small(page);
  await room(page, "color");
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  // The picture has another size in this room, and is only drawn again after a moment.
  const wrong = (is: HTMLCanvasElement) =>
    Math.abs(Number.parseInt(is.dataset.size ?? "", 10) - is.getBoundingClientRect().width);
  await expect.poll(() => canvas(page).evaluate(wrong)).toBeLessThanOrEqual(1);
  let before = await still(canvas(page));
  for (const [name, usual] of [
    ["Brightness", "0"],
    ["Contrast", "1"],
    ["Temperature", "6500"],
    ["Tint", "0"],
  ] as const) {
    const box = await field(page, `${name} slider`).boundingBox();
    if (!box) throw new Error(`${name} is not there`);
    const [middle, y] = [box.x + box.width / 2, box.y + box.height / 2];
    await page.mouse.move(middle, y);
    await page.mouse.down();
    await page.mouse.move(middle + box.width / 8, y);
    const during = await shows(page, before, false);
    await page.mouse.move(middle + box.width / 4, y);
    await shows(page, during, false);
    await page.mouse.up();
    await expect(field(page, name)).not.toHaveValue(usual);
    if (name === "Brightness") await page.screenshot({ path: info.outputPath("color.png") });
    await shows(page, before, false);
    await undo.click();
    await shows(page, before);
    await expect(field(page, name)).toHaveValue(usual);
    await expect(undo).toBeDisabled();
  }

  await field(page, "Brightness").fill("1.5");
  await field(page, "Brightness").press("Enter");
  before = await shows(page, before, false);
  // Contrast leaves this light as it is, and alone it does nothing.
  await expect(field(page, "Contrast turns around")).toHaveValue("0.18");
  await field(page, "Contrast").fill("1.5");
  await field(page, "Contrast").press("Enter");
  const strong = await shows(page, before, false);
  await field(page, "Contrast turns around").fill("0.6");
  await field(page, "Contrast turns around").press("Enter");
  await shows(page, strong, false);
  await undo.click();
  await undo.click();
  await shows(page, before);
  await page.getByRole("combobox", { name: "Color transform" }).selectOption("agx");
  before = await shows(page, before, false);
  const compress = page.getByRole("checkbox");
  await expect(compress).toBeChecked();
  await compress.click();
  await expect(compress).not.toBeChecked();
  await shows(page, before, false);
  await compress.click();
  await shows(page, before);
  await page.getByRole("combobox", { name: "Color transform" }).selectOption("plain");
  await expect(compress).toBeDisabled();
});

test("fast keys and fast clicks on a slider all count", async ({ page }) => {
  await small(page);
  await room(page, "color");
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  const alert = page.getByRole("alert");
  // As a keyboard repeats a key that is held down.
  await field(page, "Tint slider").focus();
  for (let n = 0; n < 30; n++) {
    await page.keyboard.down("ArrowRight");
    await page.waitForTimeout(33);
  }
  await page.keyboard.up("ArrowRight");
  await expect(field(page, "Tint")).toHaveValue("30");
  await expect(alert).toHaveCount(0);
  await undo.click();
  await expect(field(page, "Tint")).toHaveValue("0");
  await expect(undo).toBeDisabled();

  await field(page, "Brightness slider").focus();
  for (let n = 0; n < 10; n++) await page.keyboard.press("ArrowRight");
  await expect(field(page, "Brightness")).toHaveValue("1");

  const slider = field(page, "Contrast slider");
  const { width = 0, height = 0 } = (await slider.boundingBox()) ?? {};
  for (const part of [0.2, 0.8, 0.5]) {
    await slider.click({ position: { x: width * part, y: height / 2 } });
  }
  await expect
    .poll(async () => Number(await field(page, "Contrast").inputValue()))
    .toBeCloseTo(1.25, 1);
  await expect(slider).toHaveValue(await field(page, "Contrast").inputValue());
  await expect(alert).toHaveCount(0);
  for (let n = 0; n < 13; n++) await undo.click();
  await expect(undo).toBeDisabled();
});

test("what was taken back stays so, and two sliders can be held at once", async ({ page }) => {
  await room(page, "color");
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  const place = async (name: string) => {
    const { x = 0, y = 0, width = 0, height = 0 } = (await field(page, name).boundingBox()) ?? {};
    return [x + width / 2, y + height / 2] as const;
  };
  const [x, y] = await place("Brightness slider");
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 30, y);
  await expect(field(page, "Brightness")).not.toHaveValue("0");
  await page.keyboard.down("Escape");
  await expect(field(page, "Brightness")).toHaveValue("0");
  await page.keyboard.up("Escape");
  await page.mouse.move(x + 45, y);
  await page.mouse.move(x + 60, y);
  await settled(page);
  await expect(field(page, "Brightness")).toHaveValue("0");
  await page.mouse.up();
  await settled(page);
  await expect(field(page, "Brightness")).toHaveValue("0");
  await expect(field(page, "Brightness slider")).toHaveValue("0");
  await expect(undo).toBeDisabled();
  // The next time counts again, also when another key goes up meanwhile.
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 30, y);
  await page.keyboard.press("Shift");
  await page.mouse.move(x + 45, y);
  await page.mouse.up();
  await expect(field(page, "Brightness")).not.toHaveValue("0");
  await expect(undo).toBeEnabled();
  await undo.click();
  await expect(field(page, "Brightness")).toHaveValue("0");
  await expect(undo).toBeDisabled();

  await field(page, "Tint slider").focus();
  for (let n = 0; n < 5; n++) await page.keyboard.down("ArrowRight");
  const [warm, there] = await place("Temperature slider");
  await page.mouse.click(warm + 20, there);
  await page.keyboard.up("ArrowRight");
  await expect(field(page, "Temperature")).not.toHaveValue("6500");
  await expect(field(page, "Tint")).toHaveValue("5");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await undo.click();
  await expect(field(page, "Temperature")).toHaveValue("6500");
  await expect(field(page, "Tint")).toHaveValue("5");
  await undo.click();
  await expect(field(page, "Tint")).toHaveValue("0");
  await expect(undo).toBeDisabled();
});

test("a color stays in the space and with the numbers it was given", async ({ page }, info) => {
  await page.getByRole("button", { name: "One (prop)" }).click();
  await expect(field(page, "color")).toHaveValue("#cc331a");
  const before = await still(canvas(page));
  const space = page.getByRole("combobox", { name: "color space" });
  await space.selectOption("P3");
  const red = field(page, "color red");
  await expect(red).toHaveValue(/^0\.\d{3,}$/);
  await shows(page, before);
  await red.fill("0.9");
  await red.press("Enter");
  await shows(page, before, false);

  const values = () =>
    Promise.all(["red", "green", "blue"].map((part) => field(page, `color ${part}`).inputValue()));
  const written = await values();
  const coming = page.waitForEvent("download");
  await page.locator("[data-do='project.download']").first().click();
  const [zip, folder] = [info.outputPath("it.zip"), info.outputPath("it")];
  await (await coming).saveAs(zip);
  execFileSync("unzip", ["-q", zip, "-d", folder]);
  page.on("dialog", (lose) => lose.accept());
  await open(page, folder);
  await page.getByRole("button", { name: "One (prop)" }).click();
  await expect(space).toHaveValue("p3");
  expect(await values()).toEqual(written);
  expect(written[0]).toBe("0.9");
});
