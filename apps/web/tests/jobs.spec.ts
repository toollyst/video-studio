import { readFileSync } from "node:fs";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import {
  canLook,
  downloads,
  drawn,
  FIVE_SECONDS,
  listen,
  made,
  near,
  on,
  pictures,
  SMALL,
  start,
} from "./help/film.ts";
import { settled } from "./help/saver.ts";

const LONG = !!process.env.KINO_LONG;
test.setTimeout(LONG ? 1_800_000 : 180_000);
listen();

const SECOND = 705_600_000;
/** Counts what a worker holds, how long the encoder keeps it busy, and how long commands wait. */
const COUNT = `
  const log = { encoders: new Set(), frames: 0, encoded: 0, spent: [], shown: [], memories: [], waited: [] };
  self.log = log;
  self.addEventListener("message", ({ data }) => {
    if (data?.do === "run") log.waited.push(performance.timeOrigin + performance.now() - data.asked);
  });
  const [Encoder, Frame, wait] = [VideoEncoder, VideoFrame, self.requestAnimationFrame];
  self.VideoEncoder = class extends Encoder {
    constructor({ output, error }) {
      super({ error, output: (...all) => {
        const from = performance.now();
        output(...all);
        log.spent.push([from, performance.now() - from]);
      } });
      log.encoders.add(this);
      log.fail = error;
    }
    encode(...all) { log.encoded++; super.encode(...all); }
  };
  self.VideoFrame = class extends Frame {
    constructor(...all) { super(...all); log.frames++; }
    close() { log.frames--; super.close(); }
  };
  self.requestAnimationFrame = (does) => wait((now) => { log.shown.push(performance.now()); does(now); });
  // The engine comes in one way, and what writes films in the other.
  for (const way of ["instantiateStreaming", "instantiate"]) {
    const load = WebAssembly[way];
    WebAssembly[way] = async (...all) => {
      const made = await load(...all);
      log.memories.push((made.instance ?? made).exports.memory);
      return made;
    };
  }`;

type Log = {
  encoders: Set<VideoEncoder>;
  frames: number;
  encoded: number;
  spent: [number, number][];
  shown: number[];
  memories: WebAssembly.Memory[];
  /** For how many milliseconds each command lay there before the engine could take it. */
  waited: number[];
};
const worker = (page: Page) => {
  const found = page.workers().find((one) => /worker-/.test(one.url()));
  if (!found) throw new Error("there is no worker");
  return found;
};
const held = (page: Page) =>
  worker(page).evaluate(() => {
    const { encoders, frames, encoded, memories } = (self as never as { log: Log }).log;
    const open = [...encoders].filter(({ state }) => state !== "closed").length;
    const memory = memories.map(({ buffer }) => buffer.byteLength);
    return { open, frames, encoded, memory };
  });
const count = async (page: Page) => Number.parseInt((await on(page).says.textContent()) ?? "", 10);
const several = (page: Page, least: number) =>
  expect
    .poll(() => count(page), { timeout: 60_000, intervals: [50] })
    .toBeGreaterThanOrEqual(least);

/** A film with an edit that can be taken back, and the names of all that is sent to the engine. */
async function edited(page: Page, info: TestInfo, second: number, before = COUNT, size?: number[]) {
  await page.addInitScript(() => {
    const sent: string[] = [];
    const Real = Worker;
    window.Worker = class extends Real {
      constructor(...all: ConstructorParameters<typeof Worker>) {
        super(...all);
        Object.assign(window, { sent, line: this });
        const post = this.postMessage.bind(this);
        this.postMessage = (ask: { do: string }, more: never) => {
          sent.push(ask.do);
          post({ ...ask, asked: performance.timeOrigin + performance.now() }, more);
        };
      }
    };
  });
  await start(page, info, second, undefined, before, size);
  await page.getByRole("button", { name: "Ball (prop)" }).click();
  await page.getByLabel("color", { exact: true }).fill("#ff0000");
  await expect(page.getByRole("button", { name: "Undo", exact: true })).toBeEnabled();
}

/**
 * Changes a color so many times, and says how long the engine was busy with something else each
 * time. How long the page draws after that has nothing to do with it, and is long on a slow
 * computer.
 */
async function waits(page: Page, times: number): Promise<number[]> {
  const waited = () =>
    worker(page).evaluate(() => (self as never as { log: Log }).log.waited.splice(0));
  await waited();
  await page.evaluate(async (times) => {
    const { sent } = window as never as { sent: string[] };
    const button = (name: string) =>
      [...document.querySelectorAll("button")].find((one) => one.textContent === name);
    let seed = 1;
    for (let n = 0; n < times; n++) {
      seed = (seed * 48_271) % 0x7fffffff;
      await new Promise((go) => setTimeout(go, 40 + (seed % 160)));
      sent.length = 0;
      button(n % 2 ? "Redo" : "Undo")?.click();
      for (let ms = 0; ms < 5000 && !sent.includes("lookFilm"); ms++)
        await new Promise((go) => setTimeout(go, 1));
    }
  }, times);
  const all = await waited();
  expect(all).toHaveLength(times);
  return all.sort((a, b) => a - b);
}
const late = (waits: number[]) => waits[Math.floor(waits.length * 0.95)] ?? Number.NaN;
/** So many milliseconds at most. A computer that does other things as well is late by itself. */
const AT_MOST = process.env.CI ? 15 : 25;

