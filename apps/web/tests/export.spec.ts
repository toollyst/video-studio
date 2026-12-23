import { execFileSync, spawnSync } from "node:child_process";
import { cpSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { type Download, expect, type Page, type TestInfo, test } from "@playwright/test";

test.setTimeout(120_000);

const SHOTS = "films/fi_01kdvdna01e008000000000001/shots.jsonl";
const PLACEMENTS = "scenes/sc_01kdvdna02e008000000000002/placements.jsonl";
/** Frames of the film that `kino picture` has drawn. `kino` is checked against them as well. */
const DRAWN = readdirSync("tests/images/export")
  .filter((name) => /^\d+\.png$/.test(name))
  .map((name) => Number.parseInt(name, 10));

const canLook =
  process.env.KINO_FFMPEG === "required" || spawnSync("ffprobe", ["-version"]).status === 0;

/** What `ffprobe` says about the video in a file. */
function probe(film: string, what: string, more: string[] = []) {
  const args = ["-v", "error", "-select_streams", "v", ...more, "-show_entries", what];
  return JSON.parse(execFileSync("ffprobe", [...args, "-of", "json", film]).toString());
}

/** All of a file as red, green and blue. Fails when anything in it is damaged. */
function colors(file: string): Buffer {
  const film = "scale=in_color_matrix=bt709:in_range=tv,format=rgb24";
  const filter = file.endsWith(".png") ? "format=rgb24" : film;
  const args = ["-v", "error", "-i", file, "-vf", filter, "-fps_mode", "passthrough"];
  const { status, stderr, stdout } = spawnSync("ffmpeg", [...args, "-f", "rawvideo", "-"], {
    maxBuffer: Number.POSITIVE_INFINITY,
  });
  expect([status, `${stderr}`]).toEqual([0, ""]);
  return stdout;
}

/** Every picture of a film. */
function pictures(film: string): Buffer[] {
  const [all, size] = [colors(film), 1280 * 720 * 3];
  return Array.from({ length: all.length / size }, (_, n) =>
    all.subarray(n * size, (n + 1) * size),
  );
}

const drawn = (name: string | number) => colors(`tests/images/export/${name}.png`);

/** How near two pictures are to each other, in decibels. */
function near(is: Buffer | undefined, expected: Buffer): number {
  expect(is?.length).toBe(expected.length);
  let sum = 0;
  for (let i = 0; i < expected.length; i++) sum += ((is?.[i] ?? 0) - (expected[i] ?? 0)) ** 2;
  return 10 * Math.log10(255 ** 2 / (sum / expected.length));
}

let errors: string[] = [];
let downloads: Download[] = [];
test.beforeEach(({ page }) => {
  [errors, downloads] = [[], []];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  page.on("download", (file) => downloads.push(file));
});
test.afterEach(() => expect(errors).toEqual([]));

/**
 * Opens the film with two shots, the second of them this long, and the place for exporting.
 * What is `before` runs in the worker before anything else does.
 */
async function start(page: Page, info: TestInfo, second: number, first?: number, before = "") {
  const project = info.outputPath("project");
  cpSync("tests/projects/two-shots", project, { recursive: true });
  const change = (name: string, old: string, to: string) => {
    const text = readFileSync(join(project, name), "utf8");
    expect(text).toContain(old);
    writeFileSync(join(project, name), text.replace(old, to));
  };
  change(SHOTS, '"length":1058400000', `"length":${second}`);
  if (first) change(SHOTS, '"length":1764000000', `"length":${first}`);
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
}

const on = (page: Page) => ({
  make: page.locator('[data-do="export.video"]'),
  pictures: page.locator('[data-do="export.pictures"]'),
  stop: page.locator('[data-do="export.stop"]'),
  says: page.locator(".export output"),
  alert: page.locator(".export").getByRole("alert"),
});

/** The file that comes out in the end. */
async function made(page: Page, info: TestInfo, name: string, as: string) {
  const at = downloads.length;
  await expect.poll(() => downloads.length, { timeout: 100_000 }).toBe(at + 1);
  const file = downloads[at];
  expect(file?.suggestedFilename()).toBe(name);
  await file?.saveAs(info.outputPath(as));
  await expect(on(page).stop).toHaveCount(0);
  return info.outputPath(as);
}

const FIVE_SECONDS = 1_764_000_000;

test("a film becomes a video with the pictures that kino draws", async ({ page }, info) => {
  await start(page, info, FIVE_SECONDS);
  await on(page).make.click();
  const film = await made(page, info, "Two shots.mp4", "film.mp4");
  await expect(on(page).says).toHaveText("120 frames, 5.000 s, H.264");
  test.skip(!canLook, "there is no ffmpeg");

  const what = "stream=codec_name,width,height,duration,nb_read_frames";
  expect(probe(film, what, ["-count_frames"]).streams).toEqual([
    { codec_name: "h264", width: 1280, height: 720, duration: "5.000000", nb_read_frames: "120" },
  ]);
  const { frames } = probe(film, "frame=key_frame");
  const keys = frames.flatMap(({ key_frame }: { key_frame: number }, n: number) =>
    key_frame ? [n] : [],
  );
  expect(keys).toEqual(expect.arrayContaining([0, 48, 60, 108]));

  const all = pictures(film);
  expect(all).toHaveLength(120);
  expect(DRAWN).toHaveLength(12);
  for (const n of DRAWN) expect(near(all[n], drawn(n)), `${n}`).toBeGreaterThan(35);
});

test("a video is the film as it was at the press, and the next one is new", async ({
  page,
}, info) => {
  await start(page, info, FIVE_SECONDS);
  await page.getByRole("button", { name: "Ball (prop)" }).click();
  const color = page.getByLabel("color", { exact: true });
  await color.fill("#0000ff");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(color).toHaveValue("#bcbcbc");
  await on(page).make.click();
  const coming = made(page, info, "Two shots.mp4", "old.mp4");
  await color.fill("#ff0000");
  const seen = info.outputPath("seen.png");
  const redOnScreen = async () => {
    await page.locator("[data-panel=view] canvas").screenshot({ path: seen });
    const points = colors(seen);
    let count = 0;
    for (let i = 0; i < points.length; i += 3)
      if ((points[i] ?? 0) > 100 + (points[i + 1] ?? 0)) count++;
    return count;
  };
  if (canLook) await expect.poll(redOnScreen, { timeout: 20_000 }).toBeGreaterThan(1000);
  // It is still at work.
  await expect(on(page).stop).toBeVisible({ timeout: 1 });
  const old = await coming;
  await on(page).make.click();
  const film = await made(page, info, "Two shots.mp4", "new.mp4");
  test.skip(!canLook, "there is no ffmpeg");

  const before = pictures(old);
  expect(near(before[0], drawn(0))).toBeGreaterThan(35);
  expect(near(before[119], drawn(119))).toBeGreaterThan(35);
  const after = pictures(film);
  expect(near(after[0], drawn("red"))).toBeGreaterThan(35);
  expect(near(after[0], drawn(0))).toBeLessThan(35);
});

test("a film that is stopped leaves no file, and the next one is whole", async ({ page }, info) => {
  await start(page, info, FIVE_SECONDS);
  const { make, stop, says } = on(page);
  const count = async () => Number.parseInt((await says.textContent()) ?? "", 10);
  await make.click();
  await expect.poll(count, { timeout: 60_000, intervals: [50] }).toBeGreaterThanOrEqual(30);
  await stop.click();
  await expect(make).toBeVisible();
  await page.waitForTimeout(3000);
  expect(downloads).toEqual([]);
  await make.click();
  await expect(stop).toBeVisible();
  expect(await count()).toBeLessThan(20);
  // Nobody has to look at it.
  await page.locator('[data-do="export.open"]').click();
  await expect(page.locator('[data-do="export.open"]')).toHaveText(/^Export \d+ \/ 120$/);
  const film = await made(page, info, "Two shots.mp4", "film.mp4");
  await page.locator('[data-do="export.open"]').click();
  await expect(says).toHaveText("120 frames, 5.000 s, H.264");
  if (canLook) expect(pictures(film)).toHaveLength(120);
});

test("a browser without an encoder says so and gives the pictures", async ({ page }, info) => {
  await start(page, info, FIVE_SECONDS, undefined, "delete self.VideoEncoder");
  await on(page).make.click();
  await expect(on(page).alert).toContainText("this browser cannot make a video: it has no encoder");
  await on(page).pictures.click();
  const zip = await made(page, info, "Two shots-pictures.zip", "film.zip");
  await expect(on(page).says).toHaveText("120 frames, 5.000 s, PNG");
  execFileSync("unzip", ["-tq", zip]);
  const folder = info.outputPath("pictures");
  execFileSync("unzip", ["-q", zip, "-d", folder]);
  const name = (n: number) => `film-${`${n}`.padStart(6, "0")}.png`;
  expect(readdirSync(folder).sort()).toEqual(Array.from({ length: 120 }, (_, n) => name(n)));
  test.skip(!canLook, "there is no ffmpeg");
  for (const n of DRAWN) {
    const [is, expected] = [colors(join(folder, name(n))), drawn(n)];
    let far = 0;
    for (let i = 0; i < expected.length; i += 3)
      if ([0, 1, 2].some((c) => Math.abs((is[i + c] ?? 0) - (expected[i + c] ?? 0)) > 1)) far++;
    expect(far, `${n}`).toBeLessThanOrEqual(100);
  }
});

const TRIED = ["avc1.64", "avc1.42", "vp09.00", "av01.0."];
for (const [refused, tried, codec, name] of [
  [[], 1, "h264", "H.264"],
  [["avc1"], 3, "vp9", "VP9"],
  [["avc1", "vp09"], 4, "av1", "AV1"],
  [["avc1", "vp09", "av01"], 4, "", ""],
] as const) {
  test(`without ${refused.join(" and ") || "anything"} the film is ${name || "nothing"}`, async ({
    page,
  }, info) => {
    // Nothing may wait for a screen either: a worker that nobody looks at gets no pictures of it.
    const before = `
      self.requestAnimationFrame = () => { throw new Error("there is no screen"); };
      self.tried = [];
      const ask = VideoEncoder.isConfigSupported.bind(VideoEncoder);
      VideoEncoder.isConfigSupported = async (config) => {
        self.tried.push(config.codec.slice(0, 7));
        const no = ${JSON.stringify(refused)}.includes(config.codec.slice(0, 4));
        return no ? { supported: false, config } : ask(config);
      }`;
    // One second, and the second shot has no frame.
    await start(page, info, 0, 705_600_000, before);
    const { make, says, alert, pictures: instead } = on(page);
    await make.click();
    const film = codec && (await made(page, info, "Two shots.mp4", "film.mp4"));
    if (codec) await expect(says).toHaveText(`24 frames, 1.000 s, ${name}`);
    else await expect(alert).toContainText(/avc1\.64001f.*vp09.*av01.*1280 × 720/);
    await expect(instead).toHaveCount(codec ? 0 : 1);
    const worker = page.workers().find((worker) => /worker-/.test(worker.url()));
    const asked = await worker?.evaluate(() => (self as unknown as { tried: string[] }).tried);
    expect(asked).toEqual(TRIED.slice(0, tried));
    test.skip(!canLook, "there is no ffmpeg");
    if (!film) return;

    const marks = "color_range,color_space,color_transfer,color_primaries";
    const what = `stream=codec_name,nb_read_frames,${marks}`;
    expect(probe(film, what, ["-count_frames"]).streams).toEqual([
      {
        codec_name: codec,
        nb_read_frames: "24",
        color_range: "tv",
        color_space: "bt709",
        color_transfer: "iec61966-2-1",
        color_primaries: "bt709",
      },
    ]);
    expect(pictures(film)).toHaveLength(24);
  });
}
