import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { listen, made, wears } from "./help/film.ts";

/** Longer than is read at once, and shorter. */
const [LONG, SHORT] = [50, 0.5];

/** A quiet sound of so many seconds, which is another one for every `seed`. */
function sound(seconds: number, seed: number): Buffer {
  const size = Math.round(seconds * 48_000) * 4;
  const file = Buffer.alloc(44 + size);
  file.write("RIFF");
  file.writeUInt32LE(36 + size, 4);
  file.write("WAVEfmt ", 8);
  file.writeUInt32LE(16, 16);
  file.writeUInt16LE(1, 20);
  file.writeUInt16LE(2, 22);
  file.writeUInt32LE(48_000, 24);
  file.writeUInt32LE(48_000 * 4, 28);
  file.writeUInt16LE(4, 32);
  file.writeUInt16LE(16, 34);
  file.write("data", 36);
  file.writeUInt32LE(size, 40);
  for (let at = 44; at < file.length; at += 2) file.writeInt16LE((at * seed) % 999, at);
  return file;
}

listen();

const problems = (page: Page) => page.getByRole("list", { name: "Problems" }).getByRole("listitem");
const title = (page: Page) => page.getByRole("status").first();

async function open(page: Page, folder: string) {
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(folder);
  await expect(title(page)).toHaveText("Two shots");
  await expect(page.locator("[data-shot]").first()).toBeVisible();
  await page.locator("[data-room=shoot]").click();
}

/** Makes a folder with two sounds and a picture, as somebody takes it along. */
async function folderWith(page: Page, folder: string): Promise<(size: number) => string> {
  const from = `${folder}-before`;
  mkdirSync(folder, { recursive: true });
  execFileSync("cp", ["-r", "tests/projects/two-shots", from]);
  wears(from, "en_01kdvdna05e008000000000005", "bricks.png", readFileSync(BRICKS));
  await page.goto("/");
  await open(page, from);
  await page.locator("[data-room=sound]").click();
  for (const [name, seconds] of [
    ["long.wav", LONG],
    ["door.wav", SHORT],
  ] as const) {
    const chooser = page.waitForEvent("filechooser");
    await page.getByRole("button", { name: "Add a sound file" }).click();
    const buffer = sound(seconds, seconds === LONG ? 7 : 5);
    await (await chooser).setFiles({ name, mimeType: "audio/wav", buffer });
    await expect(page.locator("[data-sound]")).toHaveCount(seconds === LONG ? 1 : 2);
  }
  const zip = page.waitForEvent("download");
  await page.locator('[data-do="project.download"]').first().click();
  await (await zip).saveAs(`${folder}.zip`);
  execFileSync("unzip", ["-q", `${folder}.zip`, "-d", folder]);
  const files = readdirSync(folder, { recursive: true }).map((name) => `${folder}/${name}`);
  return (size) => files.find((name) => statSync(name).size === size) ?? "";
}
const BRICKS = "tests/pictures/bricks-color.png";

/** How many files were looked at since the page was opened: each gets a digest or its sum. */
const WATCH = `
  self.looked = [];
  const { slice } = Blob.prototype;
  Blob.prototype.slice = function (...at) {
    if (this.size > 9_000_000) self.looked.push(at[0]);
    return slice.apply(this, at);
  };`;

test("files that are not what they were are told by name, and not when they are right again", async ({
  page,
}, info) => {
  test.setTimeout(120_000);
  const folder = info.outputPath("mine");
  const file = await folderWith(page, folder);
  // Nothing is said about files that are what they were.
  await open(page, folder);
  await page.waitForTimeout(3000);
  expect(await problems(page).allInnerTexts()).toEqual([]);

  const [long, short] = [sound(LONG, 7), sound(SHORT, 5)];
  const [first, second] = [file(long.length), file(short.length)];
  // One is another sound of the same length, and one lost its last piece.
  writeFileSync(second, sound(SHORT, 11));
  writeFileSync(first, long.subarray(0, long.length - 4));
  await open(page, folder);
  await expect(problems(page)).toHaveCount(2, { timeout: 15_000 });
  for (const name of ["long", "door"]) {
    const one = problems(page).filter({ hasText: `"${name}": what is in assets/` });
    await expect(one).toContainText("is not what it was");
  }
  const one = problems(page).filter({ hasText: "door" });
  await one.getByRole("button").click();
  await expect(one).toContainText("get the original once more");
  await page.screenshot({ path: info.outputPath("told.png") });

  // Whoever takes the project along hears it too.
  const zip = page.waitForEvent("download");
  await page.locator('[data-do="project.download"]').first().click();
  await zip;
  await expect(page.getByRole("alert")).toContainText('Something in it is not what it was. "long"');

  // A film without them says so as soon as it is made, and not only among the jobs.
  await page.locator('[data-do="export.open"]').click();
  const wav = made(info, "Two shots.wav", "film.wav");
  await page.locator(".export").getByRole("button", { name: "Make a WAV file" }).click();
  expect(
    readFileSync(await wav)
      .subarray(104)
      .every((byte) => byte === 0),
  ).toBe(true);
  const said = page.getByRole("alert").filter({ hasText: "Not everything is in Two shots.wav" });
  await expect(said).toContainText("what is in its file is not what it was");

  // The right ones are here again, and one is not there at all.
  writeFileSync(first, long);
  rmSync(second);
  await open(page, folder);
  await expect(problems(page)).toHaveCount(1, { timeout: 15_000 });
  await expect(problems(page)).toContainText('the file of "door" is not there');
  writeFileSync(second, short);
  await open(page, folder);
  await page.waitForTimeout(3000);
  expect(await problems(page).allInnerTexts()).toEqual([]);
});

test("nobody looks at files while a film plays, and it goes on after that", async ({
  page,
}, info) => {
  test.setTimeout(120_000);
  const folder = info.outputPath("mine");
  const file = await folderWith(page, folder);
  const long = file(sound(LONG, 7).length);
  writeFileSync(long, sound(LONG, 3));
  await page.route("**/worker-*.js", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, body: `${WATCH};${await response.text()}` });
  });
  await page.goto("/");
  await open(page, folder);
  await page.getByRole("button", { name: "Play", exact: true }).click();
  const looked = () =>
    page
      .workers()
      .find((one) => one.url().includes("/worker-"))
      ?.evaluate(() => (self as never as { looked: number[] }).looked.length);
  // Four seconds of film are longer than the rest before somebody looks.
  await expect(page.getByRole("button", { name: "Stop", exact: true })).toBeVisible();
  // On a slow computer that rest was over before the film began, and a part was looked at.
  const before = (await looked()) ?? 0;
  expect(before).toBeLessThan(2);
  await page.waitForTimeout(2500);
  await expect(page.getByRole("button", { name: "Stop", exact: true })).toBeVisible();
  expect(await looked()).toBe(before);
  await expect(problems(page)).toHaveCount(0);
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(problems(page)).toHaveCount(1, { timeout: 15_000 });
  expect(await looked()).toBe(2);
});