test("what somebody does never waits for a film that is made", async ({ page }, info) => {
  await edited(page, info, (LONG ? 190 : 20) * SECOND);
  const { make, pictures, stop, jobs } = on(page);
  for (const [button, times] of [
    [make, LONG ? 300 : 60],
    [pictures, 60],
  ] as const) {
    await button.click();
    await several(page, 3);
    const before = await count(page);
    expect(late(await waits(page, times))).toBeLessThanOrEqual(AT_MOST);
    // It goes on all the same, as fast as this computer can.
    await expect.poll(() => count(page), { timeout: 10_000 }).toBeGreaterThan(before + 5);
    await stop.click();
    await expect(jobs).toHaveCount(0);
  }
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a job is paused, resumed and cancelled by its name as well", async ({ page }, info) => {
  await start(page, info, 60 * SECOND);
  const { make, pictures, jobs } = on(page);
  await make.click();
  await pictures.click();
  await expect(jobs).toHaveCount(2);
  const finder = page.getByRole("dialog", { name: "Find something to do" });
  const states = () =>
    jobs.evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.state));
  // Each time there are other jobs to choose from.
  for (const [name, there, after] of [
    ["Pause a job", 2, ["running", "paused"]],
    ["Resume a job", 1, ["running", "waiting"]],
    ["Cancel a job", 2, ["running"]],
  ] as const) {
    await page.keyboard.press("ControlOrMeta+k");
    await finder.locator("input").fill(name);
    await page.keyboard.press("Enter");
    // Small pictures can be on their way too.
    const films = finder.getByRole("option").filter({ hasText: ", as of " });
    await expect(films).toHaveCount(there);
    await films.last().click();
    await expect.poll(states).toEqual(after);
  }
  await on(page).stop.click();
});

test("a page that makes a film asks before it is left", async ({ page }, info) => {
  await start(page, info, 60 * SECOND);
  const { make, jobs, stop } = on(page);
  await make.click();
  const film = jobs.first();
  await film.getByRole("button", { name: "Pause", exact: true }).click();
  await expect(film).toHaveAttribute("data-state", "paused");
  const leaves = async () => {
    const asked = page.waitForEvent("dialog", { timeout: 10_000 });
    await page.close({ runBeforeUnload: true });
    const dialog = await asked;
    expect(dialog.type()).toBe("beforeunload");
    await dialog.dismiss();
  };
  // Also when it is paused, and the film is still there afterwards.
  await leaves();
  await film.getByRole("button", { name: "Resume", exact: true }).click();
  await leaves();
  await stop.click();
  await expect(jobs).toHaveCount(0);
  page.on("dialog", () => expect("somebody").toBe("asked"));
  const closed = page.waitForEvent("close");
  await page.close({ runBeforeUnload: true });
  await closed;
});

test("nothing is left of jobs that are cancelled", async ({ page }, info) => {
  await start(page, info, FIVE_SECONDS, undefined, COUNT, SMALL);
  const { make, pictures: zip, stop, jobs, says } = on(page);
  const files = () =>
    page.evaluate(async () => {
      type Folder = AsyncIterable<[string, Folder & FileSystemHandle]>;
      const list = async (folder: Folder): Promise<string[]> => {
        const all: string[] = [];
        for await (const [name, one] of folder)
          all.push(name, ...(one.kind === "directory" ? await list(one) : []));
        return all.sort();
      };
      return list((await navigator.storage.getDirectory()) as never);
    });
  // Before that the files of the project itself are still on their way.
  await expect(page.getByRole("status").first()).toHaveText("Two shots");
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  const before = await files();
  await page.locator('[data-do="all.show"]').click();
  await page.getByLabel("Command", { exact: true }).selectOption("export.stop");
  for (const end of [stop, page.getByRole("button", { name: "Do", exact: true })]) {
    await make.click();
    await several(page, 30);
    await end.click();
    await expect(jobs).toHaveCount(0);
    const { encoded } = await held(page);
    // Time for some more frames, if there were any.
    await page.waitForTimeout(500);
    expect((await held(page)).encoded).toBeLessThanOrEqual(encoded + 1);
  }
  const times = LONG ? 200 : 40;
  let half: number[] = [];
  for (let n = 0; n < times; n++) {
    await (n % 2 ? make : zip).click();
    await page.waitForTimeout((n * 137) % 600);
    await stop.click();
    await expect(jobs).toHaveCount(0);
    if (n === times / 2) half = (await held(page)).memory;
  }
  await expect.poll(() => held(page)).toMatchObject({ open: 0, frames: 0, memory: half });
  expect(await files()).toEqual(before);
  await make.click();
  const film = await made(info, "Two shots.mp4", "film.mp4");
  await expect(says).toHaveText("120 frames, 5.000 s, H.264");
  expect(downloads).toHaveLength(1);
  if (canLook) expect(pictures(film, SMALL)).toHaveLength(120);
});

