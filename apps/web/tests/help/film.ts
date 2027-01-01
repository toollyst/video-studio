import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  type Download,
  expect,
  type Locator,
  type Page,
  type TestInfo,
  test,
} from "@playwright/test";

const SHOTS = "films/fi_01kdvdna01e008000000000001/shots.jsonl";
const PLACEMENTS = "scenes/sc_01kdvdna02e008000000000002/placements.jsonl";
export const canLook =
  process.env.KINO_FFMPEG === "required" || spawnSync("ffprobe", ["-version"]).status === 0;

/** All of a file as red, green and blue. Fails when anything in it is damaged. */
export function colors(file: string): Buffer {
  const film = "scale=in_color_matrix=bt709:in_range=tv,format=rgb24";
  const filter = file.endsWith(".png") ? "format=rgb24" : film;
  const args = ["-v", "error", "-i", file, "-vf", filter, "-fps_mode", "passthrough"];
  const { status, stderr, stdout } = spawnSync("ffmpeg", [...args, "-f", "rawvideo", "-"], {
    maxBuffer: Number.POSITIVE_INFINITY,
  });
  expect([status, `${stderr}`]).toEqual([0, ""]);
  return stdout;
}

/** For films where it does not matter how they look. Without a graphics card it is much faster. */
export const SMALL: [number, number] = [640, 360];

/** Every picture of a film of this size. With a wrong one there are too few or too many. */
export function pictures(film: string, [width, height]: [number, number] = [1280, 720]): Buffer[] {
  const [all, size] = [colors(film), width * height * 3];
  return Array.from({ length: all.length / size }, (_, n) =>
    all.subarray(n * size, (n + 1) * size),
  );
}

export const drawn = (name: string | number) => colors(`tests/images/export/${name}.png`);

/** How near two pictures are to each other, in decibels. */
export function near(is: Buffer | undefined, expected: Buffer): number {
  expect(is?.length).toBe(expected.length);
  let sum = 0;
  for (let i = 0; i < expected.length; i++) sum += ((is?.[i] ?? 0) - (expected[i] ?? 0)) ** 2;
  return 10 * Math.log10(255 ** 2 / (sum / expected.length));
}

/** What went wrong in any page of the test that runs. */
export const errors: string[] = [];
/** Hears from now on what goes wrong in this page. */
export function hear(page: Page) {
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
}
export const downloads: Download[] = [];
/**
 * Every file with tests calls this itself, because what is imported runs only for the first. The
 * browser may say what `but` is.
 */
export function listen(but?: RegExp) {
  test.beforeEach(({ page }) => {
    [errors.length, downloads.length] = [0, 0];
    hear(page);
    page.on("download", (file) => downloads.push(file));
  });
  test.afterEach(() => expect(errors.filter((error) => !but?.test(error))).toEqual([]));
}

/**
 * How many there are, once there is one. The page fetches most of its panels after the first
 * picture, and to count does not wait for them.
 */
export async function howMany(all: Locator): Promise<number> {
  await expect(all.first()).toBeVisible();
  // What was done a moment ago can still be on its way into a list.
  let count = -1;
  await expect(async () => {
    const before = count;
    count = await all.count();
    expect(count).toBe(before);
  }).toPass({ intervals: [200] });
  return count;
}

/**
 * Files are made with one sample and without dark corners, which is three times as quick without a
 * card. Such a picture is more than 50 dB near the full one, and what is seen of a film here is
 * only whether it is the right picture.
 */
export const lightly = (page: Page, samples = 1) =>
  page.addInitScript((samples) => {
    const quality = { films: { draft: { samples, ways: 0 } } };
    localStorage.setItem("kopfkino.defaults", JSON.stringify({ quality }));
  }, samples);

/** Waits for the panels that the page fetches after its first picture. */
export const allPanels = (page: Page) =>
  expect(page.getByRole("list", { name: "History" })).toBeVisible();

/**
 * Opens the film with two shots, the second of them this long, and the place for exporting.
 * What is `before` runs in the worker before anything else does.
 */
export async function start(
  page: Page,
  info: TestInfo,
  second: number,
  first?: number,
  before = "",
  size?: number[],
) {
  const project = info.outputPath("project");
  cpSync("tests/projects/two-shots", project, { recursive: true });
  const change = (name: string, old: string, to: string) => {
    const text = readFileSync(join(project, name), "utf8");
    expect(text).toContain(old);
    writeFileSync(join(project, name), text.replace(old, to));
  };
  change(SHOTS, '"length":1058400000', `"length":${second}`);
  if (first) change(SHOTS, '"length":1764000000', `"length":${first}`);
  if (size)
    change("films/fi_01kdvdna01e008000000000001/film.json", '"order"', `"size":[${size}],"order"`);
  // At its own height the horizon is in the middle of a row, where every card rounds differently.
  change(PLACEMENTS, "[0,2.2,14]", "[0,2.18,14]");
  await page.route("**/worker-*.js", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, body: `${before};${await response.text()}` });
  });
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(project);
  await expect(page.locator("[data-shot]").first()).toBeVisible();
  await page.locator('[data-do="export.open"]').click();
  // What `kino` has drawn is this big.
  if (!size) await page.locator('[data-do="export.size"]').selectOption("720");
  await page.locator('[data-do="jobs.show"]').click();
}

export const hash = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
/** Where a project keeps this picture. */
export const pathOf = (bytes: Buffer) => `assets/${hash(bytes).slice(0, 2)}/${hash(bytes)}.png`;

/** Puts a picture on something in a project that is not open. */
export function wears(folder: string, entity: string, name: string, bytes: Buffer) {
  const file = `${folder}/entities/${entity}.json`;
  const maps = { base_color: { asset: hash(bytes), name } };
  const is = JSON.parse(readFileSync(file, "utf8"));
  writeFileSync(file, JSON.stringify({ ...is, materials: { main: { maps } } }));
  mkdirSync(`${folder}/${pathOf(bytes).slice(0, 9)}`, { recursive: true });
  writeFileSync(`${folder}/${pathOf(bytes)}`, bytes);
}

/** Small pictures come and go by themselves. The jobs here are the films. */
export function on(page: Page) {
  const jobs = page.locator("[data-job]").filter({ hasNotText: "Small pictures" });
  return {
    make: page.locator('[data-do="export.video"]'),
    pictures: page.getByRole("button", { name: "Make the pictures" }),
    jobs,
    stop: jobs.locator('[data-do="job.cancel"]').first(),
    says: jobs.locator("output").first(),
    alert: page.locator(".jobs").getByRole("alert"),
  };
}

/** The file that comes out in the end. */
export async function made(info: TestInfo, name: string, as: string) {
  const at = downloads.length;
  const how = { timeout: 100_000, intervals: [50] };
  await expect.poll(() => downloads.length, how).toBe(at + 1);
  const file = downloads[at];
  expect(file?.suggestedFilename()).toBe(name);
  await file?.saveAs(info.outputPath(as));
  return info.outputPath(as);
}

export const FIVE_SECONDS = 1_764_000_000;
