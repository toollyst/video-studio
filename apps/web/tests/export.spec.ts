import { execFileSync } from "node:child_process";
import { readdirSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page, test } from "@playwright/test";
import {
  canLook,
  colors,
  drawn,
  FIVE_SECONDS,
  hash,
  lightly,
  listen,
  made,
  near,
  on,
  pictures,
  start,
} from "./help/film.ts";
import { call } from "./help/kept.ts";

test.setTimeout(120_000);
listen();

/** Frames of the film that `kino picture` has drawn. `kino` is checked against them as well. */
const DRAWN = readdirSync("tests/images/export")
  .filter((name) => /^\d+\.png$/.test(name))
  .map((name) => Number.parseInt(name, 10));

const FRAME = 29_400_000;

/** How often the picture was drawn. */
const stamp = async (page: Page) =>
  Number(await page.locator('canvas[data-view="main"]').getAttribute("data-stamp"));

/** What `ffprobe` says about the video in a file. */
function probe(film: string, what: string, more: string[] = []) {
  const args = ["-v", "error", "-select_streams", "v", ...more, "-show_entries", what];
  return JSON.parse(execFileSync("ffprobe", [...args, "-of", "json", film]).toString());
}

test("a film becomes a video with the pictures that kino draws", async ({ page }, info) => {
  await lightly(page);
  await start(page, info, FIVE_SECONDS);
  await on(page).make.click();
  const film = await made(info, "Two shots.mp4", "film.mp4");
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
  // Only the first shot. It is still long enough to be at work when the next picture is there.
  await lightly(page, 4);
  await start(page, info, 0);
  await page.getByRole("button", { name: "Ball (prop)" }).click();
  const color = page.getByLabel("color", { exact: true });
  await color.fill("#0000ff");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(color).toHaveValue("#bcbcbc");
  await on(page).make.click();
  const coming = made(info, "Two shots.mp4", "old.mp4");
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
  if (canLook) await expect.poll(redOnScreen, { timeout: 20_000 }).toBeGreaterThan(300);
  // It is still at work.
  await expect(on(page).jobs).toHaveAttribute("data-state", "running", { timeout: 1 });
  const old = await coming;
  await on(page).make.click();
  const film = await made(info, "Two shots.mp4", "new.mp4");
  test.skip(!canLook, "there is no ffmpeg");

  const before = pictures(old);
  expect(near(before[0], drawn(0))).toBeGreaterThan(35);
  expect(before).toHaveLength(60);
  expect(near(before[54], drawn(54))).toBeGreaterThan(35);
  const after = pictures(film);
  expect(near(after[0], drawn("red"))).toBeGreaterThan(35);
  expect(near(after[0], drawn(0))).toBeLessThan(35);
});

