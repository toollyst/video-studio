import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { canLook, colors, drawn, lightly, listen, made, near, on, start } from "./help/film.ts";

test.setTimeout(60_000);
listen();

const FRAME = 29_400_000;
const save = (page: Page) => page.locator('[data-do="picture.save"]', { hasText: "Save this" });
const says = (page: Page) => page.getByRole("status", { name: "The photo" });
const photo = (page: Page) => page.getByRole("group", { name: "Photo" });

async function open(page: Page) {
  await page.getByRole("button", { name: "Photo", exact: true }).click();
  await expect(save(page)).toBeEnabled();
}
async function size(page: Page, width: number, height: number) {
  await photo(page).getByLabel("Width").fill(`${width}`);
  await photo(page).getByLabel("Width").press("Enter");
  await photo(page).getByLabel("Height").fill(`${height}`);
  await photo(page).getByLabel("Height").press("Enter");
}
/** How a PNG says that it is: its size, the bits of a color, and 2 without opacity or 6 with it. */
function head(file: string) {
  const png = readFileSync(file);
  return [png.readUInt32BE(16), png.readUInt32BE(20), png[24], png[25]];
}
/** The opacity of every point. */
const opacity = (file: string) =>
  execFileSync(
    "ffmpeg",
    ["-v", "error", "-i", file, "-vf", "alphaextract,format=gray", "-f", "rawvideo", "-"],
    { maxBuffer: Number.POSITIVE_INFINITY },
  );

test("in parts it is the picture of the film, and it can be larger than the card", async ({
  page,
}, info) => {
  test.skip(!canLook, "there is no ffmpeg");
  // Each part has 256 points on a side, with at most 128 around it.
  await page.addInitScript(() => {
    const quality = { films: { draft: { samples: 1, ways: 0 } } };
    const work = { photo: { tile: 256, around: 128, drawn: 640 } };
    localStorage.setItem("kopfkino.defaults", JSON.stringify({ quality, work }));
  });
  await start(page, info, 0, 3 * FRAME);
  await open(page);
  await size(page, 1280, 720);
  await save(page).click();
  const file = await made(info, "Two shots frame 0.png", "0.png");
  expect(head(file)).toEqual([1280, 720, 8, 2]);
  expect(near(colors(file), drawn(0))).toBeGreaterThan(40);
  await expect(says(page)).toHaveText("Frame 0, 1280 × 720");
  await photo(page).screenshot({ path: info.outputPath("photo.png") });

  await size(page, 9000, 40);
  await save(page).click();
  const wide = await made(info, "Two shots frame 0.png", "wide.png");
  expect(head(wide)).toEqual([9000, 40, 8, 2]);
  expect(colors(wide).length).toBe(9000 * 40 * 3);
});

test("it is transparent, finer or a JPG", async ({ page }, info) => {
  test.skip(!canLook, "there is no ffmpeg");
  await lightly(page);
  await start(page, info, 0, 3 * FRAME);
  await open(page);
  await size(page, 320, 180);
  await photo(page).getByLabel("Transparent background").check();
  await photo(page).getByLabel("Kind of photo").selectOption("PNG with 16 bits");
  await save(page).click();
  const file = await made(info, "Two shots frame 0.png", "open.png");
  expect(head(file)).toEqual([320, 180, 16, 6]);
  const all = opacity(file);
  // The sky is not there, and the floor is.
  expect([all[0], all.at(-1)]).toEqual([0, 255]);

  await photo(page).getByLabel("Kind of photo").selectOption("JPG");
  await photo(page).getByLabel("JPG quality").fill("70");
  await photo(page).getByLabel("JPG quality").press("Enter");
  await save(page).click();
  const jpg = await made(info, "Two shots frame 0.jpg", "it.jpg");
  expect(colors(jpg).length).toBe(320 * 180 * 3);
});

