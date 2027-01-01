import { execFileSync } from "node:child_process";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { canLook, downloads, lightly, listen, made, on, start } from "./help/film.ts";

test.setTimeout(60_000);
listen();
test.beforeEach(({ page }) => lightly(page));

const FRAME = 29_400_000;
const chooses = (page: Page) => page.locator('[data-do="export.size"]');
const options = (page: Page, at = 0) => chooses(page).nth(at).locator("option");

/** Types a size, and leaves the last field only by what comes next. */
async function type(page: Page, [width, height]: [number, number]) {
  await page.getByLabel("Width").fill(`${width}`);
  await page.getByLabel("Height").fill(`${height}`);
}

/** How big the pictures of the next file are, and how many there are. */
async function next(info: TestInfo, as: "mp4" | "zip") {
  const name = as === "mp4" ? "Two shots.mp4" : "Two shots-pictures.zip";
  const file = await made(info, name, `${downloads.length}.${as}`);
  if (as === "zip") {
    const run = (how: string, ...what: string[]) => execFileSync("unzip", [how, file, ...what]);
    const png = run("-p", "film-000000.png");
    return [png.readUInt32BE(16), png.readUInt32BE(20), `${run("-Z1")}`.trim().split("\n").length];
  }
  const what = ["-count_frames", "-show_entries", "stream=width,height,nb_read_frames"];
  const said = execFileSync("ffprobe", ["-v", "error", ...what, "-of", "csv=p=0", file]);
  return `${said}`.trim().split(",").map(Number);
}

test("a film is exported in its own size", async ({ page }, info) => {
  test.skip(!canLook, "there is no ffmpeg");
  await start(page, info, 0, 3 * FRAME, "", [1920, 804]);
  await expect(options(page)).toHaveText([
    "1920 × 804, as the film",
    "720p (1720 × 720)",
    "1080p (2580 × 1080)",
  ]);
  await page.screenshot({ path: info.outputPath("export.png") });
  await on(page).make.click();
  expect(await next(info, "mp4")).toEqual([1920, 804, 3]);
});

for (const size of [
  [1920, 1038],
  [1000, 1000],
  [3840, 2160],
] as [number, number][]) {
  test(`it is ${size[0]} × ${size[1]}, also right after that was typed`, async ({ page }, info) => {
    test.skip(!canLook, "there is no ffmpeg");
    await start(page, info, 0, 3 * FRAME, "", [1920, 804]);
    await type(page, size);
    await on(page).make.click();
    expect(await next(info, "mp4")).toEqual([...size, 3]);
    await on(page).pictures.click();
    expect(await next(info, "zip")).toEqual([...size, 3]);
  });
}

test("both sides count when the first one is still on its way", async ({ page }, info) => {
  test.skip(!canLook, "there is no ffmpeg");
  // Everything that changes the film takes a while, and so does what is asked after it.
  await page.addInitScript(() => {
    const post = Worker.prototype.postMessage;
    let last = Promise.resolve();
    Worker.prototype.postMessage = function (ask, ...more) {
      const slow = `${ask.command}`.includes("film.setFormat") ? 300 : 0;
      last = last
        .then(() => new Promise<void>((done) => (slow ? setTimeout(done, slow) : done())))
        .then(() => Reflect.apply(post, this, [ask, ...more]));
    };
  });
  await start(page, info, 0, 2 * FRAME, "", [1920, 804]);
  await type(page, [640, 480]);
  await on(page).pictures.click();
  expect(await next(info, "zip")).toEqual([640, 480, 2]);
});

test("where the size of a film cannot be done it says why, and does what is nearest", async ({
  page,
}, info) => {
  test.skip(!canLook, "there is no ffmpeg");
  await start(page, info, 0, 2 * FRAME, "", [9000, 100]);
  const wide = "9000 × 100, as the film: the graphics card makes up to 8192 points on a side";
  await expect(options(page)).toHaveText([wide, "8192 × 92, the largest here"]);
  await expect(options(page).first()).toBeDisabled();
  // Pictures are drawn in parts, so the graphics card does not matter.
  await expect(options(page, 1).first()).toHaveText("9000 × 100, as the film");
  await on(page).pictures.click();
  expect(await next(info, "zip")).toEqual([9000, 100, 2]);
  await on(page).make.click();
  expect(await next(info, "mp4")).toEqual([8192, 92, 2]);

  await type(page, [1921, 1081]);
  await page.getByLabel("Height").press("Tab");
  const odd = "both sides of a video have to be even";
  await expect(options(page).first()).toHaveText(`1921 × 1081, as the film: ${odd}`);
  await expect(chooses(page).first()).toHaveValue("near");
  await expect(options(page).nth(1)).toHaveText("1920 × 1080, the nearest even size");
  await expect(options(page, 1).first()).toHaveText("1921 × 1081, as the film");
  await on(page).make.click();
  expect(await next(info, "mp4")).toEqual([1920, 1080, 2]);
  await on(page).pictures.click();
  expect(await next(info, "zip")).toEqual([1921, 1081, 2]);

  // By name it is the same, whatever is chosen here.
  await page.locator('[data-do="all.show"]').click();
  const call = async (name: string, args = { short: "film" }) => {
    await page.getByLabel("Command", { exact: true }).selectOption(name);
    await page.getByLabel("Arguments").fill(JSON.stringify(args));
    await page.getByRole("button", { name: "Do", exact: true }).click();
  };
  await call("export.size", { short: "720" });
  await call("export.video");
  await expect(page.getByLabel("Answer")).toHaveText(
    `a video cannot be 1921 × 1081: ${odd} (1920 × 1080 can be made)`,
  );
  await call("export.pictures");
  expect(await next(info, "zip")).toEqual([1921, 1081, 2]);
  await type(page, [1920, 804]);
  await call("export.video");
  expect(await next(info, "mp4")).toEqual([1920, 804, 2]);
  // The sizes that were always there are what they were.
  await type(page, [1920, 1080]);
  await call("export.video", { short: "1080" });
  expect(await next(info, "mp4")).toEqual([1920, 1080, 2]);
  await call("export.video", { short: "720" });
  expect(await next(info, "mp4")).toEqual([1280, 720, 2]);
});

test("a video is as large as the encoder can make it", async ({ page }, info) => {
  test.skip(!canLook, "there is no ffmpeg");
  const small = `{
    const ask = VideoEncoder.isConfigSupported.bind(VideoEncoder);
    VideoEncoder.isConfigSupported = async (config) =>
      config.height > 1440 ? { supported: false, config } : ask(config);
  }`;
  await page.addInitScript(small);
  await start(page, info, 0, 2 * FRAME, small, [3840, 2160]);
  await expect(options(page).first()).toBeDisabled();
  await expect(options(page).first()).toContainText(
    "this browser cannot make a video of this size",
  );
  await expect(options(page).nth(1)).toHaveText("2560 × 1440, the largest here");
  await expect(options(page, 1).first()).toHaveText("3840 × 2160, as the film");
  await on(page).make.click();
  expect(await next(info, "mp4")).toEqual([2560, 1440, 2]);
});