test("a browser without an encoder says so and gives the pictures", async ({ page }, info) => {
  // Four frames of the second shot. All 120 are in the video above.
  await start(page, info, 4 * FRAME, undefined, "delete self.VideoEncoder");
  await on(page).make.click();
  await expect(on(page).alert).toContainText("this browser cannot make a video: it has no encoder");
  await on(page).alert.getByText("Download the pictures").click();
  const zip = await made(info, "Two shots-pictures.zip", "film.zip");
  await expect(on(page).says).toHaveText("64 frames, 2.667 s, PNG");
  execFileSync("unzip", ["-tq", zip]);
  const folder = info.outputPath("pictures");
  execFileSync("unzip", ["-q", zip, "-d", folder]);
  const name = (n: number) => `film-${`${n}`.padStart(6, "0")}.png`;
  expect(readdirSync(folder).sort()).toEqual(Array.from({ length: 64 }, (_, n) => name(n)));
  test.skip(!canLook, "there is no ffmpeg");
  const those = DRAWN.filter((n) => n < 64);
  expect(those).toHaveLength(10);
  for (const n of those) {
    const [is, expected] = [colors(join(folder, name(n))), drawn(n)];
    let far = 0;
    for (let i = 0; i < expected.length; i += 3)
      if ([0, 1, 2].some((c) => Math.abs((is[i + c] ?? 0) - (expected[i + c] ?? 0)) > 1)) far++;
    // Which of its four samples an edge just touches is not the same with every card.
    expect(far, `${n}`).toBeLessThanOrEqual(500);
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
    await lightly(page);
    await start(page, info, 0, 705_600_000, before);
    const { make, says, alert } = on(page);
    await make.click();
    const film = codec && (await made(info, "Two shots.mp4", "film.mp4"));
    if (codec) await expect(says).toHaveText(`24 frames, 1.000 s, ${name}`);
    else await expect(alert).toContainText(/avc1\.64001f.*vp09.*av01.*1280 × 720/);
    await expect(alert.getByText("Download the pictures")).toHaveCount(codec ? 0 : 1);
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

test("a frame is seen as the file will have it, and how long that takes is said", async ({
  page,
}, info) => {
  await lightly(page);
  await start(page, info, FIVE_SECONDS);
  const does = (name: string) => page.locator(`.export [data-do="export.${name}"]`).first();
  const quality = page.getByLabel("Quality of the pictures");
  // There is no graphics card here.
  await expect(quality).toHaveValue("draft");
  const picture = page.locator(".export img");
  const seen = async () => {
    await does("look").click();
    const says = page.getByLabel("The frame");
    await expect(says).toHaveText(/^Frame 48, /, { timeout: 60_000 });
    const src = (await picture.getAttribute("src")) ?? "";
    const bytes = await page.evaluate(
      async (src) => [...new Uint8Array(await (await fetch(src)).arrayBuffer())],
      src,
    );
    const size = await picture.evaluate(async (is: HTMLImageElement) => {
      await is.decode();
      return [is.naturalWidth, is.naturalHeight];
    });
    expect(size).toEqual([1280, 720]);
    return hash(Buffer.from(bytes));
  };
  const at = { film: "fi_01kdvdna01e008000000000001", t: 48 * FRAME };
  expect(JSON.parse(await call(page, "play.seek", at))).toMatchObject({ at: 48 });
  const draft = await seen();
  await quality.selectOption("fast");
  await does("look").click();
  await expect.poll(() => picture.getAttribute("src")).not.toBe(null);
  await expect(page.locator("[data-job][data-state=done]")).toHaveCount(2, { timeout: 60_000 });
  expect(await seen()).not.toBe(draft);

  await quality.selectOption("draft");
  await does("measure").click();
  const says = page.getByLabel("How long", { exact: true });
  await expect(says).toHaveText(/^About .+ for 120 frames$/, { timeout: 60_000 });
  // Whoever asks by its name gets the numbers.
  const { seconds, ...rest } = JSON.parse(await call(page, "export.measure"));
  expect(rest).toEqual({ frames: 120, measured: 10 });
  const since = Date.now();
  await on(page).make.click();
  await made(info, "Two shots.mp4", "film.mp4");
  const took = (Date.now() - since) / 1000;
  info.annotations.push({ type: "measured and took", description: `${seconds} s, ${took} s` });
  // No file came of anything but the film.
  expect(await page.locator("[data-job] a[download]").count()).toBeGreaterThan(0);
});

test("nobody waits for a frame of many pictures", async ({ page }, info) => {
  await start(page, info, FIVE_SECONDS);
  await page.getByLabel("Quality of the pictures").selectOption("best");
  await page.locator('.export [data-do="export.look"]').click();
  const says = page.getByLabel("The frame");
  await expect(says).toHaveText("0 / 1…");
  const film = "fi_01kdvdna01e008000000000001";
  const waited: number[] = [];
  for (const at of [5, 10, 15, 20]) {
    const before = await stamp(page);
    const since = Date.now();
    await call(page, "play.seek", { film, t: at * FRAME });
    await expect.poll(() => stamp(page), { intervals: [20] }).toBeGreaterThan(before);
    waited.push(Date.now() - since);
  }
  // It is still at the same frame, and that comes out in the end.
  await expect(says).toHaveText("0 / 1…");
  info.annotations.push({ type: "waited", description: `${waited.join(", ")} ms` });
  await page.locator('[data-do="job.cancel"]').first().click();
  await expect(says).toBeEmpty();
});