test("three films stand in a row, each as it was at the press", async ({ page }, info) => {
  await edited(page, info, SECOND, COUNT, SMALL);
  const { make, jobs } = on(page);
  const color = page.getByLabel("color", { exact: true });
  for (const is of ["#ff0000", "#00ff00", "#0000ff"]) {
    await color.fill(is);
    await expect(color).toHaveValue(is);
    // What is done and a film that is begun reach the engine in this order.
    await make.click();
  }
  await expect(jobs).toHaveCount(3);
  await expect(page.locator('[data-do="jobs.show"]')).toHaveText("Jobs ● 3");
  // The last one goes to the front, and the first one to the end.
  const order = () => jobs.evaluateAll((all) => all.map((one) => one.getAttribute("data-job")));
  const [red, green, blue] = await order();
  for (const [job, way, now] of [
    [blue, /up$/, [red, blue, green]],
    [blue, /up$/, [blue, red, green]],
    [red, /down$/, [blue, green, red]],
  ] as const) {
    await page.locator(`[data-job="${job}"]`).getByRole("button", { name: way }).click();
    await expect.poll(order).toEqual(now);
  }
  await expect(jobs.first().getByRole("button", { name: /up$/ })).toBeDisabled();
  // Another project does not take them away.
  page.on("dialog", (dialog) => dialog.accept());
  await page.getByRole("button", { name: "New: 3D" }).click();
  await expect(page.locator("[data-shot]")).toHaveCount(1);
  await expect.poll(() => downloads.length, { timeout: 100_000 }).toBe(3);
  await expect(page.locator('.jobs [data-state="done"]')).toHaveCount(3);
  const files = [];
  for (const [at, file] of downloads.entries()) {
    expect(file.suggestedFilename()).toBe("Two shots.mp4");
    const to = info.outputPath(`${at}.mp4`);
    await file.saveAs(to);
    files.push(to);
  }
  // The newest is the first in the list.
  const again = page.waitForEvent("download");
  await jobs.first().getByRole("link", { name: "Save" }).click();
  await (await again).saveAs(info.outputPath("again.mp4"));
  expect(readFileSync(info.outputPath("again.mp4"))).toEqual(readFileSync(files[2] ?? ""));
  test.skip(!canLook, "there is no ffmpeg");
  // Nothing else is another color, so the red one has the most red in it, and so on.
  const sums = files.map((file) => {
    const all = pictures(file, SMALL);
    expect(all).toHaveLength(84);
    const sum = [0, 0, 0];
    for (const [i, x] of (all[0] ?? []).entries()) sum[i % 3] = (sum[i % 3] ?? 0) + x;
    return sum;
  });
  const most = [0, 1, 2].map((c) => {
    const all = sums.map((sum) => sum[c] ?? 0);
    return all.indexOf(Math.max(...all));
  });
  expect(most).toEqual([2, 1, 0]);
});

test("a film that plays goes first", async ({ page }, info) => {
  await start(page, info, FIVE_SECONDS, undefined, COUNT, SMALL);
  const { make, says, jobs } = on(page);
  await make.click();
  await several(page, 10);
  const play = page.locator('[data-do="play.toggle"]');
  await play.click();
  await expect(says).toContainText("waiting: the film is playing");
  const frame = page.getByLabel("Frame", { exact: true });
  const [from, before] = [Number(await frame.inputValue()), await held(page)];
  const at = async () => Number(await frame.inputValue());
  await expect.poll(at, { intervals: [50] }).toBeGreaterThan(from + 24);
  expect((await held(page)).encoded).toBe(before.encoded);
  await play.click();
  const busy = await worker(page).evaluate(() => {
    const { shown, spent } = (self as never as { log: Log }).log;
    const all = shown.slice(2).map((from, at) => {
      const inside = spent.filter(([when]) => when >= from && when < (shown[at + 3] ?? 0));
      return inside.reduce((sum, [, ms]) => sum + ms, 0);
    });
    return all.sort((a, b) => a - b);
  });
  expect(busy.length).toBeGreaterThan(10);
  expect(late(busy)).toBeLessThanOrEqual(1);
  await expect(jobs).toHaveAttribute("data-state", "running");
  await made(info, "Two shots.mp4", "film.mp4");
  await expect(says).toHaveText("120 frames, 5.000 s, H.264");
});

