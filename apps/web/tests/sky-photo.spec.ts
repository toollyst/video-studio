import { expect, type Page, test } from "@playwright/test";
import { hash, listen } from "./help/film.ts";

listen();
test.use({ viewport: { width: 1600, height: 1300 } });

const field = (page: Page, name: string) => page.getByLabel(name, { exact: true }).first();
const behind = (page: Page) =>
  page.getByRole("combobox", { name: "Behind everything", exact: true });
const looks = async (page: Page) =>
  hash(
    await page.locator("[data-panel=view] canvas").screenshot({
      style: "[data-panel=small], [data-arrow], [data-spin] { visibility: hidden }",
    }),
  );
/** Waits until the picture is another one than before, and stays as it is. */
async function another(page: Page, ...before: string[]) {
  let last = "";
  await expect
    .poll(async () => {
      const [old, now] = [last, await looks(page)];
      last = now;
      return now === old && !before.includes(now);
    })
    .toBe(true);
  return last;
}

/** A photo of a gray sky and a dark ground in the oldest way, with a sun or without. */
function hdr(name: string, sun: boolean) {
  const [width, height] = [256, 128];
  const head = `#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y ${height} +X ${width}\n`;
  const points = Buffer.alloc(width * height * 4);
  // 45° to the right of ahead, and as high.
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const isSun = sun && Math.hypot(x - 159.5, y - 31.5) < 2;
      const is = isSun ? [128, 120, 100, 141] : y < 64 ? [80, 90, 110, 128] : [40, 30, 20, 127];
      points.set(is, (y * width + x) * 4);
    }
  }
  return { name, mimeType: "", buffer: Buffer.concat([Buffer.from(head), points]) };
}

async function chooses(
  page: Page,
  act: () => Promise<unknown>,
  file: { name: string; mimeType: string; buffer: Buffer },
) {
  const chooser = page.waitForEvent("filechooser");
  await act();
  await (await chooser).setFiles(file);
}

test("a photo of a sky is behind everything and lights it", async ({ page }, info) => {
  test.setTimeout(90_000);
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  const day = await another(page, "");
  const photo = page.locator("[data-sky-photo]");

  // What is no picture is said, and the day stays.
  const bad = { name: "bad.hdr", mimeType: "", buffer: Buffer.from("no picture") };
  await chooses(page, () => behind(page).selectOption("photo"), bad);
  await expect(page.locator("[data-sky] [role=alert]")).toBeVisible();
  await expect(behind(page)).toHaveValue("day");

  await chooses(page, () => behind(page).selectOption("photo"), hdr("field.hdr", true));
  await expect(photo).toContainText("field.hdr 256 × 128");
  await expect(page.locator("[data-sky] [role=alert]")).toHaveCount(0);
  await expect(photo.locator("[data-sun]")).toHaveText(/^It is 4[45].*° high and 4[45].* right\.$/);
  await expect(field(page, "Light on the floor")).toHaveValue("82000");
  const first = await another(page, day);
  await page.screenshot({ path: info.outputPath("photo.png") });

  await field(page, "Turned").fill("-90");
  await field(page, "Turned").press("Enter");
  await expect(photo.locator("[data-sun]")).toHaveText(/ to the left\.$/);
  const turned = await another(page, day, first);

  // What counts as a sun is up to who makes the film.
  await photo.getByText("What of it is its sun").click();
  await field(page, "Brighter than that").fill("1000000");
  await field(page, "Brighter than that").press("Enter");
  await expect(photo.locator("[data-sun]")).toHaveText("No sun was found in it.");
  await another(page, day, first, turned);
  await field(page, "Brighter than that").fill("10");
  await field(page, "Brighter than that").press("Enter");
  await expect(photo.locator("[data-sun]")).toHaveText(/ to the left\.$/);
  await expect.poll(() => looks(page)).toBe(turned);

  // Behind everything is a color of its own then, and the light stays.
  await field(page, "Show it behind everything").click();
  await expect(field(page, "Color behind everything")).toHaveValue("#000000");
  const hidden = await another(page, day, first, turned);
  await field(page, "Show it behind everything").click();
  await expect.poll(() => looks(page)).toBe(turned);
  await field(page, "Its sun throws shadows").click();
  await another(page, turned, hidden);

  // Another sky, and back again without choosing the file once more.
  await behind(page).selectOption("day");
  await expect.poll(() => looks(page)).toBe(day);
  await behind(page).selectOption("photo");
  await expect(field(page, "Turned")).toHaveValue("-90");
  await expect(field(page, "Its sun throws shadows")).not.toBeChecked();

  const again = page.getByRole("button", { name: "Another photo of all around" });
  await chooses(page, () => again.click(), hdr("gray.hdr", false));
  await expect(photo).toContainText("gray.hdr 256 × 128");
  await expect(photo.locator("[data-sun]")).toHaveText("No sun was found in it.");
  await expect(field(page, "Turned")).toHaveValue("-90");
});
