import { expect, type Page, test } from "@playwright/test";
import { settled } from "./help/saver.ts";

/** The color in the middle of the upper end of the picture, where only the sky is. */
async function sky(page: Page): Promise<number[]> {
  const png = await page.locator("[data-panel=view] canvas").screenshot();
  return page.evaluate(
    async (png) => {
      const image = await createImageBitmap(await (await fetch(png)).blob());
      const context = new OffscreenCanvas(image.width, image.height).getContext("2d");
      context?.drawImage(image, 0, 0);
      return [...(context?.getImageData(image.width / 2, 5, 1, 1).data ?? [])].slice(0, 3);
    },
    `data:image/png;base64,${png.toString("base64")}`,
  );
}

test("a scene has the colors of the film that is chosen, also while they change", async ({
  page,
}) => {
  await page.goto("/");
  const open = page.getByLabel("Open a project folder");
  await expect(open).toBeEnabled();
  await open.setInputFiles("tests/projects/two-shots");
  await page.locator('[data-room="color"]').click();
  const show = (name: string) =>
    page.getByRole("combobox", { name: "Show", exact: true }).selectOption(name);
  const scene = async (film: string) => {
    await show(film);
    await settled(page);
    await show("001 Scene 1");
    // What is there now has to be the scene, and not the film before it.
    await settled(page);
  };
  const shows = async (color: number[]) => {
    const far = async () => (await sky(page)).map((x, at) => Math.abs(x - (color[at] ?? 0)));
    const worst = async () => Math.max(...(await far()));
    await expect.poll(worst, { intervals: [50] }).toBeLessThanOrEqual(1);
  };
  /** The color after it is so much brighter. */
  const brighter = async (than: number[]) => {
    await page.getByLabel("Brightness", { exact: true }).fill("2");
    await page.getByLabel("Brightness", { exact: true }).press("Enter");
    await expect.poll(async () => (await sky(page))[0]).toBeGreaterThan((than[0] ?? 0) + 20);
    return sky(page);
  };

  await show("Film");
  await expect.poll(async () => (await sky(page))[2]).toBeGreaterThan(100);
  const first = await sky(page);
  await page.locator('[data-room="join"]').click();
  await page.getByRole("button", { name: "New film" }).click();
  await page.getByRole("button", { name: "Make a shot" }).click();
  await page.locator('[data-room="color"]').click();
  await settled(page);
  const second = await sky(page);
  const bright = await brighter(second);

  await scene("Film 2");
  await shows(bright);
  await scene("Film");
  await shows(first);
  // Nothing else has to be pressed, and the film looks the same.
  const both = await brighter(first);
  await show("Film");
  await settled(page);
  await shows(both);
  await scene("Film 2");
  await shows(bright);
  // And the other way around, when only the first one is so bright.
  await page.getByLabel("Brightness", { exact: true }).fill("0");
  await page.getByLabel("Brightness", { exact: true }).press("Enter");
  await shows(second);
  await scene("Film");
  await shows(both);
});