test("an encoder that never answers keeps nobody from working", async ({ page }, info) => {
  const silent = `
    VideoEncoder.prototype.flush = () => new Promise(() => {});
    const later = self.setTimeout;
    self.setTimeout = (does, ms) => later(does, ms === 1000 ? 300 : ms);`;
  await edited(page, info, FIVE_SECONDS, COUNT + silent);
  const { make, alert, jobs } = on(page);
  await make.click();
  await expect(jobs).toHaveAttribute("data-state", "running");
  // Of only a few the slowest one would decide alone.
  expect(late(await waits(page, 40))).toBeLessThanOrEqual(AT_MOST);
  await expect(jobs).toHaveAttribute("data-state", "running");
  await expect(alert).toContainText(/No answer came for avc1.*av01/, { timeout: 30_000 });
  expect((await held(page)).open).toBe(0);
});

test("what failed is done again with the film as it is now", async ({ page }, info) => {
  const fails = `
    const encode = self.VideoEncoder.prototype.encode;
    self.VideoEncoder.prototype.encode = function (...all) {
      if (log.encoded === 5) {
        log.encoded++;
        return log.fail(new Error("no luck"));
      }
      encode.apply(this, all);
    };`;
  await edited(page, info, SECOND, COUNT + fails);
  const { make, alert, jobs, says } = on(page);
  await make.click();
  await expect(alert).toContainText("no luck");
  // In another project there is no such film. Both say so, and nothing else is made instead.
  page.on("dialog", (dialog) => dialog.accept());
  await page.getByRole("button", { name: "New: 3D" }).click();
  // Until it is open the other film is still there, and is made once more.
  await expect(page.locator("[data-shot]")).toHaveCount(1);
  for (const name of ["Retry", "Download the pictures"]) {
    await alert.getByRole("button", { name }).click();
    await expect(alert.last()).toContainText("there is no film");
    await settled(page);
    await expect(jobs).toHaveCount(1);
  }
  await page.getByLabel("Open a project folder").setInputFiles(info.outputPath("project"));
  await expect(page.getByRole("button", { name: "Ball (prop)" })).toBeVisible();
  await alert.first().getByRole("button", { name: "Retry" }).click();
  await expect(jobs).toHaveCount(1);
  const film = await made(info, "Two shots.mp4", "film.mp4");
  await expect(says).toHaveText("84 frames, 3.500 s, H.264");
  // The ball was red when it failed.
  if (canLook) expect(near(pictures(film)[0], drawn(0))).toBeGreaterThan(35);
  // Small pictures come again by themselves, so there is nothing to press.
  await page.evaluate(() => {
    const failed = { state: "failed", why: "no luck", canCancel: false, done: 0, total: 1 };
    const data = { jobs: [{ id: "jb_small", kind: "small", title: "Small pictures", ...failed }] };
    const { line } = window as never as { line: Worker };
    line.dispatchEvent(new MessageEvent("message", { data }));
  });
  await expect(alert).toHaveText(/^no luck\s*$/);
});

test("a job outlives the engine that did it", async ({ page }, info) => {
  await start(page, info, FIVE_SECONDS, undefined, "", SMALL);
  const { make, alert, jobs, says } = on(page);
  await make.click();
  await several(page, 5);
  await worker(page).evaluate(() => self.postMessage({ broken: "a test" }));
  await expect(alert).toContainText(/stopped/);
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  await expect(jobs).toHaveCount(1);
  await alert.getByRole("button", { name: "Retry" }).click();
  await made(info, "Two shots.mp4", "film.mp4");
  await expect(says).toHaveText("120 frames, 5.000 s, H.264");
});

test("a film that is very wide becomes as large as it can", async ({ page }, info) => {
  await start(page, info, 0, SECOND, "", [4000, 100]);
  const { make, alert, says } = on(page);
  const sizes = (at: number) => page.locator('[data-do="export.size"]').nth(at);
  const own = "4000 × 100, as the film";
  await expect(sizes(0).locator("option")).toHaveText([own, "8192 × 204, the largest here"]);
  // Pictures are drawn in parts, so the graphics card does not matter.
  await expect(sizes(1).locator("option")).toHaveText([own, "16384 × 410, the largest here"]);
  await sizes(0).selectOption("720");
  await make.click();
  const instead = alert.getByText("Download the pictures");
  await expect(says.or(instead)).toHaveText(/frames,|pictures/, { timeout: 60_000 });
  if (await instead.isVisible()) await instead.click();
  await expect.poll(() => downloads.length, { timeout: 100_000 }).toBe(1);
  await expect(says).toHaveText(/^24 frames, 1\.000 s/);
});