test("numbers that come one right after the other all count", async ({ page }, info) => {
  await lightly(page);
  await start(page, info, 0, 3 * FRAME);
  await open(page);
  // All in one go. The page hears of both together, before it could draw the first one.
  const type = (labels: string[], values: string[]) =>
    page.evaluate(
      async ([labels, values]) => {
        const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
        for (const [i, label] of labels.entries()) {
          const field = document.querySelector<HTMLInputElement>(`[aria-label="${label}"]`);
          field?.focus();
          set?.call(field, values[i]);
          field?.dispatchEvent(new Event("input", { bubbles: true }));
          field?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
        }
        for (let i = 0; i < 50; i++) await undefined;
        const until = performance.now() + 500;
        while (performance.now() < until);
      },
      [labels, values] as const,
    );
  await type(["Width", "Height"], ["333", "222"]);
  await save(page).click();
  await expect(says(page)).toHaveText("Frame 0, 333 × 222");
});

test("what is chosen right after a sum was typed counts, because it came last", async ({
  page,
}, info) => {
  await lightly(page);
  await start(page, info, 0, 3 * FRAME);
  await open(page);
  const chosen = photo(page).getByRole("combobox", { name: "Size of the photo", exact: true });
  // In one go: nobody has read the sum yet.
  await page.evaluate(() => {
    const set = (of: typeof HTMLElement, one: HTMLElement | null, value: string, kind: string) => {
      Object.getOwnPropertyDescriptor(of.prototype, "value")?.set?.call(one, value);
      one?.dispatchEvent(new Event(kind, { bubbles: true }));
    };
    const field = document.querySelector<HTMLInputElement>('[aria-label="Height"]');
    field?.focus();
    set(HTMLInputElement, field, "360*2", "input");
    field?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    const sizes = document.querySelector<HTMLSelectElement>('select[data-do="picture.save"]');
    set(HTMLSelectElement, sizes, "4K", "change");
  });
  await expect(chosen).toHaveValue("4K");
  await expect(photo(page).getByLabel("Height")).toHaveValue("2160");
  // What was typed is not on its way any more.
  await page.waitForTimeout(500);
  await expect(chosen).toHaveValue("4K");
});

test("what cannot be says why, and nothing is made", async ({ page }, info) => {
  await lightly(page);
  await start(page, info, 0, 3 * FRAME);
  await open(page);
  await photo(page).getByLabel("Width").fill("20000");
  await photo(page).getByLabel("Width").press("Enter");
  await expect(page.getByRole("alert")).toContainText("from 1 to 16384 points");
  await expect(on(page).jobs).toHaveCount(0);
});

test("pictures go into a new folder, and nothing there is written over", async ({ page }, info) => {
  await lightly(page);
  await page.addInitScript(() => {
    const showDirectoryPicker = async () => {
      const root = await navigator.storage.getDirectory();
      return root.getDirectoryHandle("mine", { create: true });
    };
    Object.assign(window, { showDirectoryPicker });
  });
  await start(page, info, 0, 3 * FRAME);
  await page.getByLabel("Nothing behind the pictures").check();
  const make = page.getByRole("button", { name: "Make them in a folder" });
  const done = page.getByText(/^3 frames, .*in the folder/);
  for (const n of [1, 2]) {
    await make.click();
    await expect(done).toHaveCount(n, { timeout: 30_000 });
  }
  const there = await page.evaluate(async () => {
    const root = await navigator.storage.getDirectory();
    const mine = await root.getDirectoryHandle("mine");
    const all: string[] = [];
    for await (const name of mine.keys()) {
      const folder = await mine.getDirectoryHandle(name);
      for await (const file of folder.keys()) {
        const bytes = await (await (await folder.getFileHandle(file)).getFile()).arrayBuffer();
        // 6 is a PNG with opacity.
        all.push(`${name}/${file} ${new Uint8Array(bytes)[25]}`);
      }
    }
    return all.sort();
  });
  const files = (folder: string) => [0, 1, 2].map((n) => `${folder}/film-00000${n}.png 6`);
  expect(there).toEqual([...files("Two shots-pictures"), ...files("Two shots-pictures 2")].sort());
});
